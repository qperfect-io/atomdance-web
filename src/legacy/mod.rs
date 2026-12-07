// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! The deprecated `Js*` classes, kept unchanged next to the current API
//! for one release so code written against them keeps working.
//!
//! Each class logs one console warning per page the first time it is
//! constructed. The `CHANGELOG.md` migration table maps every old name to
//! its replacement.

mod convert;
mod document;
mod events;
mod gantt;
mod gantt_view;
mod sequence;
mod snapshot;
mod zone;

use std::cell::RefCell;
use std::collections::HashMap;

use atomdance_render::{RenderData, SceneRenderer, SvgOptions, export_svg};
use atomdance_scene::helpers;
use atomdance_scene::*;
use glam::{Vec2, Vec3};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::canvas::Canvas;
use convert::*;

pub use document::JsDocument;
pub use gantt_view::JsGanttView;
pub use sequence::JsSequence;
pub use snapshot::JsSnapshot;
pub use zone::JsZone;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = warn)]
    fn console_warn(message: &str);
}

thread_local! {
    static WARNED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Log that `class` is deprecated, once per class per page.
fn warn_deprecated(class: &'static str, replacement: &str) {
    let first = WARNED.with_borrow_mut(|warned| {
        let first = !warned.contains(&class);
        if first {
            warned.push(class);
        }
        first
    });
    if first {
        console_warn(&format!(
            "atomdance: {class} is deprecated and will be removed in the next release; use {replacement} instead."
        ));
    }
}

/// Resolve on the browser's next task (a zero-delay timer), so it can make GPU progress.
/// Fails, rather than never resolving, when there is no window to set the timer on.
async fn yield_to_browser() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window to yield to"))?;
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
        let end = start + unpadded as usize;
        out.extend_from_slice(&data[start..end]);
    }
    drop(data);
    buffer.unmap();

    Ok(out)
}

/// A scene bound to an HTML canvas with built-in rendering, event
/// dispatch, and hit-testing.  One [`JsScene`] owns one WebGPU (or WebGL2) surface
/// and one [`Scene`]; create it with [`JsScene::create`] and drive it
/// from a `requestAnimationFrame` loop calling
/// [`tickAndRender`](JsScene::tick_and_render).
///
/// @deprecated Use `Scene` for the model and `Viewer` to draw and play it.
#[wasm_bindgen]
pub struct JsScene {
    scene: Scene,
    canvas: Canvas,
    renderer: SceneRenderer,
    draw_mode: DrawMode,
    callbacks: HashMap<String, js_sys::Function>,
    hover_state: Option<EntityRef>,
    drag_state: DragState,
    last_frame_time: Option<f64>,
    // This wrapper is the driver: it owns the playback clock (the scene is a
    // pure function of its cursor) and advances the cursor each frame.
    transport: Transport,
}

#[derive(Default)]
struct DragState {
    dragging: bool,
    press_pos: Option<(f32, f32)>,
    last_cursor: Option<(f32, f32)>,
}

#[wasm_bindgen]
impl JsScene {
    /// Create a new scene attached to a canvas element.
    /// Use `await JsScene.create(canvas)` from JavaScript.
    #[wasm_bindgen(js_name = create)]
    pub async fn create(canvas: HtmlCanvasElement) -> Result<JsScene, JsValue> {
        warn_deprecated("JsScene", "Scene and Viewer");
        let cvs = Canvas::new(canvas).await?;
        let renderer = SceneRenderer::new(&cvs.device, cvs.config.format);
        let scene = Scene::new();

        Ok(JsScene {
            scene,
            canvas: cvs,
            renderer,
            draw_mode: DrawMode::Default,
            callbacks: HashMap::new(),
            hover_state: None,
            drag_state: DragState::default(),
            last_frame_time: None,
            transport: Transport::default(),
        })
    }

    // Rendering

    /// Render a single frame.
    pub fn render(&mut self) {
        let w = self.canvas.width() as f32;
        let h = self.canvas.height() as f32;
        if w < 1.0 || h < 1.0 {
            return;
        }

        let data = RenderData::extract(&self.scene, w, h);
        let bg = self.scene.background();
        let clear = wgpu::Color {
            r: bg.r as f64,
            g: bg.g as f64,
            b: bg.b as f64,
            a: bg.a as f64,
        };

        let frame = match self.canvas.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated
            | wgpu::CurrentSurfaceTexture::Lost => {
                self.canvas
                    .surface
                    .configure(&self.canvas.device, &self.canvas.config);
                return;
            }
            _ => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.renderer.render_frame(
            &self.canvas.device,
            &self.canvas.queue,
            &data,
            &self.draw_mode,
            &view,
            clear,
        );

        self.canvas.queue.present(frame);
    }

    /// Resize the rendering surface.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.canvas.resize(width, height);
    }

    /// Drive one frame of the built-in playback loop — call from
    /// `requestAnimationFrame`.  `timestamp` is the `DOMHighResTimeStamp`
    /// rAF passes to its callback (milliseconds since document start).
    ///
    /// This is the browser's playback clock: while playing (see
    /// [`play`](JsScene::play) / [`resume`](JsScene::resume)) it advances the
    /// cursor by the elapsed wall-clock time — scaled by the scene's
    /// time-scale and the transport speed — then renders.  It is the web
    /// analogue of the background viewer thread in the Python and Julia
    /// wrappers.
    ///
    /// ```js
    /// function loop(t) {
    ///     scene.tickAndRender(t);
    ///     requestAnimationFrame(loop);
    /// }
    /// requestAnimationFrame(loop);
    /// ```
    #[wasm_bindgen(js_name = tickAndRender)]
    pub fn tick_and_render(&mut self, timestamp: f64) {
        // First call seeds a dummy 16ms step so animations don't jump.
        // Every later call clamps the delta to avoid huge leaps after
        // a long background tab pause.
        let dt = self
            .last_frame_time
            .map(|last| ((timestamp - last) / 1000.0) as f32)
            .unwrap_or(0.016)
            .clamp(0.0, 0.1);
        self.last_frame_time = Some(timestamp);
        if self.transport.playing {
            let dur = self.scene.timeline_duration();
            let step = dt * self.scene.time_scale();
            let next = self.transport.advance(self.scene.cursor(), step, dur);
            self.scene.advance_to(next);
        }
        self.render();
    }

    // Entity creation

    /// Add a trap. `kind`: 0 = Static, 1 = Dynamic. Returns entity ID.
    #[wasm_bindgen(js_name = addTrap)]
    pub fn add_trap(&mut self, x: f32, y: f32, kind: u32) -> f64 {
        let k = if kind == 1 {
            TrapKind::Dynamic
        } else {
            TrapKind::Static
        };
        id_to_js(self.scene.add_trap(Trap::new(Vec3::new(x, y, 0.0), k)))
    }

    /// Add an atom. Returns entity ID.
    #[wasm_bindgen(js_name = addAtom)]
    pub fn add_atom(&mut self, x: f32, y: f32) -> f64 {
        id_to_js(self.scene.add_atom(Atom::new(Vec3::new(x, y, 0.0))))
    }

    /// Remove a trap by ID.
    #[wasm_bindgen(js_name = removeTrap)]
    pub fn remove_trap(&mut self, id: f64) {
        self.scene.remove_trap(js_to_trap_id(id));
    }

    /// Remove an atom by ID.
    #[wasm_bindgen(js_name = removeAtom)]
    pub fn remove_atom(&mut self, id: f64) {
        self.scene.remove_atom(js_to_atom_id(id));
    }

    /// Remove a shape by ID.
    #[wasm_bindgen(js_name = removeShape)]
    pub fn remove_shape(&mut self, id: f64) {
        self.scene.remove_shape(js_to_shape_id(id));
    }

    // Shape creation

    /// Add a filled axis-aligned rectangle between `(minX, minY)` and
    /// `(maxX, maxY)`.
    #[wasm_bindgen(js_name = addRect)]
    pub fn add_rect(
        &mut self,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) -> f64 {
        id_to_js(self.scene.add_shape(Shape::rect(
            Vec3::new(min_x, min_y, 0.0),
            Vec3::new(max_x, max_y, 0.0),
            ShapeStyle::filled(Color::rgba(r, g, b, a)),
        )))
    }

    /// Add a filled circle centred at `(cx, cy)` with the given world-space radius.
    #[wasm_bindgen(js_name = addCircle)]
    pub fn add_circle(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) -> f64 {
        id_to_js(self.scene.add_shape(Shape::circle(
            Vec3::new(cx, cy, 0.0),
            radius,
            ShapeStyle::filled(Color::rgba(r, g, b, a)),
        )))
    }

    /// Add a straight line segment from `(x0, y0)` to `(x1, y1)`.
    #[wasm_bindgen(js_name = addLine)]
    pub fn add_line(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        width: f32,
    ) -> f64 {
        id_to_js(self.scene.add_shape(Shape::line(
            vec![Vec3::new(x0, y0, 0.0), Vec3::new(x1, y1, 0.0)],
            ShapeStyle::stroked(Stroke::new(Color::rgba(r, g, b, a), width)),
        )))
    }

    /// Add a centred text label on the `Overlay` layer.
    #[wasm_bindgen(js_name = addText)]
    pub fn add_text(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) -> f64 {
        id_to_js(self.scene.add_shape(Shape {
            kind: ShapeKind::Text {
                position: Vec3::new(x, y, 0.0),
                text: text.to_string(),
                anchor: Anchor::Center,
                rotation: 0.0,
                scale: DEFAULT_TEXT_SCALE,
                font: None,
                weight: DEFAULT_FONT_WEIGHT,
            },
            style: ShapeStyle {
                fill: Some(Color::rgba(r, g, b, a)),
                stroke: None,
                opacity: 1.0,
                layer: Layer::Overlay,
                label: None,
            },
            visible: true,
        }))
    }

    /// Add an arrow from `(x0, y0)` to `(x1, y1)`.  `width` controls
    /// the stroke thickness; the arrowhead size is derived from it.
    #[wasm_bindgen(js_name = addArrow)]
    pub fn add_arrow(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        width: f32,
    ) -> f64 {
        id_to_js(self.scene.add_shape(Shape {
            kind: ShapeKind::Arrow {
                from: Vec3::new(x0, y0, 0.0),
                to: Vec3::new(x1, y1, 0.0),
            },
            style: ShapeStyle::stroked(Stroke::new(Color::rgba(r, g, b, a), width)),
            visible: true,
        }))
    }

    /// Add a polygon shape.
    ///
    /// `points` is a flat `Float32Array` of xy pairs
    /// (`[x0, y0, x1, y1, …]`).  `style` is an optional style options
    /// object (see [`setShapeStyle`](#setShapeStyle)); `null` or
    /// `undefined` falls back to a filled polygon using `[r, g, b, a]`.
    #[wasm_bindgen(js_name = addPolygon)]
    pub fn add_polygon(
        &mut self,
        points: Vec<f32>,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        style: JsValue,
    ) -> f64 {
        let verts: Vec<Vec3> = points
            .chunks_exact(2)
            .map(|p| Vec3::new(p[0], p[1], 0.0))
            .collect();
        let mut shape_style = ShapeStyle::filled(Color::rgba(r, g, b, a));
        apply_shape_style(&mut shape_style, &style);
        id_to_js(self.scene.add_shape(Shape {
            kind: ShapeKind::Polygon { vertices: verts },
            style: shape_style,
            visible: true,
        }))
    }

    /// Show or hide a shape without removing it.
    #[wasm_bindgen(js_name = setShapeVisible)]
    pub fn set_shape_visible(&mut self, id: f64, visible: bool) {
        self.scene.set_shape_visible(js_to_shape_id(id), visible);
    }

    /// Replace a shape's fill color.  Prefer [`setShapeStyle`](JsScene::set_shape_style)
    /// when touching several style fields at once.
    #[wasm_bindgen(js_name = setShapeFill)]
    pub fn set_shape_fill(&mut self, id: f64, r: f32, g: f32, b: f32, a: f32) {
        self.scene
            .set_shape_fill(js_to_shape_id(id), Some(Color::rgba(r, g, b, a)));
    }

    /// Replace a shape's stroke color and width.
    #[wasm_bindgen(js_name = setShapeStroke)]
    pub fn set_shape_stroke(&mut self, id: f64, r: f32, g: f32, b: f32, a: f32, width: f32) {
        self.scene.set_shape_stroke(
            js_to_shape_id(id),
            Some(Stroke::new(Color::rgba(r, g, b, a), width)),
        );
    }

    /// Replace a shape's opacity multiplier (`0.0..=1.0`).
    #[wasm_bindgen(js_name = setShapeOpacity)]
    pub fn set_shape_opacity(&mut self, id: f64, opacity: f32) {
        self.scene.set_shape_opacity(js_to_shape_id(id), opacity);
    }

    // Position

    /// Move a trap to a new `(x, y)` without animation.
    #[wasm_bindgen(js_name = setTrapPosition)]
    pub fn set_trap_position(&mut self, id: f64, x: f32, y: f32) {
        self.scene
            .set_trap_position(js_to_trap_id(id), Vec3::new(x, y, 0.0));
    }

    /// Move an atom to a new `(x, y)` without animation.
    #[wasm_bindgen(js_name = setAtomPosition)]
    pub fn set_atom_position(&mut self, id: f64, x: f32, y: f32) {
        self.scene
            .set_atom_position(js_to_atom_id(id), Vec3::new(x, y, 0.0));
    }

    /// Replace an atom's color without animation.  Prefer
    /// [`setAtomStyle`](JsScene::set_atom_style) when touching several
    /// fields at once.
    #[wasm_bindgen(js_name = setAtomColor)]
    pub fn set_atom_color(&mut self, id: f64, r: f32, g: f32, b: f32, a: f32) {
        self.scene
            .set_atom_color(js_to_atom_id(id), Color::rgba(r, g, b, a));
    }

    /// Show or hide an atom.
    #[wasm_bindgen(js_name = setAtomVisible)]
    pub fn set_atom_visible(&mut self, id: f64, visible: bool) {
        self.scene.set_atom_visible(js_to_atom_id(id), visible);
    }

    /// Show or hide a trap.
    #[wasm_bindgen(js_name = setTrapVisible)]
    pub fn set_trap_visible(&mut self, id: f64, visible: bool) {
        self.scene.set_trap_visible(js_to_trap_id(id), visible);
    }

    // Entity styles

    /// Set properties of an atom's style.  `opts` is a partial options
    /// object — only the keys you provide are changed.
    ///
    /// Keys: `color`, `radius`, `shape`, `opacity`, `glow`,
    /// `glowRadius`, `glowCore`, `border` (`{ color, width }` or null),
    /// `label` (string, `{ text, color, scale, anchor, offset }`,
    /// or null).
    #[wasm_bindgen(js_name = setAtomStyle)]
    pub fn set_atom_style(&mut self, id: f64, opts: JsValue) {
        if let Some(atom) = self.scene.atom_mut(js_to_atom_id(id)) {
            apply_atom_style(&mut atom.style, &opts);
        }
    }

    /// Set properties of a trap's style.  `opts` is a partial options
    /// object — only the keys you provide are changed.
    ///
    /// Keys: `color`, `radius`, `shape`, `opacity`, `glow`,
    /// `glowRadius`, `glowCore`, `strokeWidth`, `label`.
    #[wasm_bindgen(js_name = setTrapStyle)]
    pub fn set_trap_style(&mut self, id: f64, opts: JsValue) {
        if let Some(trap) = self.scene.trap_mut(js_to_trap_id(id)) {
            apply_trap_style(&mut trap.style, &opts);
        }
    }

    /// Set properties of a shape's style.  `opts` is a partial options
    /// object.  Keys: `fill` (color or null), `stroke` (`{ color, width }`
    /// or null), `opacity`, `layer` (`"background"|"default"|"foreground"|
    /// "overlay"`), `label` (string or null).
    #[wasm_bindgen(js_name = setShapeStyle)]
    pub fn set_shape_style(&mut self, id: f64, opts: JsValue) {
        if let Some(shape) = self.scene.shape_mut(js_to_shape_id(id)) {
            apply_shape_style(&mut shape.style, &opts);
        }
    }

    /// Read back an atom's current style as an object (or `null` if
    /// the ID is invalid).
    #[wasm_bindgen(js_name = getAtomStyle)]
    pub fn get_atom_style(&self, id: f64) -> JsValue {
        match self.scene.atom(js_to_atom_id(id)) {
            Some(atom) => atom_style_to_js(&atom.style),
            None => JsValue::NULL,
        }
    }

    /// Read back a trap's current style as an object (or `null` if
    /// the ID is invalid).
    #[wasm_bindgen(js_name = getTrapStyle)]
    pub fn get_trap_style(&self, id: f64) -> JsValue {
        match self.scene.trap(js_to_trap_id(id)) {
            Some(trap) => trap_style_to_js(&trap.style),
            None => JsValue::NULL,
        }
    }

    // Animation.  Positions move along a physical constant-jerk profile
    // (`moveAtomIn` / `moveTrapIn`); only color, opacity, intensity, and
    // camera accept an `easing` value:
    //     0 Linear, 1 CubicInOut (default), 2 CubicIn, 3 CubicOut, 4 Step.

    /// Move an atom to `(x, y)` over `duration` seconds along a smooth
    /// constant-jerk profile.  Positions are physical, so there is no
    /// easing — use `animateAtomColor` / `animateAtomOpacity` for eased
    /// visual properties.
    #[wasm_bindgen(js_name = moveAtomIn)]
    pub fn move_atom_in(&mut self, id: f64, x: f32, y: f32, duration: f32) {
        self.scene
            .move_atom_in(js_to_atom_id(id), Vec3::new(x, y, 0.0), duration);
    }

    /// Tween an atom's color over `duration` seconds.
    #[wasm_bindgen(js_name = animateAtomColor)]
    pub fn animate_atom_color(
        &mut self,
        id: f64,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        duration: f32,
        easing: u32,
    ) {
        let e = easing_from_u32(easing);
        self.scene.animate_atom_color(
            js_to_atom_id(id),
            Color::rgba(r, g, b, a),
            Transition::new(duration, e),
        );
    }

    /// Tween an atom's opacity towards `opacity` (0..=1) over `duration`
    /// seconds.
    #[wasm_bindgen(js_name = animateAtomOpacity)]
    pub fn animate_atom_opacity(&mut self, id: f64, opacity: f32, duration: f32, easing: u32) {
        let e = easing_from_u32(easing);
        self.scene.animate_atom_opacity(
            js_to_atom_id(id),
            opacity,
            Transition::new(duration, e),
        );
    }

    /// Move a trap to `(x, y)` over `duration` seconds along a smooth
    /// constant-jerk profile (positions are physical — no easing).
    #[wasm_bindgen(js_name = moveTrapIn)]
    pub fn move_trap_in(&mut self, id: f64, x: f32, y: f32, duration: f32) {
        self.scene
            .move_trap_in(js_to_trap_id(id), Vec3::new(x, y, 0.0), duration);
    }

    /// Tween a trap's intensity towards `intensity` over `duration` seconds.
    #[wasm_bindgen(js_name = animateTrapIntensity)]
    pub fn animate_trap_intensity(&mut self, id: f64, intensity: f32, duration: f32, easing: u32) {
        let e = easing_from_u32(easing);
        self.scene.animate_trap_intensity(
            js_to_trap_id(id),
            intensity,
            Transition::new(duration, e),
        );
    }

    /// Tween camera center + zoom together.  Rotation is left
    /// untouched; use [`JsSequence::set_camera_rotation`] for that.
    #[wasm_bindgen(js_name = animateCamera)]
    pub fn animate_camera(&mut self, x: f32, y: f32, zoom: f32, duration: f32, easing: u32) {
        let e = easing_from_u32(easing);
        self.scene
            .animate_camera_center(Vec2::new(x, y), Transition::new(duration, e));
        self.scene
            .animate_camera_zoom(zoom, Transition::new(duration, e));
    }

    // Camera

    /// Set an orthographic camera (pan + zoom, optional rotation in radians).
    #[wasm_bindgen(js_name = setCamera)]
    pub fn set_camera(&mut self, center_x: f32, center_y: f32, zoom: f32, rotation: f32) {
        self.scene.set_camera(CameraMode::Orthographic {
            center: Vec2::new(center_x, center_y),
            zoom,
            rotation,
        });
    }

    /// Frame the camera so every entity is visible with `padding`
    /// world units on each side.
    #[wasm_bindgen(js_name = fitToContent)]
    pub fn fit_to_content(&mut self, padding: f32) {
        self.scene.fit_to_content(padding);
    }

    /// Set the physical length scale in micrometres per scene unit. Used by
    /// `createAxis` / `createScaleBar` to pick tick units (nm/µm/mm/m). A
    /// non-positive value clears it.
    #[wasm_bindgen(js_name = setLengthScale)]
    pub fn set_length_scale(&mut self, micrometers_per_unit: f32) {
        self.scene.set_length_scale(micrometers_per_unit);
    }

    /// Current length scale (µm per scene unit), or `null` if unset.
    #[wasm_bindgen(js_name = getLengthScale)]
    pub fn get_length_scale(&self) -> JsValue {
        match self.scene.length_scale_um() {
            Some(s) => JsValue::from_f64(s as f64),
            None => JsValue::NULL,
        }
    }

    /// Set the draw mode — `0 = Default` (schematic), `1 = Ccd`
    /// (fluorescence, default parameters).  Applied independently of
    /// themes; `applyTheme` also resets this.
    #[wasm_bindgen(js_name = setDrawMode)]
    pub fn set_draw_mode(&mut self, mode: u32) {
        self.draw_mode = match mode {
            1 => DrawMode::ccd(),
            _ => DrawMode::Default,
        };
    }

    // Labels

    /// Set a label on a trap. Pass null/undefined to clear.
    #[wasm_bindgen(js_name = setTrapLabel)]
    pub fn set_trap_label(&mut self, id: f64, opts: JsValue) {
        if let Some(trap) = self.scene.trap_mut(js_to_trap_id(id)) {
            trap.style.label = js_to_label(&opts);
        }
    }

    /// Set a label on an atom. Pass null/undefined to clear.
    #[wasm_bindgen(js_name = setAtomLabel)]
    pub fn set_atom_label(&mut self, id: f64, opts: JsValue) {
        if let Some(atom) = self.scene.atom_mut(js_to_atom_id(id)) {
            atom.style.label = js_to_label(&opts);
        }
    }

    // Selection.  `entityType`: 0 = Trap, 1 = Atom.

    /// Add an entity to the current selection.
    pub fn select(&mut self, entity_type: u32, id: f64) {
        match entity_type {
            0 => self.scene.select_trap(js_to_trap_id(id)),
            1 => self.scene.select_atom(js_to_atom_id(id)),
            _ => {}
        }
    }

    /// Remove an entity from the current selection.
    pub fn deselect(&mut self, entity_type: u32, id: f64) {
        match entity_type {
            0 => self.scene.deselect_trap(js_to_trap_id(id)),
            1 => self.scene.deselect_atom(js_to_atom_id(id)),
            _ => {}
        }
    }

    /// Flip the selection state of an entity.
    #[wasm_bindgen(js_name = toggleSelect)]
    pub fn toggle_select(&mut self, entity_type: u32, id: f64) {
        match entity_type {
            0 => self.scene.toggle_select_trap(js_to_trap_id(id)),
            1 => self.scene.toggle_select_atom(js_to_atom_id(id)),
            _ => {}
        }
    }

    /// Drop every selected entity.
    #[wasm_bindgen(js_name = clearSelection)]
    pub fn clear_selection(&mut self) {
        self.scene.clear_selection();
    }

    /// True if the entity is part of the current selection.
    #[wasm_bindgen(js_name = isSelected)]
    pub fn is_selected(&self, entity_type: u32, id: f64) -> bool {
        match entity_type {
            0 => self.scene.is_trap_selected(js_to_trap_id(id)),
            1 => self.scene.is_atom_selected(js_to_atom_id(id)),
            _ => false,
        }
    }

    /// Total count of selected entities.
    #[wasm_bindgen(js_name = selectionCount)]
    pub fn selection_count(&self) -> u32 {
        self.scene.selection_count() as u32
    }

    /// Change how selected entities are highlighted.  `ringWidth` and
    /// `expansion` are in world units.
    #[wasm_bindgen(js_name = setSelectionStyle)]
    pub fn set_selection_style(
        &mut self,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        ring_width: f32,
        expansion: f32,
    ) {
        self.scene.set_selection_style(SelectionStyle {
            color: Color::rgba(r, g, b, a),
            ring_width,
            dash: None,
            expansion,
        });
    }

    /// Current selection as an array of `{ entityType, id }` objects.
    #[wasm_bindgen(getter, js_name = selected)]
    pub fn selected(&self) -> JsValue {
        let arr = js_sys::Array::new();
        for e in self.scene.selection() {
            let obj = js_sys::Object::new();
            let (etype, eid) = match e {
                SelectableEntity::Trap(id) => (0u32, id_to_js(*id)),
                SelectableEntity::Atom(id) => (1u32, id_to_js(*id)),
            };
            let _ = js_sys::Reflect::set(&obj, &"entityType".into(), &etype.into());
            let _ = js_sys::Reflect::set(&obj, &"id".into(), &eid.into());
            arr.push(&obj);
        }
        arr.into()
    }

    // Snapshots

    /// Take a snapshot of the current scene state.  The returned
    /// [`JsSnapshot`] is an owning JS object — the underlying storage
    /// is released automatically when it is garbage-collected, or
    /// explicitly with `.free()`.
    pub fn snapshot(&self) -> JsSnapshot {
        JsSnapshot::new(self.scene.snapshot())
    }

    /// Restore the scene to the state captured by `snap`.
    pub fn restore(&mut self, snap: &JsSnapshot) {
        self.scene.restore(&snap.inner);
    }

    // Documents

    /// Capture this scene's serialisable state — base frame + timeline —
    /// as a [`JsDocument`] ready to save.
    #[wasm_bindgen(js_name = toDocument)]
    pub fn to_document(&self) -> JsDocument {
        JsDocument { inner: self.scene.to_document() }
    }

    /// Load a document into this scene in place, paused at t=0 — restores the
    /// base frame and its timeline.
    #[wasm_bindgen(js_name = loadDocument)]
    pub fn load_document(&mut self, doc: &JsDocument) {
        self.scene.load_document(doc.inner.clone());
    }

    // Hit-testing

    /// Convert screen pixel coordinates to world coordinates.  Returns
    /// an `[x, y]` array.
    #[wasm_bindgen(js_name = screenToWorld)]
    pub fn screen_to_world(&self, sx: f32, sy: f32) -> Vec<f32> {
        let w = self.canvas.width() as f32;
        let h = self.canvas.height() as f32;
        let p = self.scene.screen_to_world(sx, sy, w, h);
        vec![p.x, p.y]
    }

    /// Find every entity within `radius` of `(worldX, worldY)`, sorted
    /// by distance.  Returns an array of `{ entityType, id, distance }`
    /// objects (entityType: 0 = Trap, 1 = Atom, 2 = Shape).
    pub fn pick(&self, world_x: f32, world_y: f32, radius: f32) -> JsValue {
        let hits = self.scene.pick(Vec2::new(world_x, world_y), radius);
        let arr = js_sys::Array::new();
        for hit in &hits {
            let obj = js_sys::Object::new();
            let (etype, eid) = match hit.entity {
                EntityRef::Trap(id) => (0u32, id_to_js(id)),
                EntityRef::Atom(id) => (1u32, id_to_js(id)),
                EntityRef::Shape(id) => (2u32, id_to_js(id)),
            };
            let _ = js_sys::Reflect::set(&obj, &"entityType".into(), &etype.into());
            let _ = js_sys::Reflect::set(&obj, &"id".into(), &eid.into());
            let _ = js_sys::Reflect::set(&obj, &"distance".into(), &hit.distance.into());
            arr.push(&obj);
        }
        arr.into()
    }

    // Validation

    /// Find every pair of atoms closer than `tolerance`.  Returns an
    /// array of `{ a, b, distance }` objects.
    #[wasm_bindgen(js_name = overlappingAtoms)]
    pub fn overlapping_atoms(&self, tolerance: f32) -> JsValue {
        let pairs = self.scene.overlapping_atoms(tolerance);
        let arr = js_sys::Array::new();
        for (a, b, d) in &pairs {
            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"a".into(), &id_to_js(*a).into());
            let _ = js_sys::Reflect::set(&obj, &"b".into(), &id_to_js(*b).into());
            let _ = js_sys::Reflect::set(&obj, &"distance".into(), &(*d as f64).into());
            arr.push(&obj);
        }
        arr.into()
    }

    /// Atom IDs whose position is outside the axis-aligned rectangle.
    #[wasm_bindgen(js_name = atomsOutsideRect)]
    pub fn atoms_outside_rect(&self, min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> JsValue {
        let ids = self
            .scene
            .atoms_outside_rect(Vec2::new(min_x, min_y), Vec2::new(max_x, max_y));
        let arr = js_sys::Array::new();
        for id in ids {
            arr.push(&id_to_js(id).into());
        }
        arr.into()
    }

    /// Find every pair of traps closer than `tolerance`.
    #[wasm_bindgen(js_name = overlappingTraps)]
    pub fn overlapping_traps(&self, tolerance: f32) -> JsValue {
        let pairs = self.scene.overlapping_traps(tolerance);
        let arr = js_sys::Array::new();
        for (a, b, d) in &pairs {
            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"a".into(), &id_to_js(*a).into());
            let _ = js_sys::Reflect::set(&obj, &"b".into(), &id_to_js(*b).into());
            let _ = js_sys::Reflect::set(&obj, &"distance".into(), &(*d as f64).into());
            arr.push(&obj);
        }
        arr.into()
    }

    /// Trap IDs whose position is outside the axis-aligned rectangle.
    #[wasm_bindgen(js_name = trapsOutsideRect)]
    pub fn traps_outside_rect(&self, min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> JsValue {
        let ids = self
            .scene
            .traps_outside_rect(Vec2::new(min_x, min_y), Vec2::new(max_x, max_y));
        let arr = js_sys::Array::new();
        for id in ids {
            arr.push(&id_to_js(id).into());
        }
        arr.into()
    }

    // Events

    /// Register a callback for an input event.  Supported event names:
    /// `"entityClick"`, `"backgroundClick"`, `"entityHover"`,
    /// `"hoverClear"`.  Registering the same name twice replaces the
    /// previous callback.
    pub fn on(&mut self, event: &str, callback: js_sys::Function) {
        self.callbacks.insert(event.to_string(), callback);
    }

    /// Drop the callback registered for `event` (if any).
    pub fn off(&mut self, event: &str) {
        self.callbacks.remove(event);
    }

    /// Set the clear color applied before each frame.
    #[wasm_bindgen(js_name = setBackground)]
    pub fn set_background(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.scene.set_background(Color::rgba(r, g, b, a));
    }

    // State queries

    /// Number of atoms currently in the scene.
    #[wasm_bindgen(js_name = atomCount)]
    pub fn atom_count(&self) -> u32 {
        self.scene.atom_count() as u32
    }

    /// Number of traps currently in the scene.
    #[wasm_bindgen(js_name = trapCount)]
    pub fn trap_count(&self) -> u32 {
        self.scene.trap_count() as u32
    }

    /// True while any tween, sequence, or camera animation is active.
    #[wasm_bindgen(js_name = isAnimating)]
    pub fn is_animating(&self) -> bool {
        self.scene.is_animating()
    }

    // Entity getters.  All return `null` for invalid IDs.

    /// Trap position as `[x, y]`.
    #[wasm_bindgen(js_name = getTrapPosition)]
    pub fn get_trap_position(&self, id: f64) -> JsValue {
        if let Some(trap) = self.scene.trap(js_to_trap_id(id)) {
            let arr = js_sys::Array::new();
            arr.push(&trap.position.x.into());
            arr.push(&trap.position.y.into());
            arr.into()
        } else {
            JsValue::NULL
        }
    }

    /// Atom position as `[x, y]`.
    #[wasm_bindgen(js_name = getAtomPosition)]
    pub fn get_atom_position(&self, id: f64) -> JsValue {
        if let Some(atom) = self.scene.atom(js_to_atom_id(id)) {
            let arr = js_sys::Array::new();
            arr.push(&atom.position.x.into());
            arr.push(&atom.position.y.into());
            arr.into()
        } else {
            JsValue::NULL
        }
    }

    /// Atom color as `[r, g, b, a]`. Returns the resolved colour (the theme's
    /// default when the atom's own `color` override is `None`).
    #[wasm_bindgen(js_name = getAtomColor)]
    pub fn get_atom_color(&self, id: f64) -> JsValue {
        if let Some(atom) = self.scene.atom(js_to_atom_id(id)) {
            let c = self.scene.resolve_atom_style(atom).color;
            let arr = js_sys::Array::new();
            arr.push(&(c.r as f64).into());
            arr.push(&(c.g as f64).into());
            arr.push(&(c.b as f64).into());
            arr.push(&(c.a as f64).into());
            arr.into()
        } else {
            JsValue::NULL
        }
    }

    /// Atom closest to world-space `(x, y)` as `{ id, distanceSq }`,
    /// or `null` if the scene has no atoms.
    #[wasm_bindgen(js_name = nearestAtom)]
    pub fn nearest_atom(&self, x: f32, y: f32) -> JsValue {
        if let Some((id, dist_sq)) = self.scene.nearest_atom(Vec2::new(x, y)) {
            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"id".into(), &id_to_js(id).into());
            let _ =
                js_sys::Reflect::set(&obj, &"distanceSq".into(), &(dist_sq as f64).into());
            obj.into()
        } else {
            JsValue::NULL
        }
    }

    // Trajectories

    /// Toggle whether atom trajectories are recorded while animations run.
    #[wasm_bindgen(js_name = enableTrajectories)]
    pub fn enable_trajectories(&mut self, enabled: bool) {
        self.scene.set_record_trajectories(enabled);
    }

    /// Drop every recorded atom trajectory.
    #[wasm_bindgen(js_name = clearTrajectories)]
    pub fn clear_trajectories(&mut self) {
        self.scene.clear_trajectories();
    }

    // Timeline / playback.  The scene is a pure function of its cursor:
    // `append` extends the schedule, `seek` / `advance` move the cursor, and
    // the transport controls (`play` / `pause` / `resume` / `setSpeed`) steer
    // the built-in `tickAndRender` clock.  This mirrors the `Scene` cursor
    // verbs and the `Viewer` transport of the Python and Julia wrappers,
    // merged here because in the browser the canvas *is* the viewer.

    /// Append `seq` to the session without starting the clock.
    ///
    /// The sequence is compiled against the schedule's end-state, so chained
    /// `append` calls continue from one another.  Play it with
    /// [`resume`](JsScene::resume), or step the cursor yourself with
    /// [`seek`](JsScene::seek) / [`advance`](JsScene::advance).  Throws on
    /// compile failure (for example, referencing an entity not in the scene).
    #[wasm_bindgen(js_name = append)]
    pub fn append(&mut self, seq: &JsSequence) -> Result<(), JsError> {
        let timeline = seq
            .inner
            .compile(&self.scene)
            .map_err(|e| JsError::new(&format!("compile: {e:?}")))?;
        self.scene.append_timeline(timeline);
        Ok(())
    }

    /// [`append`](JsScene::append) `seq` and start playing at `speed`
    /// (`1.0` = real time; omit for `1.0`).  Throws on compile failure.
    #[wasm_bindgen(js_name = play)]
    pub fn play(&mut self, seq: &JsSequence, speed: Option<f32>) -> Result<(), JsError> {
        self.append(seq)?;
        self.transport.speed = speed.unwrap_or(1.0);
        self.transport.playing = true;
        Ok(())
    }

    /// Play a trajectory document (its JSON) by interpolating the sampled
    /// positions — the playback path for simulator output.  The document's
    /// time unit is adopted; tracks that do not resolve to a live entity are
    /// skipped.  Throws if the JSON is invalid or its schema is unsupported.
    #[wasm_bindgen(js_name = playTrajectory)]
    pub fn play_trajectory(&mut self, json: &str) -> Result<(), JsError> {
        let doc = Trajectory::from_json(json)
            .map_err(|e| JsError::new(&format!("parse trajectory: {e}")))?;
        self.scene
            .play_trajectory(&doc)
            .map(|_report| ())
            .map_err(|e| JsError::new(&format!("play trajectory: {e:?}")))
    }

    /// Move the cursor to `time` seconds and recompute the displayed frame.
    /// A silent scrub — crossing an event does not fire it (use
    /// [`advance`](JsScene::advance) for the event-firing playback step).
    #[wasm_bindgen(js_name = seek)]
    pub fn seek(&mut self, time: f32) {
        self.scene.seek(time);
    }

    /// Advance the cursor by `dt` (time-scaled) seconds as a playback step,
    /// firing any events crossed.  For host loops that manage their own clock;
    /// it ignores play/pause and speed — the built-in
    /// [`tickAndRender`](JsScene::tick_and_render) loop applies those for you.
    #[wasm_bindgen(js_name = advance)]
    pub fn advance(&mut self, dt: f32) {
        self.scene.advance(dt);
    }

    /// Timeline events crossed since the last call, as an array of
    /// `{ time, label, category }` (`category`: `"marker"`, `"measurement"`,
    /// or `"custom"`).  Poll each frame after [`advance`](JsScene::advance) to
    /// react to markers and measurement points.
    #[wasm_bindgen(js_name = drainEvents)]
    pub fn drain_events(&mut self) -> JsValue {
        let arr = js_sys::Array::new();
        for ev in self.scene.drain_timeline_events() {
            let category = match ev.category {
                EventCategory::Marker => "marker",
                EventCategory::Measurement => "measurement",
                EventCategory::Custom => "custom",
            };
            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"time".into(), &(ev.time as f64).into());
            let _ = js_sys::Reflect::set(&obj, &"label".into(), &ev.label.into());
            let _ = js_sys::Reflect::set(&obj, &"category".into(), &category.into());
            arr.push(&obj);
        }
        arr.into()
    }

    /// Pause the built-in playback clock; the cursor holds where it is.
    #[wasm_bindgen(js_name = pause)]
    pub fn pause(&mut self) {
        self.transport.playing = false;
    }

    /// Resume the built-in playback clock.  From the end, replays from `t = 0`.
    #[wasm_bindgen(js_name = resume)]
    pub fn resume(&mut self) {
        if self.scene.cursor() >= self.scene.timeline_duration() {
            self.scene.seek(0.0);
        }
        self.transport.playing = true;
    }

    /// Set the built-in clock's playback rate (`1.0` = real time, `2.0` = 2×).
    #[wasm_bindgen(js_name = setSpeed)]
    pub fn set_speed(&mut self, speed: f32) {
        self.transport.speed = speed;
    }

    /// True while the built-in clock is running and a timeline is loaded.
    #[wasm_bindgen(js_name = isPlaying)]
    pub fn is_playing(&self) -> bool {
        self.transport.playing && self.scene.has_timeline()
    }

    /// Drop the active timeline and rewind to the base figure, clearing
    /// recorded trajectories.  The inverse of [`append`](JsScene::append).
    #[wasm_bindgen(js_name = resetPlayback)]
    pub fn reset_playback(&mut self) {
        self.scene.reset_playback();
    }

    /// Bake the timeline's end-state into a fresh base figure and clear
    /// history.  Subsequent [`append`](JsScene::append) calls start from it.
    #[wasm_bindgen(js_name = commit)]
    pub fn commit(&mut self) {
        self.scene.commit();
    }

    /// True if a timeline is loaded (playing or paused).
    #[wasm_bindgen(js_name = hasTimeline)]
    pub fn has_timeline(&self) -> bool {
        self.scene.has_timeline()
    }

    /// Current cursor in seconds, `0.0` when no timeline is loaded.
    #[wasm_bindgen(js_name = cursor)]
    pub fn cursor(&self) -> f32 {
        self.scene.cursor()
    }

    /// Normalised playback progress in `[0, 1]`.
    #[wasm_bindgen(js_name = timelineProgress)]
    pub fn timeline_progress(&self) -> f32 {
        self.scene.timeline_progress()
    }

    /// Total duration of the loaded timeline in seconds.
    #[wasm_bindgen(js_name = timelineDuration)]
    pub fn timeline_duration(&self) -> f32 {
        self.scene.timeline_duration()
    }

    /// Absolute start times of every compiled instruction in the loaded
    /// timeline, in seconds.  Empty when no timeline is loaded.  Useful for
    /// rendering keyframe ticks on a scrub bar.
    #[wasm_bindgen(js_name = timelineKeyframes)]
    pub fn timeline_keyframes(&self) -> Vec<f32> {
        self.scene.timeline_step_starts()
    }

    /// Scene time-units advanced per wall-clock second during playback.
    #[wasm_bindgen(js_name = timeScale)]
    pub fn time_scale(&self) -> f32 {
        self.scene.time_scale()
    }

    /// Set the playback time-scale — compresses long protocols into watchable
    /// playback.  Non-positive values are ignored.
    #[wasm_bindgen(js_name = setTimeScale)]
    pub fn set_time_scale(&mut self, scale: f32) {
        self.scene.set_time_scale(scale);
    }

    // HUD

    /// Which HUD parts are shown: `{ clock, progress, minimap, gantt }` booleans.
    pub fn hud(&self) -> JsValue {
        let hud = self.scene.hud();
        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &"clock".into(), &hud.clock.is_some().into());
        let _ = js_sys::Reflect::set(&obj, &"progress".into(), &hud.progress.is_some().into());
        let _ = js_sys::Reflect::set(&obj, &"minimap".into(), &hud.minimap.is_some().into());
        let _ = js_sys::Reflect::set(&obj, &"gantt".into(), &hud.gantt.is_some().into());
        obj.into()
    }

    /// Show or hide the elapsed-time clock, pinned to `corner`
    /// (`0` top-left, `1` top-right, `2` bottom-left, `3` bottom-right).
    /// Re-enabling keeps any size, decimals or colour the document set.
    #[wasm_bindgen(js_name = setHudClock)]
    pub fn set_hud_clock(&mut self, enabled: bool, corner: u32) {
        let mut hud = self.scene.hud().clone();
        hud.clock = enabled.then(|| HudClock { corner: HudCorner::from(corner), ..hud.clock.unwrap_or_default() });
        self.scene.set_hud(hud);
    }

    /// Show or hide the progress bar, along the top edge when `top`, else the
    /// bottom one.
    #[wasm_bindgen(js_name = setHudProgress)]
    pub fn set_hud_progress(&mut self, enabled: bool, top: bool) {
        let mut hud = self.scene.hud().clone();
        hud.progress = enabled.then(|| HudProgress { top, ..hud.progress.unwrap_or_default() });
        self.scene.set_hud(hud);
    }

    /// Show or hide the minimap, pinned to `corner` (numbered as in
    /// [`setHudClock`](#setHudClock)).
    #[wasm_bindgen(js_name = setHudMinimap)]
    pub fn set_hud_minimap(&mut self, enabled: bool, corner: u32) {
        let mut hud = self.scene.hud().clone();
        hud.minimap = enabled.then(|| HudMinimap { corner: HudCorner::from(corner), ..hud.minimap.unwrap_or_default() });
        self.scene.set_hud(hud);
    }

    /// Total duration of `seq` in seconds when compiled against the current
    /// scene, without playing it.  Throws on compile failure.
    #[wasm_bindgen(js_name = sequenceDuration)]
    pub fn sequence_duration(&self, seq: &JsSequence) -> Result<f32, JsError> {
        seq.inner
            .duration(&self.scene)
            .map_err(|e| JsError::new(&format!("compile: {e:?}")))
    }

    // Theme

    fn theme_from_id(theme_id: u32) -> Theme {
        match theme_id {
            0 => Theme::dark(),
            1 => Theme::light(),
            2 => Theme::tight_dark(),
            3 => Theme::tight_light(),
            4 => Theme::ccd_dark(),
            5 => Theme::ccd_light(),
            _ => Theme::dark(),
        }
    }

    /// Apply one of the bundled themes — `0 = dark` (default),
    /// `1 = light`, `2 = tightDark`, `3 = tightLight`, `4 = ccdDark`,
    /// `5 = ccdLight` — **and clear every per-field style override** on
    /// existing atoms and traps, resetting them to the theme's defaults.
    /// Background and draw mode are also updated.
    ///
    /// Use [`setTheme`](#setTheme) if you want to swap the theme while
    /// preserving per-entity overrides.
    #[wasm_bindgen(js_name = applyTheme)]
    pub fn apply_theme(&mut self, theme_id: u32) {
        let theme = Self::theme_from_id(theme_id);
        self.scene.apply_theme(theme);
        self.draw_mode = self.scene.draw_mode().clone();
    }

    /// Swap the scene's active theme without touching per-entity overrides.
    ///
    /// Entities with a `None` style field (the default after construction)
    /// automatically pick up the new theme's value; explicit overrides
    /// (e.g. a custom atom colour) are preserved. Sequence-spawned atoms
    /// also track the new theme.
    ///
    /// See [`applyTheme`](#applyTheme) for the variant that clears all
    /// overrides.
    #[wasm_bindgen(js_name = setTheme)]
    pub fn set_theme(&mut self, theme_id: u32) {
        let theme = Self::theme_from_id(theme_id);
        self.scene.set_theme(theme);
        self.draw_mode = self.scene.draw_mode().clone();
    }

    // Helpers

    /// Create a free-form trap array from a flat `[x0, y0, x1, y1, …]`
    /// array.  `kind`: `0` = Static, `1` = Dynamic.  `style` is an
    /// optional style-options object (see [`setTrapStyle`](#setTrapStyle)).
    /// Returns the trap IDs.
    #[wasm_bindgen(js_name = createTrapArray)]
    pub fn create_trap_array(
        &mut self,
        positions: Vec<f32>,
        kind: u32,
        style: JsValue,
    ) -> Vec<f64> {
        let pts: Vec<Vec3> = positions
            .chunks_exact(2)
            .map(|p| Vec3::new(p[0], p[1], 0.0))
            .collect();
        let k = if kind == 1 {
            TrapKind::Dynamic
        } else {
            TrapKind::Static
        };
        // All-None overrides: per-field resolution against the scene theme
        // selects the right default based on the trap's kind.
        let mut base = TrapStyle::default();
        apply_trap_style(&mut base, &style);
        helpers::create_trap_array(&mut self.scene, &pts, k, base)
            .into_iter()
            .map(id_to_js)
            .collect()
    }

    // First-class AOD — a tone-defined spot array (never decomposed into traps),
    // driven through the normal timeline. Mirrors the native FFI `aod` surface.

    /// Add a first-class AOD: spot crossings of the x/y tone offsets from
    /// `(anchorX, anchorY)`, drawn in `(r, g, b, a)`. Returns its ID.
    #[wasm_bindgen(js_name = addAod)]
    pub fn add_aod(
        &mut self,
        anchor_x: f32,
        anchor_y: f32,
        x_tones: Vec<f32>,
        y_tones: Vec<f32>,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) -> f64 {
        let style = TrapStyle {
            color: Some(Color::rgba(r, g, b, a)),
            ..TrapStyle::default()
        };
        let aod = Aod::new(Vec3::new(anchor_x, anchor_y, 0.0), x_tones, y_tones, style);
        id_to_js(self.scene.add_aod(aod))
    }

    /// Remove an AOD by ID. Returns whether one was removed.
    #[wasm_bindgen(js_name = removeAod)]
    pub fn remove_aod(&mut self, id: f64) -> bool {
        self.scene.remove_aod(js_to_aod_id(id))
    }

    /// Number of AODs in the scene.
    #[wasm_bindgen(js_name = aodCount)]
    pub fn aod_count(&self) -> u32 {
        self.scene.aod_count() as u32
    }

    /// Set an AOD's base on/off flag (Design-mode edit).
    #[wasm_bindgen(js_name = aodSetEnabled)]
    pub fn aod_set_enabled(&mut self, id: f64, enabled: bool) -> bool {
        self.scene.edit_aod(js_to_aod_id(id), |a| a.enabled = enabled)
    }

    /// Set an AOD's base tone offsets (Design-mode edit).
    #[wasm_bindgen(js_name = aodSetTones)]
    pub fn aod_set_tones(&mut self, id: f64, x_tones: Vec<f32>, y_tones: Vec<f32>) -> bool {
        self.scene.edit_aod(js_to_aod_id(id), |a| {
            a.x_tones = x_tones;
            a.y_tones = y_tones;
        })
    }

    /// Set an AOD's base spot visibility (Design-mode edit).
    #[wasm_bindgen(js_name = aodSetVisible)]
    pub fn aod_set_visible(&mut self, id: f64, visible: bool) -> bool {
        self.scene.edit_aod(js_to_aod_id(id), |a| a.visible = visible)
    }

    /// Set an AOD's base spot colour (Design-mode edit).
    #[wasm_bindgen(js_name = aodSetColor)]
    pub fn aod_set_color(&mut self, id: f64, r: f32, g: f32, b: f32, a: f32) -> bool {
        self.scene
            .edit_aod(js_to_aod_id(id), |x| x.style.color = Some(Color::rgba(r, g, b, a)))
    }

    /// (Re)turn-on an AOD at the cursor with new tones (Animate-mode op).
    /// `duration > 0` fades the spots in.
    #[wasm_bindgen(js_name = aodTurnOnAt)]
    pub fn aod_turn_on_at(&mut self, id: f64, x_tones: Vec<f32>, y_tones: Vec<f32>, duration: f32) {
        self.scene.aod_turn_on_at(js_to_aod_id(id), x_tones, y_tones, duration);
    }

    /// Turn an AOD off at the cursor (Animate-mode op). `duration > 0` fades out.
    #[wasm_bindgen(js_name = aodTurnOffAt)]
    pub fn aod_turn_off_at(&mut self, id: f64, duration: f32) {
        self.scene.aod_turn_off_at(js_to_aod_id(id), duration);
    }

    /// Instantly flip an AOD's spot visibility at the cursor (Animate-mode op).
    #[wasm_bindgen(js_name = aodVisibleAt)]
    pub fn aod_visible_at(&mut self, id: f64, visible: bool) {
        self.scene.set_aod_visible_at(js_to_aod_id(id), visible);
    }

    /// Animate an AOD's spot colour on its Color channel (`duration` 0 = instant).
    #[wasm_bindgen(js_name = animateAodColor)]
    pub fn animate_aod_color(&mut self, id: f64, r: f32, g: f32, b: f32, a: f32, duration: f32) {
        self.scene.animate_aod_color(
            js_to_aod_id(id),
            Color::rgba(r, g, b, a),
            Transition::new(duration, Easing::CubicInOut),
        );
    }

    /// Create an AOD from a tensor product of x/y tone positions. `xs` and `ys`
    /// are the column/row positions; the anchor is their origin and the tones
    /// are offsets from it. Returns the AOD's ID.
    ///
    /// ponytail: AOD is now a first-class object, not a grid of Dynamic traps,
    /// so this returns a single AOD ID (not a flat trap-ID list) and the old
    /// per-column/per-row intensity weights have no equivalent — pass a uniform
    /// `style` instead. Equivalent to [`addAod`](Self::add_aod) with a tone grid.
    #[wasm_bindgen(js_name = createAodGrid)]
    pub fn create_aod_grid(
        &mut self,
        xs: Vec<f32>,
        ys: Vec<f32>,
        style: JsValue,
    ) -> f64 {
        let mut base = TrapStyle::default();
        apply_trap_style(&mut base, &style);
        // Tones are offsets from the anchor; anchor at the origin so the tone
        // values are the absolute x/y positions the caller passed.
        let aod = Aod::new(Vec3::ZERO, xs, ys, base);
        id_to_js(self.scene.add_aod(aod))
    }

    /// Create a world-space axis with tick marks and numeric labels.
    ///
    /// `opts` keys (all optional): `color`, `strokeWidth`, `tickLength`,
    /// `tickSide` (+1 or -1), `labelColor`, `labelDecimals`, `layer`.
    /// Returns the shape IDs of every primitive created.
    #[wasm_bindgen(js_name = createAxis)]
    pub fn create_axis(
        &mut self,
        origin_x: f32,
        origin_y: f32,
        dir_x: f32,
        dir_y: f32,
        length: f32,
        major_spacing: f32,
        opts: JsValue,
    ) -> Vec<f64> {
        let mut style = AxisStyle::default();
        if opts.is_object() {
            if let Ok(v) = js_sys::Reflect::get(&opts, &"color".into()) {
                if !v.is_undefined() {
                    style.color = js_to_color(&v);
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"strokeWidth".into()) {
                if let Some(n) = v.as_f64() {
                    style.stroke_width = n as f32;
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"tickLength".into()) {
                if let Some(n) = v.as_f64() {
                    style.tick_length = n as f32;
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"tickSide".into()) {
                if let Some(n) = v.as_f64() {
                    style.tick_side = n as f32;
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"labelColor".into()) {
                if !v.is_undefined() {
                    style.label_color = js_to_color(&v);
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"labelDecimals".into()) {
                if let Some(n) = v.as_f64() {
                    style.label_decimals = Some(n as u8);
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"layer".into()) {
                if !v.is_undefined() {
                    style.layer = js_to_layer(&v);
                }
            }
        }
        helpers::create_axis(
            &mut self.scene,
            Vec3::new(origin_x, origin_y, 0.0),
            Vec3::new(dir_x, dir_y, 0.0),
            length,
            major_spacing,
            0.0, // axis-local labels (origin reads 0)
            &style,
        )
        .into_iter()
        .map(id_to_js)
        .collect()
    }

    /// Create a horizontal scale bar centred at `(cx, cy)`.  `opts`
    /// keys: `color`, `strokeWidth`, `capLength`, `labelColor`,
    /// `labelOffset`, `layer`.
    #[wasm_bindgen(js_name = createScaleBar)]
    pub fn create_scale_bar(
        &mut self,
        cx: f32,
        cy: f32,
        length: f32,
        opts: JsValue,
    ) -> Vec<f64> {
        let mut style = ScaleBarStyle::default();
        if opts.is_object() {
            if let Ok(v) = js_sys::Reflect::get(&opts, &"color".into()) {
                if !v.is_undefined() {
                    style.color = js_to_color(&v);
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"strokeWidth".into()) {
                if let Some(n) = v.as_f64() {
                    style.stroke_width = n as f32;
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"capLength".into()) {
                if let Some(n) = v.as_f64() {
                    style.cap_length = n as f32;
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"labelColor".into()) {
                if !v.is_undefined() {
                    style.label_color = js_to_color(&v);
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"labelOffset".into()) {
                if let Some(n) = v.as_f64() {
                    style.label_offset = n as f32;
                }
            }
            if let Ok(v) = js_sys::Reflect::get(&opts, &"layer".into()) {
                if !v.is_undefined() {
                    style.layer = js_to_layer(&v);
                }
            }
        }
        helpers::create_scale_bar(
            &mut self.scene,
            Vec3::new(cx, cy, 0.0),
            length,
            &style,
        )
        .into_iter()
        .map(id_to_js)
        .collect()
    }

    // Export

    /// Render the current scene to an SVG string of size `width × height`
    /// pixels.  `background` is an optional color (hex string, `[r, g,
    /// b, a]` array, or `null` to use the scene background).  Pure
    /// Rust — no GPU involved, synchronous, safe to call at any time.
    #[wasm_bindgen(js_name = exportSvg)]
    pub fn export_svg(&self, width: f32, height: f32, background: JsValue) -> String {
        let bg = if background.is_null() || background.is_undefined() {
            *self.scene.background()
        } else {
            js_to_color(&background)
        };
        let opts = SvgOptions {
            width,
            height,
            background: bg,
        };
        export_svg(&self.scene, &opts)
    }

    /// Render the current scene offscreen into an `width × height`
    /// RGBA8 buffer.  Returns a `Promise<Uint8Array>` that resolves to
    /// `width * height * 4` bytes (tightly packed, row-major,
    /// top-left-origin).
    ///
    /// Use this for downloading PNG snapshots without going through
    /// the on-screen canvas surface (which can't be captured directly
    /// in WebGPU without `preserveDrawingBuffer`).
    ///
    /// The frame is drawn when this is called; only the GPU readback is
    /// awaited. The scene stays usable meanwhile, so a
    /// `requestAnimationFrame` loop can keep calling `tickAndRender`
    /// while an export is in flight.
    #[wasm_bindgen(js_name = renderToBuffer, unchecked_return_type = "Promise<Uint8Array>")]
    pub fn render_to_buffer(
        &mut self,
        width: u32,
        height: u32,
        background: JsValue,
    ) -> js_sys::Promise {
        let w = width.max(1);
        let h = height.max(1);
        let bg = if background.is_null() || background.is_undefined() {
            *self.scene.background()
        } else {
            js_to_color(&background)
        };

        // Owned handles: the readback future must not borrow `self`, or wasm-bindgen
        // rejects every other call on the scene until it resolves.
        let device = self.canvas.device.clone();
        let queue = &self.canvas.queue;
        let format = self.canvas.config.format;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atomdance.offscreen"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let data = RenderData::extract(&self.scene, w as f32, h as f32);
        let clear = wgpu::Color {
            r: bg.r as f64,
            g: bg.g as f64,
            b: bg.b as f64,
            a: bg.a as f64,
        };
        self.renderer
            .render_frame(&device, queue, &data, &self.draw_mode, &view, clear);

        // Row alignment for texture → buffer copies is 256 bytes; pad
        // the destination and strip padding after readback.
        let bytes_per_pixel = 4u32;
        let unpadded = w * bytes_per_pixel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = (unpadded + align - 1) / align * align;

        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atomdance.offscreen.readback"),
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));

        wasm_bindgen_futures::future_to_promise(async move {
            let bytes = read_back(&device, &buffer, unpadded, padded, h).await?;
            Ok(js_sys::Uint8Array::from(bytes.as_slice()).into())
        })
    }

    /// Remove every entity and reset the timeline.
    pub fn clear(&mut self) {
        self.scene.clear();
    }
}

// Internal helpers that back the event-handler entry points in
// `events.rs`.  Not exported to JavaScript.
impl JsScene {
    fn dispatch_event(&self, name: &str, args: &[JsValue]) {
        if let Some(cb) = self.callbacks.get(name) {
            let this = JsValue::NULL;
            match args.len() {
                0 => {
                    let _ = cb.call0(&this);
                }
                1 => {
                    let _ = cb.call1(&this, &args[0]);
                }
                2 => {
                    let _ = cb.call2(&this, &args[0], &args[1]);
                }
                3 => {
                    let _ = cb.call3(&this, &args[0], &args[1], &args[2]);
                }
                _ => {
                    let arr = js_sys::Array::new();
                    for a in args {
                        arr.push(a);
                    }
                    let _ = cb.apply(&this, &arr);
                }
            }
        }
    }

    /// Handle a click at canvas pixel coordinates.
    pub(crate) fn handle_click(&mut self, cx: f32, cy: f32) {
        let w = self.canvas.width() as f32;
        let h = self.canvas.height() as f32;
        let world = self.scene.screen_to_world(cx, cy, w, h);
        let hits = self.scene.pick(world, 0.5);

        if let Some(hit) = hits.first() {
            let (etype, eid) = match hit.entity {
                EntityRef::Trap(id) => (0u32, id_to_js(id)),
                EntityRef::Atom(id) => (1u32, id_to_js(id)),
                EntityRef::Shape(id) => (2u32, id_to_js(id)),
            };
            self.dispatch_event(
                "entityClick",
                &[etype.into(), eid.into(), hit.distance.into()],
            );
        } else {
            self.dispatch_event(
                "backgroundClick",
                &[world.x.into(), world.y.into()],
            );
        }
    }

    /// Handle cursor move at canvas pixel coordinates.
    pub(crate) fn handle_hover(&mut self, cx: f32, cy: f32) {
        let w = self.canvas.width() as f32;
        let h = self.canvas.height() as f32;
        let world = self.scene.screen_to_world(cx, cy, w, h);
        let hits = self.scene.pick(world, 0.3);
        let current = hits.first().map(|h| h.entity);

        if current != self.hover_state {
            if let Some(hit) = hits.first() {
                let (etype, eid) = match hit.entity {
                    EntityRef::Trap(id) => (0u32, id_to_js(id)),
                    EntityRef::Atom(id) => (1u32, id_to_js(id)),
                    EntityRef::Shape(id) => (2u32, id_to_js(id)),
                };
                self.dispatch_event("entityHover", &[etype.into(), eid.into()]);
            } else {
                self.dispatch_event("hoverClear", &[]);
            }
            self.hover_state = current;
        }
    }

    /// Handle camera pan from mouse drag delta.
    pub(crate) fn handle_pan(&mut self, dx: f32, dy: f32) {
        if let CameraMode::Orthographic {
            ref mut center,
            zoom,
            ..
        } = self.scene.camera_mut().mode
        {
            let h = self.canvas.height() as f32;
            let scale = zoom / h;
            center.x -= dx * scale;
            center.y += dy * scale;
        }
    }

    /// Handle zoom from scroll delta.
    pub(crate) fn handle_zoom(&mut self, delta: f32) {
        if let CameraMode::Orthographic {
            ref mut zoom, ..
        } = self.scene.camera_mut().mode
        {
            let factor = 1.0 - delta * 0.1;
            *zoom = (*zoom * factor).clamp(0.1, 10000.0);
        }
    }
}

