// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! The [`Scene`] class: the pure model, with no canvas and no GPU.
//!
//! Its methods are spread over this module by topic: entities and their
//! styles in `entities.rs`, first-class objects (AOD, zone, gate, group, …)
//! in `objects.rs`, and the timeline and cursor in `playback.rs`.

mod entities;
mod objects;
mod playback;

pub(crate) use objects::gate_groups;

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

use atomdance_render::{SvgOptions, export_svg};
use atomdance_scene as ad;
use ad::{CameraMode, DrawMode, Hud, HudClock, HudGantt, HudMinimap, HudProgress, PathPreview, Stroke};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::ccd::CcdArg;
use crate::convert::*;
use crate::document::{Document, Frame};

/// A neutral-atom scene: traps, atoms, shapes and first-class objects (AODs,
/// zones, gates, groups, …), a camera and a theme, plus a timeline and a
/// cursor into it.
///
/// A scene is the model only. It needs no canvas: create it with
/// `new Scene()`, build it, append sequences and seek through them. To see
/// it, attach it to a canvas with `await Viewer.create(canvas, scene)`.
///
/// Entities and objects are named by plain handle objects such as
/// `{ kind: "atom", id: 3 }`. Methods named after a verb take any handle the
/// verb applies to (`setColor(atom, "#f00")`, `setColor(aod, "#0f0")`) and
/// throw for one it does not.
///
/// ```js
/// const scene = new Scene();
/// const tw = scene.addTweezer(0, 0);
/// const atom = scene.addAtom(tw);           // an atom sitting in the tweezer
/// scene.setColor(atom, "#ff8800");
/// ```
#[wasm_bindgen]
pub struct Scene {
    pub(crate) inner: Rc<RefCell<ad::Scene>>,
}

impl Scene {
    pub(crate) fn wrap(scene: ad::Scene) -> Scene {
        Scene { inner: Rc::new(RefCell::new(scene)) }
    }

    pub(crate) fn r(&self) -> Ref<'_, ad::Scene> {
        self.inner.borrow()
    }

    pub(crate) fn s(&self) -> RefMut<'_, ad::Scene> {
        self.inner.borrow_mut()
    }
}

/// Turn a core "did it exist" flag into an error naming the handle.
pub(crate) fn found(ok: bool, h: &Handle) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(err(format!("no {} with id {} in this scene", h.kind.name(), h.key.as_ffi())))
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct OrthoOpts {
    zoom: Option<f32>,
    rotation: f32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct PerspectiveOpts {
    target: Option<Point>,
    up: Option<Point>,
    fov_y: Option<f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct MoveCameraOpts {
    zoom: f32,
    duration: f32,
    easing: Option<E<ad::Easing>>,
}

impl Default for MoveCameraOpts {
    fn default() -> Self {
        MoveCameraOpts { zoom: 0.0, duration: 0.5, easing: None }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ClockOpts {
    corner: Option<E<ad::HudCorner>>,
    size: Option<f32>,
    decimals: Option<u32>,
    show_total: Option<bool>,
    color: Option<ColorArg>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ProgressOpts {
    top: Option<bool>,
    thickness: Option<f32>,
    color: Option<ColorArg>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct MinimapOpts {
    corner: Option<E<ad::HudCorner>>,
    size: Option<f32>,
    color: Option<ColorArg>,
    region: Option<[[f32; 2]; 2]>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct GanttHudOpts {
    top: Option<bool>,
    height: Option<f32>,
    window: Option<f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct PathPreviewOpts {
    atoms: bool,
    tweezers: bool,
    aods: bool,
    color: Option<ColorArg>,
    width: f32,
    dash: Option<[f32; 2]>,
}

impl Default for PathPreviewOpts {
    fn default() -> Self {
        PathPreviewOpts { atoms: false, tweezers: false, aods: false, color: None, width: 0.05, dash: Some([0.3, 0.2]) }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct SelectionOpts {
    color: Option<ColorArg>,
    ring_width: Option<f32>,
    expansion: Option<f32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct BackgroundOpts {
    background: Option<ColorArg>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct AmplitudeOpts {
    amplitude: Option<f32>,
}

#[wasm_bindgen]
impl Scene {
    /// An empty scene with the dark theme and an orthographic camera.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Scene {
        Scene::wrap(ad::Scene::new())
    }

    /// Remove every entity and object and drop the timeline.
    pub fn clear(&self) {
        self.s().clear();
    }

    // Theme and look

    /// Switch to a theme (a preset name such as `"light"`, or a theme object
    /// as `theme` returns it) and clear every per-entity style override, so
    /// all atoms and traps take the new theme's look.
    #[wasm_bindgen(js_name = applyTheme)]
    pub fn apply_theme(
        &self,
        #[wasm_bindgen(unchecked_param_type = "ThemeName | Theme")] theme: JsValue,
    ) -> R<()> {
        self.s().apply_theme(crate::convert::theme(&theme)?);
        Ok(())
    }

    /// Switch to a theme but keep per-entity style overrides. Takes a preset
    /// name or a theme object, as {@link Scene.applyTheme | applyTheme}.
    #[wasm_bindgen(js_name = setTheme)]
    pub fn set_theme(
        &self,
        #[wasm_bindgen(unchecked_param_type = "ThemeName | Theme")] theme: JsValue,
    ) -> R<()> {
        self.s().set_theme(crate::convert::theme(&theme)?);
        Ok(())
    }

    /// The current theme as an object: every default colour, radius and glow
    /// the scene draws with. Edit it and pass it back to `setTheme` for a
    /// custom theme.
    #[wasm_bindgen(getter, unchecked_return_type = "Theme")]
    pub fn theme(&self) -> R<JsValue> {
        to_js(self.r().theme())
    }

    /// Set the clear colour.
    #[wasm_bindgen(js_name = setBackground)]
    pub fn set_background(&self, #[wasm_bindgen(unchecked_param_type = "Color")] color: JsValue) -> R<()> {
        self.s().set_background(crate::convert::color(&color)?);
        Ok(())
    }

    /// The clear colour.
    #[wasm_bindgen(getter, unchecked_return_type = "Rgba")]
    pub fn background(&self) -> JsValue {
        color_js(*self.r().background())
    }

    /// The next colour in the theme's zone palette; each call advances it.
    #[wasm_bindgen(js_name = nextZoneColor, unchecked_return_type = "Rgba")]
    pub fn next_zone_color(&self) -> JsValue {
        color_js(self.s().next_zone_color())
    }

    /// Draw the schematic view (the default): traps, atoms and shapes as
    /// vector primitives.
    #[wasm_bindgen(js_name = setSchematic)]
    pub fn set_schematic(&self) {
        self.s().set_draw_mode(DrawMode::Default);
    }

    /// Draw the scene as a fluorescence camera image. `params` overrides
    /// fields of the default camera (Rb, NA 0.5, qCMOS); see {@link CcdParams}.
    /// Each call starts again from the default camera. Returns the
    /// parameters in effect.
    ///
    /// The setting belongs to this scene object only: documents, frames and
    /// `restore` do not keep it. A `ccd_*` theme (`applyTheme`) does.
    ///
    /// ```js
    /// scene.setCcd({ exposure: 0.05, focusZ: 2.0 });
    /// ```
    #[wasm_bindgen(js_name = setCcd, unchecked_return_type = "CcdParams")]
    pub fn set_ccd(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "Partial<CcdParams>")] params: JsValue,
    ) -> R<JsValue> {
        let mut base = ser_err(serde_json::to_value(CcdArg::from(&ad::CcdParams::default())), "CCD parameters")?;
        if !params.is_undefined() && !params.is_null() {
            merge(&mut base, arg(&params, "CCD parameters")?)?;
        }
        let p: CcdArg = ser_err(serde_json::from_value(base), "invalid CCD parameters")?;
        let out = to_js(&p)?;
        self.s().set_draw_mode(DrawMode::Ccd(p.params()?));
        Ok(out)
    }

    /// The camera parameters when the scene draws as a camera image, else `null`.
    #[wasm_bindgen(js_name = ccdParams, unchecked_return_type = "CcdParams | null")]
    pub fn ccd_params(&self) -> R<JsValue> {
        match self.r().draw_mode() {
            DrawMode::Ccd(p) => to_js(&CcdArg::from(p)),
            _ => Ok(JsValue::NULL),
        }
    }

    /// Whether the scene draws as a camera image.
    #[wasm_bindgen(getter, js_name = isCcd)]
    pub fn is_ccd(&self) -> bool {
        matches!(self.r().draw_mode(), DrawMode::Ccd(_))
    }

    /// Micrometres per world unit, if set. World units are micrometres by
    /// convention; the scale bar and axes read this to label lengths.
    #[wasm_bindgen(getter, js_name = lengthScale)]
    pub fn length_scale(&self) -> Option<f32> {
        self.r().length_scale_um()
    }

    #[wasm_bindgen(setter, js_name = lengthScale)]
    pub fn set_length_scale(&self, micrometers_per_unit: f32) {
        self.s().set_length_scale(micrometers_per_unit);
    }

    /// Scene time units per wall-clock second of playback: `10` plays a
    /// 10-unit protocol in one second.
    #[wasm_bindgen(getter, js_name = timeScale)]
    pub fn time_scale(&self) -> f32 {
        self.r().time_scale()
    }

    #[wasm_bindgen(setter, js_name = timeScale)]
    pub fn set_time_scale(&self, scale: f32) {
        self.s().set_time_scale(scale);
    }

    /// The time unit as `[label, microseconds]` (for example `["µs", 1]`), or
    /// `null` when unset. Labels the HUD clock and the Gantt axis.
    #[wasm_bindgen(getter, js_name = timeUnit, unchecked_return_type = "[string, number] | null")]
    pub fn time_unit(&self) -> JsValue {
        match self.r().time_unit() {
            Some((label, us)) => list_js([label.into(), us.into()]),
            None => JsValue::NULL,
        }
    }

    #[wasm_bindgen(setter, js_name = timeUnit)]
    pub fn set_time_unit(
        &self,
        #[wasm_bindgen(unchecked_param_type = "[string, number] | null")] value: JsValue,
    ) -> R<()> {
        if value.is_null() || value.is_undefined() {
            self.s().clear_time_unit();
        } else {
            let (label, us): (String, f32) = arg(&value, "time unit")?;
            self.s().set_time_unit(label, us);
        }
        Ok(())
    }

    // HUD and overlays

    /// Which HUD parts are shown and how they are set up.
    #[wasm_bindgen(getter, unchecked_return_type = "Hud")]
    pub fn hud(&self) -> R<JsValue> {
        to_js(self.r().hud())
    }

    /// Show or hide the elapsed-time clock. Options left out keep their
    /// current value.
    #[wasm_bindgen(js_name = setHudClock)]
    pub fn set_hud_clock(
        &self,
        enabled: Option<bool>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ corner?: HudCorner; size?: number; decimals?: number; showTotal?: boolean; color?: Color }")]
        options: JsValue,
    ) -> R<()> {
        let o: ClockOpts = opts(&options)?;
        let mut hud: Hud = self.r().hud().clone();
        hud.clock = enabled.unwrap_or(true).then(|| {
            let mut c = hud.clock.clone().unwrap_or_else(HudClock::default);
            if let Some(v) = o.corner { c.corner = v.0; }
            if let Some(v) = o.size { c.size = v; }
            if let Some(v) = o.decimals { c.decimals = v; }
            if let Some(v) = o.show_total { c.show_total = v; }
            if let Some(v) = o.color { c.color = Some(v.0); }
            c
        });
        self.s().set_hud(hud);
        Ok(())
    }

    /// Show or hide the progress bar (bottom edge, or top with `top: true`).
    #[wasm_bindgen(js_name = setHudProgress)]
    pub fn set_hud_progress(
        &self,
        enabled: Option<bool>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ top?: boolean; thickness?: number; color?: Color }")]
        options: JsValue,
    ) -> R<()> {
        let o: ProgressOpts = opts(&options)?;
        let mut hud: Hud = self.r().hud().clone();
        hud.progress = enabled.unwrap_or(true).then(|| {
            let mut p = hud.progress.clone().unwrap_or_else(HudProgress::default);
            if let Some(v) = o.top { p.top = v; }
            if let Some(v) = o.thickness { p.thickness = v; }
            if let Some(v) = o.color { p.color = Some(v.0); }
            p
        });
        self.s().set_hud(hud);
        Ok(())
    }

    /// Show or hide the minimap. `region` (`[[minX, minY], [maxX, maxY]]`)
    /// fixes the world area it shows; by default it fits the content.
    #[wasm_bindgen(js_name = setHudMinimap)]
    pub fn set_hud_minimap(
        &self,
        enabled: Option<bool>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ corner?: HudCorner; size?: number; color?: Color; region?: [[number, number], [number, number]] }")]
        options: JsValue,
    ) -> R<()> {
        let o: MinimapOpts = opts(&options)?;
        let mut hud: Hud = self.r().hud().clone();
        hud.minimap = enabled.unwrap_or(true).then(|| {
            let mut m = hud.minimap.clone().unwrap_or_else(HudMinimap::default);
            if let Some(v) = o.corner { m.corner = v.0; }
            if let Some(v) = o.size { m.size = v; }
            if let Some(v) = o.color { m.color = Some(v.0); }
            if let Some([a, b]) = o.region { m.region = Some((Vec2::from(a), Vec2::from(b))); }
            m
        });
        self.s().set_hud(hud);
        Ok(())
    }

    /// Show or hide the Gantt strip drawn into the canvas (see `setGantt`).
    /// `window` shows only that much time around the cursor.
    #[wasm_bindgen(js_name = setHudGantt)]
    pub fn set_hud_gantt(
        &self,
        enabled: Option<bool>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ top?: boolean; height?: number; window?: number }")]
        options: JsValue,
    ) -> R<()> {
        let o: GanttHudOpts = opts(&options)?;
        let mut hud: Hud = self.r().hud().clone();
        hud.gantt = enabled.unwrap_or(true).then(|| {
            let mut g = hud.gantt.clone().unwrap_or_else(HudGantt::default);
            if let Some(v) = o.top { g.top = v; }
            if let Some(v) = o.height { g.height = v; }
            if o.window.is_some() { g.window = o.window; }
            g
        });
        self.s().set_hud(hud);
        Ok(())
    }

    /// Draw the paths of upcoming moves as dashed lines, per kind of mover.
    /// `dash: null` draws solid lines.
    ///
    /// ```js
    /// scene.setPathPreview({ tweezers: true, color: "#ffffff80" });
    /// ```
    #[wasm_bindgen(js_name = setPathPreview)]
    pub fn set_path_preview(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "{ atoms?: boolean; tweezers?: boolean; aods?: boolean; color?: Color; width?: number; dash?: [number, number] | null }")]
        options: JsValue,
    ) -> R<()> {
        let o: PathPreviewOpts = opts(&options)?;
        let stroke = o.color.map(|c| {
            let mut s = Stroke::new(c.0, o.width);
            s.dash = o.dash.map(|[d, g]| ad::DashPattern::new(d, g));
            s
        });
        self.s().set_path_preview(PathPreview { atoms: o.atoms, tweezers: o.tweezers, aods: o.aods, stroke });
        Ok(())
    }

    /// How every gate fire animates, unless a gate sets its own
    /// (`setAnimation`). `amplitude` (default 0.25) scales the effect.
    #[wasm_bindgen(js_name = setGateAnimation)]
    pub fn set_gate_animation(
        &self,
        #[wasm_bindgen(unchecked_param_type = "GateAnimation")] kind: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ amplitude?: number }")] options: JsValue,
    ) -> R<()> {
        let o: AmplitudeOpts = opts(&options)?;
        self.s().set_gate_animation(named(&kind)?, o.amplitude.unwrap_or(0.25));
        Ok(())
    }

    // Camera

    /// Use an orthographic camera looking down at `(centerX, centerY)`.
    /// `zoom` is the visible height in world units (default 10).
    #[wasm_bindgen(js_name = setCameraOrtho)]
    pub fn set_camera_ortho(
        &self,
        center_x: f32,
        center_y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ zoom?: number; rotation?: number }")] options: JsValue,
    ) -> R<()> {
        let o: OrthoOpts = opts(&options)?;
        self.s().set_camera(CameraMode::Orthographic {
            center: Vec2::new(center_x, center_y),
            zoom: o.zoom.unwrap_or(10.0),
            rotation: o.rotation,
        });
        Ok(())
    }

    /// Use a perspective camera at `eye` looking at `target` (default the
    /// origin), with `up` (default `[0, 0, 1]`) and vertical field of view
    /// `fovY` in radians (default π/4).
    #[wasm_bindgen(js_name = setCameraPerspective)]
    pub fn set_camera_perspective(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point")] eye: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ target?: Point; up?: Point; fovY?: number }")]
        options: JsValue,
    ) -> R<()> {
        let o: PerspectiveOpts = opts(&options)?;
        self.s().set_camera(CameraMode::Perspective {
            eye: point(&eye, "eye")?,
            target: o.target.map_or(Vec3::ZERO, |p| p.0),
            up: o.up.map_or(Vec3::Z, |p| p.0),
            fov_y: o.fov_y.unwrap_or(std::f32::consts::FRAC_PI_4),
        });
        Ok(())
    }

    /// The camera: `{ mode: "orthographic", center, zoom, rotation }` or
    /// `{ mode: "perspective", eye, target, up, fovY }`.
    #[wasm_bindgen(getter, unchecked_return_type = "CameraState")]
    pub fn camera(&self) -> JsValue {
        let o = js_sys::Object::new();
        let set = |k: &str, v: JsValue| {
            let _ = js_sys::Reflect::set(&o, &k.into(), &v);
        };
        match self.r().camera().mode {
            CameraMode::Orthographic { center, zoom, rotation } => {
                set("mode", "orthographic".into());
                set("center", vec2_js(center));
                set("zoom", zoom.into());
                set("rotation", rotation.into());
            }
            CameraMode::Perspective { eye, target, up, fov_y } => {
                set("mode", "perspective".into());
                set("eye", vec3_js(eye));
                set("target", vec3_js(target));
                set("up", vec3_js(up));
                set("fovY", fov_y.into());
            }
        }
        o.into()
    }

    /// Frame every entity, with `padding` world units around them (default 1).
    #[wasm_bindgen(js_name = fitToContent)]
    pub fn fit_to_content(&self, padding: Option<f32>) {
        self.s().fit_to_content(padding.unwrap_or(1.0));
    }

    /// Animate the camera centre to `(x, y)` from the cursor on, and the
    /// zoom to `zoom` when it is positive.
    #[wasm_bindgen(js_name = moveCamera)]
    pub fn move_camera(
        &self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ zoom?: number; duration?: number; easing?: Easing }")]
        options: JsValue,
    ) -> R<()> {
        let o: MoveCameraOpts = opts(&options)?;
        let t = ad::Transition::new(o.duration, o.easing.map_or(ad::Easing::CubicInOut, |e| e.0));
        let mut s = self.s();
        s.animate_camera_center(Vec2::new(x, y), t);
        if o.zoom > 0.0 {
            s.animate_camera_zoom(o.zoom, t);
        }
        Ok(())
    }

    // Trajectories

    /// Record each atom's path during playback and draw it as a fading trail.
    #[wasm_bindgen(js_name = enableTrajectories)]
    pub fn enable_trajectories(&self, enabled: Option<bool>) {
        self.s().set_record_trajectories(enabled.unwrap_or(true));
    }

    /// Forget the recorded trails.
    #[wasm_bindgen(js_name = clearTrajectories)]
    pub fn clear_trajectories(&self) {
        self.s().clear_trajectories();
    }

    // Counts

    /// Number of atoms.
    #[wasm_bindgen(getter, js_name = atomCount)]
    pub fn atom_count(&self) -> u32 { self.r().atom_count() as u32 }
    /// Number of traps (tweezers included).
    #[wasm_bindgen(getter, js_name = trapCount)]
    pub fn trap_count(&self) -> u32 { self.r().trap_count() as u32 }
    /// Number of AODs.
    #[wasm_bindgen(getter, js_name = aodCount)]
    pub fn aod_count(&self) -> u32 { self.r().aod_count() as u32 }
    /// Number of gate types.
    #[wasm_bindgen(getter, js_name = gateCount)]
    pub fn gate_count(&self) -> u32 { self.r().gate_count() as u32 }
    /// Number of roles.
    #[wasm_bindgen(getter, js_name = roleCount)]
    pub fn role_count(&self) -> u32 { self.r().role_count() as u32 }
    /// Number of groups.
    #[wasm_bindgen(getter, js_name = groupCount)]
    pub fn group_count(&self) -> u32 { self.r().group_count() as u32 }
    /// Number of zones.
    #[wasm_bindgen(getter, js_name = zoneCount)]
    pub fn zone_count(&self) -> u32 { self.r().zone_count() as u32 }
    /// Number of axes.
    #[wasm_bindgen(getter, js_name = axisCount)]
    pub fn axis_count(&self) -> u32 { self.r().axis_count() as u32 }
    /// Number of scale bars.
    #[wasm_bindgen(getter, js_name = scaleBarCount)]
    pub fn scale_bar_count(&self) -> u32 { self.r().scale_bar_count() as u32 }
    /// Number of grids.
    #[wasm_bindgen(getter, js_name = gridCount)]
    pub fn grid_count(&self) -> u32 { self.r().grid_count() as u32 }
    /// Number of waypoints.
    #[wasm_bindgen(getter, js_name = waypointCount)]
    pub fn waypoint_count(&self) -> u32 { self.r().waypoint_count() as u32 }

    /// Every atom.
    #[wasm_bindgen(unchecked_return_type = "Atom[]")]
    pub fn atoms(&self) -> JsValue {
        list_js(self.r().atoms().map(|(id, _)| atom_js(id)))
    }

    /// Every trap, tweezers included.
    #[wasm_bindgen(unchecked_return_type = "Trap[]")]
    pub fn traps(&self) -> JsValue {
        list_js(self.r().traps().map(|(id, _)| trap_js(id)))
    }

    // Queries

    /// The atom closest to `(x, y)` and its distance, or `null` without atoms.
    #[wasm_bindgen(js_name = nearestAtom, unchecked_return_type = "{ atom: Atom; distance: number } | null")]
    pub fn nearest_atom(&self, x: f32, y: f32) -> JsValue {
        match self.r().nearest_atom(Vec2::new(x, y)) {
            Some((id, d)) => {
                let o = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&o, &"atom".into(), &atom_js(id));
                let _ = js_sys::Reflect::set(&o, &"distance".into(), &d.into());
                o.into()
            }
            None => JsValue::NULL,
        }
    }

    /// Visible atoms, traps and shapes within `radius` (default 0.5) of the
    /// world point `(x, y)`, closest first.
    #[wasm_bindgen(unchecked_return_type = "{ entity: Atom | Trap | Shape; distance: number }[]")]
    pub fn pick(&self, x: f32, y: f32, radius: Option<f32>) -> JsValue {
        hits_js(&self.r().pick(Vec2::new(x, y), radius.unwrap_or(0.5)))
    }

    /// The world point under the pixel `(screenX, screenY)` of a viewport
    /// `viewportW × viewportH` pixels, as `[x, y]`.
    #[wasm_bindgen(js_name = screenToWorld, unchecked_return_type = "[number, number]")]
    pub fn screen_to_world(&self, screen_x: f32, screen_y: f32, viewport_w: f32, viewport_h: f32) -> JsValue {
        vec2_js(self.r().screen_to_world(screen_x, screen_y, viewport_w, viewport_h))
    }

    /// Pairs of atoms closer than `tolerance` (default 0.5), as `[a, b, distance]`.
    #[wasm_bindgen(js_name = overlappingAtoms, unchecked_return_type = "[Atom, Atom, number][]")]
    pub fn overlapping_atoms(&self, tolerance: Option<f32>) -> JsValue {
        list_js(self.r().overlapping_atoms(tolerance.unwrap_or(0.5)).into_iter().map(|(a, b, d)| {
            list_js([atom_js(a), atom_js(b), d.into()])
        }))
    }

    /// Pairs of traps closer than `tolerance` (default 0.5), as `[a, b, distance]`.
    #[wasm_bindgen(js_name = overlappingTraps, unchecked_return_type = "[Trap, Trap, number][]")]
    pub fn overlapping_traps(&self, tolerance: Option<f32>) -> JsValue {
        list_js(self.r().overlapping_traps(tolerance.unwrap_or(0.5)).into_iter().map(|(a, b, d)| {
            list_js([trap_js(a), trap_js(b), d.into()])
        }))
    }

    /// Atoms outside the rectangle.
    #[wasm_bindgen(js_name = atomsOutside, unchecked_return_type = "Atom[]")]
    pub fn atoms_outside(&self, min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> JsValue {
        let ids = self.r().atoms_outside_rect(Vec2::new(min_x, min_y), Vec2::new(max_x, max_y));
        list_js(ids.into_iter().map(atom_js))
    }

    /// Traps outside the rectangle.
    #[wasm_bindgen(js_name = trapsOutside, unchecked_return_type = "Trap[]")]
    pub fn traps_outside(&self, min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> JsValue {
        let ids = self.r().traps_outside_rect(Vec2::new(min_x, min_y), Vec2::new(max_x, max_y));
        list_js(ids.into_iter().map(trap_js))
    }

    // Selection

    /// Add an atom or trap to the selection, which draws a ring around it.
    pub fn select(&self, #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue) -> R<()> {
        let h = handle(&entity)?;
        match h.kind {
            Kind::Atom => self.s().select_atom(h.atom()?),
            Kind::Trap => self.s().select_trap(h.trap()?),
            _ => return Err(not_for("select", &h)),
        }
        Ok(())
    }

    /// Remove an atom or trap from the selection.
    pub fn deselect(&self, #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue) -> R<()> {
        let h = handle(&entity)?;
        match h.kind {
            Kind::Atom => self.s().deselect_atom(h.atom()?),
            Kind::Trap => self.s().deselect_trap(h.trap()?),
            _ => return Err(not_for("deselect", &h)),
        }
        Ok(())
    }

    /// Select an unselected atom or trap, deselect a selected one.
    #[wasm_bindgen(js_name = toggleSelect)]
    pub fn toggle_select(&self, #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue) -> R<()> {
        let h = handle(&entity)?;
        match h.kind {
            Kind::Atom => self.s().toggle_select_atom(h.atom()?),
            Kind::Trap => self.s().toggle_select_trap(h.trap()?),
            _ => return Err(not_for("toggleSelect", &h)),
        }
        Ok(())
    }

    /// Empty the selection.
    #[wasm_bindgen(js_name = clearSelection)]
    pub fn clear_selection(&self) {
        self.s().clear_selection();
    }

    /// Whether an atom or trap is selected.
    #[wasm_bindgen(js_name = isSelected)]
    pub fn is_selected(&self, #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue) -> R<bool> {
        let h = handle(&entity)?;
        match h.kind {
            Kind::Atom => Ok(self.r().is_atom_selected(h.atom()?)),
            Kind::Trap => Ok(self.r().is_trap_selected(h.trap()?)),
            _ => Err(not_for("isSelected", &h)),
        }
    }

    /// Number of selected atoms and traps.
    #[wasm_bindgen(getter, js_name = selectionCount)]
    pub fn selection_count(&self) -> u32 {
        self.r().selection_count() as u32
    }

    /// The selected atoms and traps.
    #[wasm_bindgen(getter, unchecked_return_type = "(Atom | Trap)[]")]
    pub fn selected(&self) -> JsValue {
        let s = self.r();
        list_js(s.selected_atoms().into_iter().map(atom_js).chain(s.selected_traps().into_iter().map(trap_js)))
    }

    /// Style the selection ring: `color`, `ringWidth` and `expansion` (how
    /// far it sits outside the entity), in world units.
    #[wasm_bindgen(js_name = setSelectionStyle)]
    pub fn set_selection_style(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "{ color?: Color; ringWidth?: number; expansion?: number }")]
        options: JsValue,
    ) -> R<()> {
        let o: SelectionOpts = opts(&options)?;
        let mut style = self.r().selection_style().clone();
        if let Some(c) = o.color { style.color = c.0; }
        if let Some(v) = o.ring_width { style.ring_width = v; }
        if let Some(v) = o.expansion { style.expansion = v; }
        self.s().set_selection_style(style);
        Ok(())
    }

    // Frames, documents and export

    /// The displayed state at the cursor (entities, objects, camera, theme)
    /// as a {@link Frame}, without the timeline.
    pub fn snapshot(&self) -> Frame {
        Frame { inner: self.r().snapshot() }
    }

    /// Replace the scene's contents with `frame` and drop the timeline, the
    /// recorded trails and the selection. Handles taken before the snapshot
    /// stay valid; handles of entities added after it no longer are.
    pub fn restore(&self, frame: &Frame) {
        self.s().restore(&frame.inner);
    }

    /// The scene as a {@link Document}: its authored base frame, its timeline and
    /// metadata, ready to save.
    #[wasm_bindgen(js_name = toDocument)]
    pub fn to_document(&self) -> Document {
        Document { inner: self.r().to_document() }
    }

    /// The displayed frame as an SVG string of `width × height` pixels
    /// (default 800 × 600). Needs no GPU.
    #[wasm_bindgen(js_name = exportSvg)]
    pub fn export_svg(
        &self,
        width: Option<f32>,
        height: Option<f32>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ background?: Color }")] options: JsValue,
    ) -> R<String> {
        let o: BackgroundOpts = opts(&options)?;
        let s = self.r();
        let opts = SvgOptions {
            width: width.unwrap_or(800.0),
            height: height.unwrap_or(600.0),
            background: o.background.map_or(*s.background(), |c| c.0),
        };
        Ok(export_svg(&s, &opts))
    }
}

pub(crate) fn hits_js(hits: &[ad::HitResult]) -> JsValue {
    list_js(hits.iter().map(|h| {
        let o = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&o, &"entity".into(), &entity_js(h.entity));
        let _ = js_sys::Reflect::set(&o, &"distance".into(), &h.distance.into());
        o.into()
    }))
}
