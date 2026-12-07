// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! [`Viewer`]: draws a [`Scene`] into a canvas and plays its timeline.
//!
//! The viewer owns everything that needs a browser: the GPU surface, the
//! playback clock (play, pause, speed), the `requestAnimationFrame` loop,
//! mouse input and the events it raises. The scene it shows stays a plain
//! model that other code can keep editing.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};

use atomdance_render::{RenderData, SceneRenderer};
use atomdance_scene as ad;
use ad::{CameraMode, EntityRef, Transport};
use glam::Vec2;
use serde::Deserialize;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::canvas::Canvas;
use crate::convert::*;
use crate::scene::{Scene, hits_js};
use crate::sequence::Sequence;

// Maximum cursor travel (canvas pixels) between press and release that still
// counts as a click, about a typical OS drag threshold.
const CLICK_SLOP: f32 = 5.0;

#[derive(Default)]
struct Drag {
    dragging: bool,
    press: Option<(f32, f32)>,
    last: Option<(f32, f32)>,
}

struct State {
    canvas: Canvas,
    renderer: SceneRenderer,
    transport: Transport,
    last_frame: Option<f64>,
    callbacks: HashMap<String, js_sys::Function>,
    hover: Option<EntityRef>,
    drag: Drag,
    raf_id: Option<i32>,
    // The viewer's own view, set by pan, zoom and `fit`. Seeking resets the
    // scene camera to the scripted one, so the view lives here and replaces
    // the scene camera only while drawing and picking.
    view: Option<CameraMode>,
}

// Run `f` with the viewer's own view in place of the scene camera.
fn with_view<T>(view: Option<CameraMode>, scene: &mut ad::Scene, f: impl FnOnce(&ad::Scene) -> T) -> T {
    let Some(view) = view else { return f(scene) };
    let scripted = std::mem::replace(&mut scene.camera_mut().mode, view);
    let out = f(scene);
    scene.camera_mut().mode = scripted;
    out
}

type FrameClosure = Closure<dyn FnMut(f64)>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct PlayOpts {
    speed: f32,
}

impl Default for PlayOpts {
    fn default() -> Self {
        PlayOpts { speed: 1.0 }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct CreateOpts {
    auto_resize: bool,
    input: bool,
}

/// Set by the panic hook. A panic can leave the viewer's state borrowed, so
/// the DOM listeners stop calling into it.
pub(crate) static PANICKED: AtomicBool = AtomicBool::new(false);

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct BackgroundOpts {
    background: Option<ColorArg>,
}

/// Draws a {@link Scene} into a canvas with WebGPU (or WebGL2 where WebGPU is
/// missing), plays its timeline, and turns mouse input into view moves and
/// events.
///
/// ```js
/// const scene = new Scene();
/// const viewer = await Viewer.create(canvas, scene, { autoResize: true, input: true });
/// // ... build the scene and a sequence ...
/// viewer.play(seq);            // append it and start the clock
/// ```
///
/// While playing, the viewer advances the scene's cursor and redraws on
/// every animation frame by itself. When paused it draws only on `render()`,
/// `seek`, `resize` and mouse input, so call `render()` after editing the
/// scene.
///
/// Until the first pan, zoom or `fit()`, the viewer shows the scene through
/// the scene camera, including camera moves on the timeline. From then on it
/// keeps its own view, which playback does not move; `resetView()` goes back
/// to the scene camera.
#[wasm_bindgen]
pub struct Viewer {
    core: Rc<Core>,
}

// The viewer's insides, held weakly by its DOM listeners.
struct Core {
    scene: Rc<RefCell<ad::Scene>>,
    state: Rc<RefCell<State>>,
    frame: Rc<RefCell<Option<FrameClosure>>>,
    dom: RefCell<Option<Dom>>,
}

fn window() -> R<web_sys::Window> {
    web_sys::window().ok_or_else(|| err("no window"))
}

fn draw(st: &mut State, scene: &mut ad::Scene) {
    let w = st.canvas.width() as f32;
    let h = st.canvas.height() as f32;
    if w < 1.0 || h < 1.0 {
        return;
    }
    let data = with_view(st.view, scene, |s| RenderData::extract(s, w, h));
    let bg = scene.background();
    let clear = wgpu::Color { r: bg.r as f64, g: bg.g as f64, b: bg.b as f64, a: bg.a as f64 };
    let frame = match st.canvas.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            st.canvas.surface.configure(&st.canvas.device, &st.canvas.config);
            return;
        }
        _ => return,
    };
    let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
    st.renderer.render_frame(&st.canvas.device, &st.canvas.queue, &data, scene.draw_mode(), &view, clear);
    st.canvas.queue.present(frame);
}

/// One animation frame: advance the cursor while playing, draw, and ask for
/// the next frame unless playback stopped.
fn on_frame(scene: &Rc<RefCell<ad::Scene>>, state: &Rc<RefCell<State>>, frame: &Weak<RefCell<Option<FrameClosure>>>, ts: f64) {
    let (playing, cursor, cb) = {
        let mut st = state.borrow_mut();
        let mut sc = scene.borrow_mut();
        // The first frame after a start takes a nominal 16 ms; later ones are
        // clamped so a backgrounded tab does not jump the cursor.
        let dt = st.last_frame.map_or(0.016, |l| ((ts - l) / 1000.0) as f32).clamp(0.0, 0.1);
        st.last_frame = Some(ts);
        if st.transport.playing {
            let dur = sc.timeline_duration();
            let step = dt * sc.time_scale();
            let next = st.transport.advance(sc.cursor(), step, dur);
            sc.advance_to(next);
        }
        draw(&mut st, &mut sc);
        let playing = st.transport.playing;
        st.raf_id = None;
        if !playing {
            st.last_frame = None;
        }
        (playing, sc.cursor(), st.callbacks.get("frame").cloned())
    };
    // Called with no borrow held, so the handler may use the scene and viewer.
    if let Some(cb) = cb {
        report("frame", cb.call1(&JsValue::NULL, &cursor.into()));
    }
    if playing && state.borrow().transport.playing {
        if let Some(frame) = frame.upgrade() {
            request_frame(state, &frame);
        }
    }
}

fn request_frame(state: &Rc<RefCell<State>>, frame: &Rc<RefCell<Option<FrameClosure>>>) {
    if state.borrow().raf_id.is_some() {
        return;
    }
    let id = match (web_sys::window(), frame.borrow().as_ref()) {
        (Some(w), Some(f)) => w.request_animation_frame(f.as_ref().unchecked_ref()).ok(),
        _ => None,
    };
    state.borrow_mut().raf_id = id;
}

#[wasm_bindgen]
impl Viewer {
    /// Attach `scene` to `canvas`. Resolves once the GPU is ready; rejects
    /// when the browser has neither WebGPU nor WebGL2.
    ///
    /// Options, both off by default:
    ///
    /// - `autoResize`: keep the canvas's drawing buffer at its CSS size in
    ///   device pixels, following layout and `devicePixelRatio` changes;
    /// - `input`: listen to the canvas's pointer and wheel events, so that
    ///   dragging pans, the wheel zooms and clicks and hovers raise events.
    ///
    /// With `autoResize`, size the canvas with CSS: its buffer follows its
    /// box. Leave the options off to size the canvas and forward input
    /// yourself with `resize` and the `handle*` methods. With either option
    /// on, the viewer stays alive until `detach()` or `free()`, even if the
    /// page keeps no reference to it.
    ///
    /// ```js
    /// const viewer = await Viewer.create(canvas, scene, { autoResize: true, input: true });
    /// ```
    #[wasm_bindgen(unchecked_return_type = "Promise<Viewer>")]
    pub fn create(
        canvas: HtmlCanvasElement,
        scene: &Scene,
        #[wasm_bindgen(unchecked_optional_param_type = "{ autoResize?: boolean; input?: boolean }")] options: JsValue,
    ) -> js_sys::Promise {
        let scene = scene.inner.clone();
        let o: R<CreateOpts> = opts(&options);
        wasm_bindgen_futures::future_to_promise(async move {
            let o = o.map_err(JsValue::from)?;
            let gpu = Canvas::new(canvas.clone()).await?;
            let renderer = SceneRenderer::new(&gpu.device, gpu.config.format);
            let mut transport = Transport::default();
            transport.playing = false;
            let state = Rc::new(RefCell::new(State {
                canvas: gpu,
                renderer,
                transport,
                last_frame: None,
                callbacks: HashMap::new(),
                hover: None,
                drag: Drag::default(),
                raf_id: None,
                view: None,
            }));
            let frame: Rc<RefCell<Option<FrameClosure>>> = Rc::new(RefCell::new(None));
            let (sc, st, weak) = (scene.clone(), state.clone(), Rc::downgrade(&frame));
            *frame.borrow_mut() = Some(Closure::new(move |ts: f64| on_frame(&sc, &st, &weak, ts)));
            let core = Rc::new(Core { scene, state, frame, dom: RefCell::new(None) });
            let attached = o.input || o.auto_resize;
            attach(&core, canvas, o)?;
            let viewer = JsValue::from(Viewer { core: core.clone() });
            core.render();
            // The listeners hold the viewer weakly; holding its JS object here
            // stops the garbage collector from freeing it while they are on.
            if attached && let Some(d) = core.dom.borrow_mut().as_mut() {
                d.keep_alive = Some(viewer.clone());
            }
            Ok(viewer)
        })
    }

    /// The scene this viewer shows (the same scene, not a copy).
    #[wasm_bindgen(getter)]
    pub fn scene(&self) -> Scene {
        Scene { inner: self.core.scene.clone() }
    }

    /// Draw the scene now.
    pub fn render(&self) {
        self.core.render();
    }

    /// Frame every entity shown at the cursor, with `padding` world units
    /// around them (default 1). This moves the viewer's own view, like a pan
    /// or a zoom: the scene camera is left alone.
    pub fn fit(&self, padding: Option<f32>) {
        {
            let mut st = self.core.state.borrow_mut();
            let mut sc = self.core.scene.borrow_mut();
            let scripted = sc.camera().mode;
            let (w, h) = (st.canvas.width() as f32, st.canvas.height() as f32);
            sc.fit_to_content_in(padding.unwrap_or(1.0), w, h);
            st.view = Some(std::mem::replace(&mut sc.camera_mut().mode, scripted));
        }
        self.core.redraw_if_paused();
    }

    /// Drop the viewer's own view and follow the scene camera again.
    #[wasm_bindgen(js_name = resetView)]
    pub fn reset_view(&self) {
        self.core.state.borrow_mut().view = None;
        self.core.redraw_if_paused();
    }

    /// Resize the drawing surface to `width × height` pixels and redraw.
    /// The `autoResize` option of `create` does this by itself.
    pub fn resize(&self, width: u32, height: u32) {
        self.core.resize(width, height);
    }

    /// Append `sequence` to the scene and play from the cursor at `speed`
    /// (default 1). Throws on a compile error.
    pub fn play(
        &self,
        sequence: &Sequence,
        #[wasm_bindgen(unchecked_optional_param_type = "{ speed?: number }")] options: JsValue,
    ) -> R<()> {
        let o: PlayOpts = opts(&options)?;
        self.core.scene.borrow_mut().append(&sequence.inner).map_err(err)?;
        self.core.state.borrow_mut().transport.speed = o.speed;
        self.resume();
        Ok(())
    }

    /// Start or resume playback. At the end of the timeline it plays again
    /// from `t = 0`.
    pub fn resume(&self) {
        {
            let mut sc = self.core.scene.borrow_mut();
            if sc.cursor() >= sc.timeline_duration() {
                sc.seek(0.0);
            }
        }
        {
            let mut st = self.core.state.borrow_mut();
            st.transport.playing = true;
            st.last_frame = None;
        }
        request_frame(&self.core.state, &self.core.frame);
    }

    /// Pause, holding the cursor.
    pub fn pause(&self) {
        let mut st = self.core.state.borrow_mut();
        st.transport.playing = false;
        st.last_frame = None;
        if let (Some(id), Some(w)) = (st.raf_id.take(), web_sys::window()) {
            let _ = w.cancel_animation_frame(id);
        }
    }

    /// Whether the timeline is playing.
    #[wasm_bindgen(getter, js_name = isPlaying)]
    pub fn is_playing(&self) -> bool {
        self.core.state.borrow().transport.playing
    }

    /// Set the playback rate (1 is the scene's own `timeScale`, 2 twice as fast).
    #[wasm_bindgen(js_name = setSpeed)]
    pub fn set_speed(&self, speed: f32) {
        self.core.state.borrow_mut().transport.speed = speed;
    }

    /// Pause and show the scene at `time`.
    pub fn seek(&self, time: f32) {
        self.pause();
        self.core.scene.borrow_mut().seek(time);
        self.render();
    }

    // Events and input

    /// Call `callback` on `event`:
    ///
    /// - `"frame"` `(cursor)`: after each frame drawn while playing;
    /// - `"entityClick"` `(entity, distance)`: a click on an atom, trap or shape;
    /// - `"backgroundClick"` `(x, y)`: a click on empty space, in world units;
    /// - `"entityHover"` `(entity)`: the pointer moved onto an entity;
    /// - `"hoverClear"` `()`: the pointer left it;
    /// - `"viewChange"` `()`: the user panned the view with a drag longer
    ///   than a click, or zoomed it with the wheel (`fit` and `resetView` do
    ///   not raise it).
    ///
    /// One callback per event; a new one replaces the old.
    pub fn on(&self, event: &str, callback: js_sys::Function) {
        self.core.state.borrow_mut().callbacks.insert(event.to_string(), callback);
    }

    /// Remove the callback for `event`.
    pub fn off(&self, event: &str) {
        self.core.state.borrow_mut().callbacks.remove(event);
    }

    /// Forward a `mousedown` at canvas pixel `(x, y)`. Only the primary
    /// button (`0`) is used. Not needed with the `input` option of
    /// `create`, which listens to the canvas itself.
    ///
    /// ```js
    /// canvas.addEventListener("mousedown", (e) => viewer.handleMouseDown(e.offsetX, e.offsetY, e.button));
    /// ```
    #[wasm_bindgen(js_name = handleMouseDown)]
    pub fn handle_mouse_down(&self, x: f32, y: f32, button: u32) {
        self.core.mouse_down(x, y, button);
    }

    /// Forward a `mouseup`. A release within a few pixels of the press is a
    /// click and raises `entityClick` or `backgroundClick`.
    #[wasm_bindgen(js_name = handleMouseUp)]
    pub fn handle_mouse_up(&self, x: f32, y: f32, button: u32) {
        self.core.mouse_up(x, y, button);
    }

    /// Forward a `mousemove`: a drag pans the view, a plain move raises
    /// hover events.
    #[wasm_bindgen(js_name = handleMouseMove)]
    pub fn handle_mouse_move(&self, x: f32, y: f32) {
        self.core.mouse_move(x, y);
    }

    /// Forward a `wheel` event's `deltaY`: scrolling zooms the view.
    #[wasm_bindgen(js_name = handleWheel)]
    pub fn handle_wheel(&self, delta_y: f32) {
        self.core.wheel(delta_y);
    }

    /// Stop the resizing and input handling turned on by the options of
    /// `create`. Freeing the viewer does this too.
    pub fn detach(&self) {
        self.core.dom.borrow_mut().take();
    }

    /// The world point under canvas pixel `(x, y)`, as `[x, y]`.
    #[wasm_bindgen(js_name = screenToWorld, unchecked_return_type = "[number, number]")]
    pub fn screen_to_world(&self, x: f32, y: f32) -> JsValue {
        vec2_js(self.core.world(x, y))
    }

    /// The atoms, traps and shapes under canvas pixel `(x, y)`, within
    /// `radius` world units (default 0.5), closest first.
    #[wasm_bindgen(unchecked_return_type = "{ entity: Atom | Trap | Shape; distance: number }[]")]
    pub fn pick(&self, x: f32, y: f32, radius: Option<f32>) -> JsValue {
        let world = self.core.world(x, y);
        hits_js(&self.core.scene.borrow().pick(world, radius.unwrap_or(0.5)))
    }

    // Export

    /// Draw the scene offscreen at `width × height` pixels and resolve to its
    /// RGBA8 pixels (`width * height * 4` bytes, row-major, top row first).
    /// Only the GPU readback is awaited: the scene stays usable meanwhile.
    #[wasm_bindgen(js_name = renderToBuffer, unchecked_return_type = "Promise<Uint8Array>")]
    pub fn render_to_buffer(
        &self,
        width: u32,
        height: u32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ background?: Color }")] options: JsValue,
    ) -> R<js_sys::Promise> {
        let o: BackgroundOpts = opts(&options)?;
        let (w, h) = (width.max(1), height.max(1));
        let mut st = self.core.state.borrow_mut();
        let mut sc = self.core.scene.borrow_mut();
        let bg = o.background.map_or(*sc.background(), |c| c.0);
        // Owned handles: the readback future must not borrow the viewer.
        let device = st.canvas.device.clone();
        let format = st.canvas.config.format;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atomdance.offscreen"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let data = with_view(st.view, &mut sc, |s| RenderData::extract(s, w as f32, h as f32));
        let clear = wgpu::Color { r: bg.r as f64, g: bg.g as f64, b: bg.b as f64, a: bg.a as f64 };
        let st = &mut *st;
        st.renderer.render_frame(&device, &st.canvas.queue, &data, sc.draw_mode(), &view, clear);

        // Texture-to-buffer copies need rows aligned to 256 bytes; the
        // padding is stripped after readback.
        let unpadded = w * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = unpadded.div_ceil(align) * align;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atomdance.offscreen.readback"),
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        st.canvas.queue.submit(Some(encoder.finish()));
        Ok(wasm_bindgen_futures::future_to_promise(async move {
            let mut bytes = read_back(&device, &buffer, unpadded, padded, h).await?;
            // The offscreen target shares the surface format, which is BGRA on
            // some platforms; the documented output is RGBA.
            if matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb) {
                bytes.chunks_exact_mut(4).for_each(|px| px.swap(0, 2));
            }
            Ok(js_sys::Uint8Array::from(bytes.as_slice()).into())
        }))
    }
}

impl Core {
    fn render(&self) {
        draw(&mut self.state.borrow_mut(), &mut self.scene.borrow_mut());
    }

    fn resize(&self, width: u32, height: u32) {
        self.state.borrow_mut().canvas.resize(width, height);
        self.render();
    }

    fn mouse_down(&self, x: f32, y: f32, button: u32) {
        if button == 0 {
            let mut st = self.state.borrow_mut();
            st.drag = Drag { dragging: true, press: Some((x, y)), last: Some((x, y)) };
        }
    }

    fn mouse_up(&self, x: f32, y: f32, button: u32) {
        if button != 0 {
            return;
        }
        let press = {
            let mut st = self.state.borrow_mut();
            st.drag.dragging = false;
            st.drag.press.take()
        };
        if let Some((px, py)) = press {
            if (x - px).abs() < CLICK_SLOP && (y - py).abs() < CLICK_SLOP {
                self.click(x, y);
            }
        }
    }

    // A cancelled press (the browser took over the pointer) ends the drag without a click.
    fn cancel_drag(&self) {
        self.state.borrow_mut().drag = Drag::default();
    }

    fn mouse_move(&self, x: f32, y: f32) {
        let (dragging, prev, press, h) = {
            let mut st = self.state.borrow_mut();
            let prev = st.drag.last.replace((x, y));
            (st.drag.dragging, prev, st.drag.press, st.canvas.height() as f32)
        };
        if !dragging {
            self.hover(x, y);
            return;
        }
        let Some((px, py)) = prev else { return };
        self.view_mut().pan_pixels(x - px, y - py, h);
        self.redraw_if_paused();
        // A press that stays within click distance is a click, not a pan.
        if press.is_some_and(|(qx, qy)| (x - qx).abs() >= CLICK_SLOP || (y - qy).abs() >= CLICK_SLOP) {
            self.emit("viewChange", &[]);
        }
    }

    fn wheel(&self, delta_y: f32) {
        self.view_mut().zoom_by(1.0 - delta_y / 60.0 * 0.1);
        self.redraw_if_paused();
        self.emit("viewChange", &[]);
    }

    fn world(&self, x: f32, y: f32) -> Vec2 {
        let (w, h, view) = {
            let st = self.state.borrow();
            (st.canvas.width() as f32, st.canvas.height() as f32, st.view)
        };
        with_view(view, &mut self.scene.borrow_mut(), |s| s.screen_to_world(x, y, w, h))
    }

    // The viewer's own view, starting from the scene camera on first use.
    fn view_mut(&self) -> std::cell::RefMut<'_, CameraMode> {
        let scripted = self.scene.borrow().camera().mode;
        std::cell::RefMut::map(self.state.borrow_mut(), |st| st.view.get_or_insert(scripted))
    }

    fn redraw_if_paused(&self) {
        if !self.state.borrow().transport.playing {
            self.render();
        }
    }

    fn emit(&self, event: &str, args: &[JsValue]) {
        let cb = self.state.borrow().callbacks.get(event).cloned();
        if let Some(cb) = cb {
            report(event, cb.apply(&JsValue::NULL, &args.iter().collect::<js_sys::Array>()));
        }
    }

    fn click(&self, x: f32, y: f32) {
        let world = self.world(x, y);
        let hit = self.scene.borrow().pick(world, 0.5).into_iter().next();
        match hit {
            Some(hit) => self.emit("entityClick", &[entity_js(hit.entity), hit.distance.into()]),
            None => self.emit("backgroundClick", &[world.x.into(), world.y.into()]),
        }
    }

    fn hover(&self, x: f32, y: f32) {
        let world = self.world(x, y);
        let current = self.scene.borrow().pick(world, 0.3).first().map(|h| h.entity);
        let changed = {
            let mut st = self.state.borrow_mut();
            let changed = current != st.hover;
            st.hover = current;
            changed
        };
        if changed {
            match current {
                Some(e) => self.emit("entityHover", &[entity_js(e)]),
                None => self.emit("hoverClear", &[]),
            }
        }
    }

    // Size the canvas buffer to its CSS box in device pixels.
    fn fit_canvas(&self) {
        let (canvas, rearm) = match self.dom.borrow().as_ref() {
            Some(d) => (d.canvas.clone(), d.dpr_query.as_ref().is_some_and(|q| !q.matches())),
            None => return,
        };
        let dpr = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio());
        let dpr = if dpr > 0.0 { dpr } else { 1.0 };
        let r = canvas.get_bounding_client_rect();
        let w = ((r.width() * dpr).round() as u32).max(1);
        let h = ((r.height() * dpr).round() as u32).max(1);
        if canvas.width() != w || canvas.height() != h {
            canvas.set_width(w);
            canvas.set_height(h);
            self.resize(w, h);
        }
        if rearm && let Some(d) = self.dom.borrow_mut().as_mut() {
            d.watch_dpr();
        }
    }
}

type Listener = Closure<dyn FnMut(web_sys::Event)>;
type Handler = fn(&Core, &HtmlCanvasElement, web_sys::Event);

/// The DOM hooks set up by the options of `Viewer.create`. Dropping it
/// removes them.
struct Dom {
    canvas: HtmlCanvasElement,
    listeners: Vec<(&'static str, Listener)>,
    observer: Option<web_sys::ResizeObserver>,
    on_resize: Option<Closure<dyn FnMut()>>,
    // `(resolution: Ndppx)` only reports leaving the current ratio, so it is
    // replaced with a query for the new ratio after each change.
    dpr_query: Option<web_sys::MediaQueryList>,
    // The canvas's inline `touch-action` before `input` set it to `none`.
    touch_action: Option<String>,
    keep_alive: Option<JsValue>,
}

impl Dom {
    fn watch_dpr(&mut self) {
        let Some(cb) = &self.on_resize else { return };
        if let Some(q) = self.dpr_query.take() {
            let _ = q.remove_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        }
        let Some(w) = web_sys::window() else { return };
        let query = format!("(resolution: {}dppx)", w.device_pixel_ratio());
        if let Ok(Some(q)) = w.match_media(&query) {
            let _ = q.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
            self.dpr_query = Some(q);
        }
    }
}

impl Drop for Dom {
    fn drop(&mut self) {
        for (name, l) in &self.listeners {
            let _ = self.canvas.remove_event_listener_with_callback(name, l.as_ref().unchecked_ref());
        }
        if let Some(o) = &self.observer {
            o.disconnect();
        }
        if let (Some(q), Some(cb)) = (&self.dpr_query, &self.on_resize) {
            let _ = q.remove_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        }
        if let Some(prev) = &self.touch_action {
            let _ = self.canvas.style().set_property("touch-action", prev);
        }
    }
}

/// An event's position in canvas pixels, which differ from CSS pixels on
/// high-DPI screens and on canvases stretched by CSS.
fn to_canvas(canvas: &HtmlCanvasElement, e: &web_sys::MouseEvent) -> (f32, f32) {
    let r = canvas.get_bounding_client_rect();
    let x = (e.client_x() as f64 - r.left()) * (canvas.width() as f64 / r.width());
    let y = (e.client_y() as f64 - r.top()) * (canvas.height() as f64 / r.height());
    (x as f32, y as f32)
}

// The listeners hold the viewer weakly, so they neither keep it alive nor
// outlive it. After a panic the viewer's state may be left borrowed, and every
// call would throw again; they go quiet instead.
fn attach(core: &Rc<Core>, canvas: HtmlCanvasElement, o: CreateOpts) -> Result<(), JsValue> {
    let mut dom = Dom {
        canvas: canvas.clone(),
        listeners: Vec::new(),
        observer: None,
        on_resize: None,
        dpr_query: None,
        touch_action: None,
        keep_alive: None,
    };
    if o.input {
        // Otherwise the browser takes a touch drag for a page pan and cancels it.
        let style = canvas.style();
        dom.touch_action = Some(style.get_property_value("touch-action")?);
        style.set_property("touch-action", "none")?;
        let handlers: [(&'static str, Handler); 5] = [
            ("pointerdown", |c, cv, e| {
                let e: web_sys::PointerEvent = e.unchecked_into();
                // Keep receiving moves while a drag leaves the canvas.
                let _ = cv.set_pointer_capture(e.pointer_id());
                let (x, y) = to_canvas(cv, &e);
                c.mouse_down(x, y, e.button() as u32);
            }),
            ("pointerup", |c, cv, e| {
                let e: web_sys::PointerEvent = e.unchecked_into();
                let (x, y) = to_canvas(cv, &e);
                c.mouse_up(x, y, e.button() as u32);
            }),
            ("pointercancel", |c, _, _| c.cancel_drag()),
            ("pointermove", |c, cv, e| {
                let (x, y) = to_canvas(cv, e.unchecked_ref());
                c.mouse_move(x, y);
            }),
            ("wheel", |c, _, e| {
                e.prevent_default();
                c.wheel(e.unchecked_ref::<web_sys::WheelEvent>().delta_y() as f32);
            }),
        ];
        // Not passive, so the wheel handler can stop the page from scrolling.
        let options = web_sys::AddEventListenerOptions::new();
        options.set_passive(false);
        for (name, handler) in handlers {
            let (weak, cv) = (Rc::downgrade(core), canvas.clone());
            let l: Listener = Closure::new(move |e: web_sys::Event| {
                // Only the first finger or the mouse: a second finger would make the view jump.
                let secondary = e.dyn_ref::<web_sys::PointerEvent>().is_some_and(|p| !p.is_primary());
                if let Some(c) = weak.upgrade().filter(|_| !secondary && !PANICKED.load(Ordering::Relaxed)) {
                    handler(&c, &cv, e);
                }
            });
            canvas.add_event_listener_with_callback_and_add_event_listener_options(
                name,
                l.as_ref().unchecked_ref(),
                &options,
            )?;
            dom.listeners.push((name, l));
        }
    }
    if o.auto_resize {
        let weak = Rc::downgrade(core);
        let cb: Closure<dyn FnMut()> = Closure::new(move || {
            if let Some(c) = weak.upgrade().filter(|_| !PANICKED.load(Ordering::Relaxed)) {
                c.fit_canvas();
            }
        });
        let observer = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref())?;
        observer.observe(&canvas);
        dom.observer = Some(observer);
        dom.on_resize = Some(cb);
        dom.watch_dpr();
    }
    *core.dom.borrow_mut() = Some(dom);
    if o.auto_resize {
        core.fit_canvas();
    }
    Ok(())
}

// Freeing the viewer stops its frame loop and removes its DOM listeners; they
// would otherwise be called after it is gone.
impl Drop for Viewer {
    fn drop(&mut self) {
        if let (Some(id), Some(w)) = (self.core.state.borrow_mut().raf_id.take(), web_sys::window()) {
            let _ = w.cancel_animation_frame(id);
        }
        self.core.frame.borrow_mut().take();
        self.core.dom.borrow_mut().take();
    }
}

/// Resolve on the browser's next task (a zero-delay timer), so it can make GPU progress.
async fn yield_to_browser() -> Result<(), JsValue> {
    let window = window().map_err(JsValue::from)?;
    let timer = js_sys::Promise::new(&mut |resolve, reject| {
        if let Err(e) = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0) {
            let _ = reject.call1(&JsValue::NULL, &e);
        }
    });
    wasm_bindgen_futures::JsFuture::from(timer).await?;
    Ok(())
}

/// Map `buffer` and copy out `height` rows of `unpadded` bytes, dropping the row padding.
async fn read_back(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    unpadded: u32,
    padded: u32,
    height: u32,
) -> Result<Vec<u8>, JsValue> {
    let slice = buffer.slice(..);
    let (sender, mut receiver) = futures_channel::oneshot::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    // The browser cannot block on the GPU: WebGPU completes the map from its own event
    // loop, WebGL2 only when the device is polled. So poll, and yield to the browser
    // between polls until the map completes.
    let mapped = loop {
        let _ = device.poll(wgpu::PollType::Poll);
        match receiver.try_recv() {
            Ok(Some(result)) => break result,
            Ok(None) => yield_to_browser().await?,
            Err(e) => return Err(JsValue::from_str(&format!("map channel closed: {e}"))),
        }
    };
    mapped.map_err(|e| JsValue::from_str(&format!("buffer map failed: {e:?}")))?;
    let data = slice
        .get_mapped_range()
        .map_err(|e| JsValue::from_str(&format!("buffer map range failed: {e:?}")))?;
    let mut out = Vec::with_capacity((unpadded * height) as usize);
    for row in 0..height {
        let start = (row * padded) as usize;
        out.extend_from_slice(&data[start..start + unpadded as usize]);
    }
    drop(data);
    buffer.unmap();
    Ok(out)
}

// An exception in a handler must not stop the frame loop, but it must not
// vanish either.
fn report(event: &str, result: Result<JsValue, JsValue>) {
    if let Err(e) = result {
        log::error!("atomdance: \"{event}\" handler threw: {e:?}");
    }
}
