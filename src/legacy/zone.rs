// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! JavaScript-facing wrapper around [`Zone`].
//!
//! Zones are lightweight named regions over a set of traps.  Mutators
//! that touch trap or shape state (`setColor`, `tintTraps`,
//! `recomputeArea`, `addLabels`) take the owning [`JsScene`] as their
//! first argument because wasm-bindgen classes don't share mutable
//! state with each other directly.

use atomdance_scene::{Color, LabelSides, LabelStyle, TrapStyle, Zone, ZoneStyle};
use glam::Vec2;
use wasm_bindgen::prelude::*;

use super::JsScene;
use super::convert::{id_to_js, js_to_color, js_to_color_or, js_to_trap_id};

/// A named region with references to traps, a background polygon, and
/// an optional text label.
///
/// @deprecated Use zone handles on `Scene` (`addZoneGrid`, `addZoneFromTraps`).
#[wasm_bindgen]
pub struct JsZone {
    pub(crate) inner: Zone,
}

fn apply_zone_style(style: &mut ZoneStyle, opts: &JsValue) {
    if !opts.is_object() {
        return;
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"color".into()) {
        if !v.is_undefined() {
            style.color = js_to_color_or(&v, style.color);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"padding".into()) {
        if let Some(n) = v.as_f64() {
            style.padding = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"fillAlpha".into()) {
        if let Some(n) = v.as_f64() {
            style.fill_alpha = n as f32;
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"opacity".into()) {
        if let Some(n) = v.as_f64() {
            style.opacity = n as f32;
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"convex".into()) {
        if let Some(b) = v.as_bool() {
            style.convex = b;
        }
    }
}

fn parse_label_style(opts: &JsValue) -> LabelStyle {
    let mut style = LabelStyle::default();
    if !opts.is_object() {
        return style;
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"color".into()) {
        if !v.is_undefined() {
            style.color = js_to_color_or(&v, style.color);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"size".into()) {
        if let Some(n) = v.as_f64() {
            style.size = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"sides".into()) {
        if v.is_object() {
            let mut sides = LabelSides::default();
            for (key, dst) in [
                ("top", &mut sides.top),
                ("bottom", &mut sides.bottom),
                ("left", &mut sides.left),
                ("right", &mut sides.right),
            ] {
                if let Ok(side) = js_sys::Reflect::get(&v, &key.into()) {
                    if let Some(b) = side.as_bool() {
                        *dst = b;
                    }
                }
            }
            style.sides = sides;
        }
    }
    style
}

#[wasm_bindgen]
impl JsScene {
    /// Create a rectangular zone pre-filled with a `cols × rows` grid
    /// of static traps.  `style` is an optional [`ZoneStyle`]-like
    /// object (`color`, `padding`, `fillAlpha`, `opacity`, `convex`);
    /// `trapStyle` is an optional [trap-style options object](JsScene::set_trap_style).
    #[wasm_bindgen(js_name = createZoneGrid)]
    pub fn create_zone_grid(
        &mut self,
        label: Option<String>,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
        cols: u32,
        rows: u32,
        style: JsValue,
        trap_style: JsValue,
    ) -> JsZone {
        super::warn_deprecated("JsZone", "zone handles on Scene");
        let mut zone_style = ZoneStyle::default();
        apply_zone_style(&mut zone_style, &style);
        let mut t_style = TrapStyle::default();
        super::convert::apply_trap_style(&mut t_style, &trap_style);
        JsZone {
            inner: Zone::with_grid(
                &mut self.scene,
                label.as_deref(),
                Vec2::new(min_x, min_y),
                Vec2::new(max_x, max_y),
                zone_style,
                cols as usize,
                rows as usize,
                t_style,
            ),
        }
    }

    /// Create a zone from existing trap IDs.  Computes a padded convex
    /// hull around the traps and tints them with the zone colour.
    #[wasm_bindgen(js_name = createZoneFromTraps)]
    pub fn create_zone_from_traps(
        &mut self,
        label: Option<String>,
        trap_ids: Vec<f64>,
        style: JsValue,
    ) -> JsZone {
        super::warn_deprecated("JsZone", "zone handles on Scene");
        let ids: Vec<_> = trap_ids.into_iter().map(js_to_trap_id).collect();
        let mut zone_style = ZoneStyle::default();
        apply_zone_style(&mut zone_style, &style);
        JsZone {
            inner: Zone::from_traps(&mut self.scene, label.as_deref(), &ids, zone_style),
        }
    }

    /// Create an empty zone with explicit bounds — add traps with
    /// [`JsZone::addTraps`](JsZone::add_traps) and call
    /// [`JsZone::recomputeArea`](JsZone::recompute_area).
    #[wasm_bindgen(js_name = createZoneEmpty)]
    pub fn create_zone_empty(
        &mut self,
        label: Option<String>,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
        style: JsValue,
    ) -> JsZone {
        super::warn_deprecated("JsZone", "zone handles on Scene");
        let mut zone_style = ZoneStyle::default();
        apply_zone_style(&mut zone_style, &style);
        JsZone {
            inner: Zone::new(
                &mut self.scene,
                label.as_deref(),
                Vec2::new(min_x, min_y),
                Vec2::new(max_x, max_y),
                zone_style,
            ),
        }
    }
}

impl JsZone {
    // A detached zone has no drawn outline yet, so approximate it by the trap
    // extent grown by the padding.
    fn padded_bounds(&self) -> (glam::Vec2, glam::Vec2) {
        let (min, max) = self.inner.bounds();
        let pad = glam::Vec2::splat(self.inner.padding());
        (min - pad, max + pad)
    }
}

#[wasm_bindgen]
impl JsZone {
    /// Background polygon shape ID.
    #[wasm_bindgen(getter, js_name = shapeId)]
    pub fn shape_id(&self) -> f64 {
        id_to_js(self.inner.shape_id)
    }

    /// Optional text-label shape ID (`null` if no label).
    #[wasm_bindgen(getter, js_name = labelId)]
    pub fn label_id(&self) -> Option<f64> {
        self.inner.label_id.map(id_to_js)
    }

    /// All trap IDs belonging to the zone.
    #[wasm_bindgen(getter)]
    pub fn traps(&self) -> Vec<f64> {
        self.inner.traps().iter().copied().map(id_to_js).collect()
    }

    #[wasm_bindgen(getter, js_name = trapCount)]
    pub fn trap_count(&self) -> u32 {
        self.inner.trap_count() as u32
    }

    #[wasm_bindgen(getter)]
    pub fn cols(&self) -> u32 {
        self.inner.cols() as u32
    }

    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> u32 {
        self.inner.rows() as u32
    }

    #[wasm_bindgen(getter)]
    pub fn padding(&self) -> f32 {
        self.inner.padding()
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> f32 {
        self.inner.width()
    }

    #[wasm_bindgen(getter)]
    pub fn height(&self) -> f32 {
        self.inner.height()
    }

    /// Zone primary colour, as `[r, g, b, a]`.
    #[wasm_bindgen(getter)]
    pub fn color(&self) -> JsValue {
        super::convert::color_to_js(self.inner.color())
    }

    /// World-space min/max of the visual polygon (padded trap AABB).
    /// Returns `{ min: [x, y], max: [x, y] }`.
    #[wasm_bindgen(getter)]
    pub fn bounds(&self) -> JsValue {
        let obj = js_sys::Object::new();
        let (min, max) = self.padded_bounds();
        let min_arr = js_sys::Array::new();
        min_arr.push(&(min.x as f64).into());
        min_arr.push(&(min.y as f64).into());
        let max_arr = js_sys::Array::new();
        max_arr.push(&(max.x as f64).into());
        max_arr.push(&(max.y as f64).into());
        let _ = js_sys::Reflect::set(&obj, &"min".into(), &min_arr);
        let _ = js_sys::Reflect::set(&obj, &"max".into(), &max_arr);
        obj.into()
    }

    /// Is the world-space point `(x, y)` inside the visual polygon?
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let (min, max) = self.padded_bounds();
        x >= min.x && x <= max.x && y >= min.y && y <= max.y
    }

    /// Trap at grid position `(col, row)` for grid-created zones.
    /// Returns `undefined` for out-of-bounds or non-grid zones.
    #[wasm_bindgen(js_name = trapAt)]
    pub fn trap_at(&self, col: u32, row: u32) -> Option<f64> {
        self.inner
            .trap_at(col as usize, row as usize)
            .map(id_to_js)
    }

    /// Add an existing trap to this zone.  Call
    /// [`recomputeArea`](JsZone::recompute_area) afterwards to refresh
    /// the visual polygon.
    #[wasm_bindgen(js_name = addTrap)]
    pub fn add_trap(&mut self, id: f64) {
        self.inner.add_trap(js_to_trap_id(id));
    }

    #[wasm_bindgen(js_name = addTraps)]
    pub fn add_traps(&mut self, ids: Vec<f64>) {
        let converted: Vec<_> = ids.into_iter().map(js_to_trap_id).collect();
        self.inner.add_traps(&converted);
    }

    /// Change the zone colour: area fill, stroke, and all trap colours.
    #[wasm_bindgen(js_name = setColor)]
    pub fn set_color(&mut self, scene: &mut JsScene, color: JsValue) {
        let c = js_to_color(&color);
        self.inner.set_color(&mut scene.scene, c);
    }

    /// Retint traps only (leaves the area alone).
    #[wasm_bindgen(js_name = tintTraps)]
    pub fn tint_traps(&self, scene: &mut JsScene, color: JsValue) {
        let c = js_to_color_or(&color, Color::WHITE);
        self.inner.tint_traps(&mut scene.scene, c);
    }

    /// Re-fit the visual polygon to the current trap positions.  Use
    /// after `addTrap` or after animating traps that belong to the
    /// zone.
    #[wasm_bindgen(js_name = recomputeArea)]
    pub fn recompute_area(&mut self, scene: &mut JsScene) {
        self.inner.recompute_area(&mut scene.scene);
    }

    /// Add column (A, B, C…) and row (1, 2, 3…) labels around the grid.
    /// `labelStyle` keys: `color`, `size`, `sides` (`{ top, bottom,
    /// left, right }`).  Returns the shape IDs of the new labels.
    #[wasm_bindgen(js_name = addLabels)]
    pub fn add_labels(&self, scene: &mut JsScene, label_style: JsValue) -> Vec<f64> {
        let style = parse_label_style(&label_style);
        self.inner
            .add_labels(&mut scene.scene, style)
            .into_iter()
            .map(id_to_js)
            .collect()
    }
}
