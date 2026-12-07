// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! Traps, atoms and shapes: adding, spawning, styling and editing them.

use atomdance_scene as ad;
use ad::{DashPattern, ShapeKind, Stroke, TrapKind, TrapStyle};
use glam::Vec3;
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::{Scene, found};
use crate::convert::*;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ZOpts {
    z: f32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct FadeOpts {
    fade: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct MoveInOpts {
    z: f32,
    duration: f32,
}

impl Default for MoveInOpts {
    fn default() -> Self {
        MoveInOpts { z: 0.0, duration: 0.3 }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct LoseOpts {
    fade: f32,
}

impl Default for LoseOpts {
    fn default() -> Self {
        LoseOpts { fade: 0.3 }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct HeraldOpts {
    success: bool,
    duration: f32,
}

impl Default for HeraldOpts {
    fn default() -> Self {
        HeraldOpts { success: true, duration: 0.5 }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct KindOpts {
    kind: Option<E<TrapKind>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct TrapGridOpts {
    spacing: f32,
    origin: Option<Point>,
    kind: Option<E<TrapKind>>,
}

impl Default for TrapGridOpts {
    fn default() -> Self {
        TrapGridOpts { spacing: 1.0, origin: None, kind: None }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct TensorGridOpts {
    x_intensities: Option<Vec<f32>>,
    y_intensities: Option<Vec<f32>>,
    kind: Option<E<TrapKind>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct GridLinesOpts {
    origin: Option<Point>,
    cols: usize,
    rows: usize,
    spacing: f32,
    stroke_color: Option<ColorArg>,
    stroke_width: f32,
}

impl Default for GridLinesOpts {
    fn default() -> Self {
        GridLinesOpts { origin: None, cols: 8, rows: 8, spacing: 1.0, stroke_color: None, stroke_width: 0.02 }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct WidthOpts {
    width: Option<f32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct GapOpts {
    gap: Option<f32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct WeightOpts {
    weight: Option<u16>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ShowOpts {
    show: bool,
}

impl Default for ShowOpts {
    fn default() -> Self {
        ShowOpts { show: true }
    }
}

#[wasm_bindgen]
impl Scene {
    // Adding entities

    /// Add a trap at `(x, y)`. `kind: "dynamic"` makes it a tweezer (see
    /// `addTweezer`). It exists from `t = 0`.
    #[wasm_bindgen(js_name = addTrap, unchecked_return_type = "Trap")]
    pub fn add_trap(
        &self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number; kind?: TrapKind }")] options: JsValue,
    ) -> R<JsValue> {
        let o: TrapOpts = opts(&options)?;
        let trap = ad::Trap::new(Vec3::new(x, y, o.z), o.kind());
        Ok(trap_js(self.s().add_trap(trap)))
    }

    /// Add a tweezer: a dynamic trap that can move, pick up and release atoms.
    #[wasm_bindgen(js_name = addTweezer, unchecked_return_type = "Trap")]
    pub fn add_tweezer(
        &self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ZOpts = opts(&options)?;
        let trap = ad::Trap::new(Vec3::new(x, y, o.z), TrapKind::Dynamic);
        Ok(trap_js(self.s().add_trap(trap)))
    }

    /// Add an atom at `(x, y)`, or at a trap's position when the first
    /// argument is a trap. The scene does not link the two: moving the trap
    /// later leaves the atom behind unless the sequence picks it up.
    ///
    /// ```js
    /// const a = scene.addAtom(1, 2);
    /// const b = scene.addAtom(scene.addTrap(3, 0));
    /// ```
    #[wasm_bindgen(js_name = addAtom, unchecked_return_type = "Atom")]
    pub fn add_atom(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number | Trap")] x_or_trap: JsValue,
        y: Option<f32>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ZOpts = opts(&options)?;
        let pos = match x_or_trap.as_f64() {
            Some(x) => Vec3::new(x as f32, y.ok_or_else(|| err("addAtom(x, y): y is missing"))?, o.z),
            None => {
                let h = handle(&x_or_trap)?;
                let id = h.trap()?;
                let s = self.r();
                let trap = s.trap(id);
                found(trap.is_some(), &h)?;
                trap.map_or(Vec3::ZERO, |t| t.position)
            }
        };
        Ok(atom_js(self.s().add_atom(ad::Atom::new(pos))))
    }

    /// Add a rectangle from `(minX, minY)` to `(maxX, maxY)`. `color` gives a
    /// quick fill on the background layer (default a faint white); `fill`
    /// and `stroke` give full control. `dash` (with `gap`, default `dash`)
    /// dashes the stroke and needs one.
    #[wasm_bindgen(js_name = addRect, unchecked_return_type = "Shape")]
    pub fn add_rect(
        &self,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "RectOptions")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = o.rect(Vec3::new(min_x, min_y, -0.5), Vec3::new(max_x, max_y, -0.5))?;
        Ok(shape_js(self.s().add_shape(shape)))
    }

    /// Add a circle of `radius` (default 1) centred on `(x, y)`.
    #[wasm_bindgen(js_name = addCircle, unchecked_return_type = "Shape")]
    pub fn add_circle(
        &self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { z?: number; radius?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = o.circle(Vec3::new(x, y, o.z), o.radius.unwrap_or(1.0))?;
        Ok(shape_js(self.s().add_shape(shape)))
    }

    /// Add a polyline through `points`; `closed: true` joins the ends.
    #[wasm_bindgen(js_name = addLine, unchecked_return_type = "Shape")]
    pub fn add_line(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] points: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { closed?: boolean }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = o.line(crate::convert::points(&points, "points")?)?;
        Ok(shape_js(self.s().add_shape(shape)))
    }

    /// Add a polygon with these vertices.
    #[wasm_bindgen(js_name = addPolygon, unchecked_return_type = "Shape")]
    pub fn add_polygon(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] vertices: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = o.polygon(points(&vertices, "vertices")?)?;
        Ok(shape_js(self.s().add_shape(shape)))
    }

    /// Add a text label at `(x, y)`. `scale` is the text height in world
    /// units, `rotation` is counter-clockwise in radians, `font` and
    /// `weight` pick the typeface (default the bundled Inter, weight 400).
    /// White, on the overlay layer, unless overridden.
    #[wasm_bindgen(js_name = addText, unchecked_return_type = "Shape")]
    pub fn add_text(
        &self,
        x: f32,
        y: f32,
        text: &str,
        #[wasm_bindgen(unchecked_optional_param_type = "TextOptions")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = o.text(Vec3::new(x, y, o.z), text)?;
        Ok(shape_js(self.s().add_shape(shape)))
    }

    /// Add an arrow from `from` to `to`.
    #[wasm_bindgen(js_name = addArrow, unchecked_return_type = "Shape")]
    pub fn add_arrow(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point")] from: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Point")] to: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = o.arrow(point(&from, "from")?, point(&to, "to")?)?;
        Ok(shape_js(self.s().add_shape(shape)))
    }

    /// Add a `cols × rows` grid of traps, `spacing` apart (default 1), from
    /// `origin` (default `[0, 0]`), row by row.
    #[wasm_bindgen(js_name = createTrapGrid, unchecked_return_type = "Trap[]")]
    pub fn create_trap_grid(
        &self,
        cols: usize,
        rows: usize,
        #[wasm_bindgen(unchecked_optional_param_type = "{ spacing?: number; origin?: Point; kind?: TrapKind }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: TrapGridOpts = opts(&options)?;
        let kind = o.kind.map_or(TrapKind::Static, |k| k.0);
        let origin = o.origin.map_or(Vec3::ZERO, |p| p.0);
        let ids = ad::helpers::create_trap_grid(&mut self.s(), cols, rows, o.spacing, origin, kind, TrapStyle::default());
        Ok(list_js(ids.into_iter().map(trap_js)))
    }

    /// Add a trap at each point.
    #[wasm_bindgen(js_name = createTrapArray, unchecked_return_type = "Trap[]")]
    pub fn create_trap_array(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] positions: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ kind?: TrapKind }")] options: JsValue,
    ) -> R<JsValue> {
        let o: KindOpts = opts(&options)?;
        let pts = points(&positions, "positions")?;
        let kind = o.kind.map_or(TrapKind::Static, |k| k.0);
        let ids = ad::helpers::create_trap_array(&mut self.s(), &pts, kind, TrapStyle::default());
        Ok(list_js(ids.into_iter().map(trap_js)))
    }

    /// Add a trap at every crossing of the x and y positions, row by row.
    /// A trap's intensity is the product of its column and row intensities
    /// (default 1).
    #[wasm_bindgen(js_name = createTrapTensorGrid, unchecked_return_type = "Trap[]")]
    pub fn create_trap_tensor_grid(
        &self,
        x_positions: Vec<f32>,
        y_positions: Vec<f32>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ xIntensities?: number[]; yIntensities?: number[]; kind?: TrapKind }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: TensorGridOpts = opts(&options)?;
        let xi = o.x_intensities.unwrap_or_else(|| vec![1.0; x_positions.len()]);
        let yi = o.y_intensities.unwrap_or_else(|| vec![1.0; y_positions.len()]);
        if xi.len() != x_positions.len() || yi.len() != y_positions.len() {
            return Err(err("createTrapTensorGrid: one intensity per position"));
        }
        let kind = o.kind.map_or(TrapKind::Static, |k| k.0);
        let ids = ad::helpers::create_trap_tensor_grid(
            &mut self.s(), &x_positions, &y_positions, &xi, &yi, kind, TrapStyle::default(),
        );
        Ok(list_js(ids.into_iter().flatten().map(trap_js)))
    }

    /// Add grid lines (shapes) over `cols × rows` cells. A plain alternative
    /// to `addGrid`, which keeps the grid as one object.
    #[wasm_bindgen(js_name = createGridLines, unchecked_return_type = "Shape[]")]
    pub fn create_grid_lines(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "{ origin?: Point; cols?: number; rows?: number; spacing?: number; strokeColor?: Color; strokeWidth?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: GridLinesOpts = opts(&options)?;
        let color = o.stroke_color.map_or(ad::Color::rgba(0.25, 0.25, 0.25, 0.25), |c| c.0);
        let ids = ad::helpers::create_grid_lines(
            &mut self.s(), o.origin.map_or(Vec3::ZERO, |p| p.0), o.cols, o.rows, o.spacing,
            Stroke::new(color, o.stroke_width),
        );
        Ok(list_js(ids.into_iter().map(shape_js)))
    }

    // Spawning at the cursor

    /// Spawn an atom at the cursor: it exists from the current time on, and
    /// not before. Style it here (`color`, `radius`, `label`, `role`, …);
    /// `fade` ramps it in. Returns a spawned handle for timeline calls.
    #[wasm_bindgen(js_name = spawnAtomAt, unchecked_return_type = "Atom")]
    pub fn spawn_atom_at(
        &self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "AtomStyleOptions & { z?: number; role?: Role; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: AtomOpts = opts(&options)?;
        let id = self.s().spawn_atom_at(o.template(x, y)?, fade(o.fade));
        Ok(Handle::new(Kind::Atom, id, true).to_js())
    }

    /// Spawn a trap at the cursor; see `spawnAtomAt`.
    #[wasm_bindgen(js_name = spawnTrapAt, unchecked_return_type = "Trap")]
    pub fn spawn_trap_at(
        &self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "TrapStyleOptions & { z?: number; kind?: TrapKind; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: TrapOpts = opts(&options)?;
        let id = self.s().spawn_trap_at(o.template(x, y), fade(o.fade));
        Ok(Handle::new(Kind::Trap, id, true).to_js())
    }

    /// Spawn a rectangle at the cursor (white outline by default).
    #[wasm_bindgen(js_name = spawnShapeRectAt, unchecked_return_type = "Shape")]
    pub fn spawn_shape_rect_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point")] min: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Point")] max: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { cornerRadius?: number; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(spawn_rect(&o, &min, &max), o.fade)
    }

    /// Spawn a circle at the cursor.
    #[wasm_bindgen(js_name = spawnShapeCircleAt, unchecked_return_type = "Shape")]
    pub fn spawn_shape_circle_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point")] center: JsValue,
        radius: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(point(&center, "center").and_then(|c| o.circle(c, radius)), o.fade)
    }

    /// Spawn a polygon at the cursor.
    #[wasm_bindgen(js_name = spawnShapePolygonAt, unchecked_return_type = "Shape")]
    pub fn spawn_shape_polygon_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] vertices: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(points(&vertices, "vertices").and_then(|v| o.polygon(v)), o.fade)
    }

    /// Spawn a polyline at the cursor.
    #[wasm_bindgen(js_name = spawnShapeLineAt, unchecked_return_type = "Shape")]
    pub fn spawn_shape_line_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] points: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { closed?: boolean; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(crate::convert::points(&points, "points").and_then(|p| o.line(p)), o.fade)
    }

    /// Spawn a text label at the cursor.
    #[wasm_bindgen(js_name = spawnShapeTextAt, unchecked_return_type = "Shape")]
    pub fn spawn_shape_text_at(
        &self,
        x: f32,
        y: f32,
        text: &str,
        #[wasm_bindgen(unchecked_optional_param_type = "TextOptions & { fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.text(Vec3::new(x, y, o.z), text), o.fade)
    }

    /// Spawn an arrow at the cursor.
    #[wasm_bindgen(js_name = spawnShapeArrowAt, unchecked_return_type = "Shape")]
    pub fn spawn_shape_arrow_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Point")] from: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Point")] to: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = point(&from, "from").and_then(|f| o.arrow(f, point(&to, "to")?));
        self.spawn_shape(shape, o.fade)
    }

    /// Make an atom, trap or shape go away from the cursor on. A spawned
    /// entity stops existing; one added with `add*` is hidden instead, so
    /// seeking back shows it again (use `remove` to delete it at all times).
    /// `fade` ramps it out first.
    #[wasm_bindgen(js_name = despawnAt)]
    pub fn despawn_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ fade?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let f = fade(opts::<FadeOpts>(&options)?.fade);
        match h.kind {
            Kind::Atom => self.s().despawn_atom_at(h.atom_ref()?, f),
            Kind::Trap => self.s().despawn_trap_at(h.trap_ref()?, f),
            Kind::Shape => self.s().despawn_shape_at(h.shape_ref()?, f),
            _ => return Err(not_for("despawnAt", &h)),
        }
        Ok(())
    }

    // Removing

    /// Delete an entity or object at all times. Returns whether it existed.
    /// To make something disappear partway through the timeline, use
    /// `despawnAt` or `Sequence.despawn` instead.
    pub fn remove(&self, #[wasm_bindgen(unchecked_param_type = "Handle")] target: JsValue) -> R<bool> {
        let h = handle(&target)?;
        let mut s = self.s();
        Ok(match h.kind {
            Kind::Atom => s.remove_atom(h.atom()?).is_some(),
            Kind::Trap => s.remove_trap(h.trap()?).is_some(),
            Kind::Shape => s.remove_shape(h.shape()?).is_some(),
            Kind::Aod => s.remove_aod(h.aod()?),
            Kind::Zone => s.remove_zone(h.zone()?).is_some(),
            Kind::Gate => s.remove_gate(h.gate()?),
            Kind::Group => s.remove_group(h.group()?),
            Kind::Role => s.remove_role(h.role()?),
            Kind::Waypoint => s.remove_waypoint(h.waypoint()?),
            Kind::Axis => s.remove_axis(h.axis()?),
            Kind::ScaleBar => s.remove_scale_bar(h.scale_bar()?),
            Kind::Grid => s.remove_grid(h.grid()?),
        })
    }

    // Editing

    /// Move an atom, trap or waypoint to `(x, y)` in the authored scene.
    #[wasm_bindgen(js_name = setPosition)]
    pub fn set_position(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Waypoint")] entity: JsValue,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let p = Vec3::new(x, y, opts::<ZOpts>(&options)?.z);
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Atom => s.set_atom_position(h.atom()?, p),
            Kind::Trap => s.set_trap_position(h.trap()?, p),
            Kind::Waypoint => s.edit_waypoint(h.waypoint()?, |w| w.position = p),
            _ => return Err(not_for("setPosition", &h)),
        };
        found(ok, &h)
    }

    /// The displayed position of an atom, trap or waypoint, as `[x, y, z]`.
    #[wasm_bindgen(unchecked_return_type = "[number, number, number]")]
    pub fn position(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Waypoint")] entity: JsValue,
    ) -> R<JsValue> {
        let h = handle(&entity)?;
        let s = self.r();
        let p = match h.kind {
            Kind::Atom => s.atom(h.atom()?).map(|a| a.position),
            Kind::Trap => s.trap(h.trap()?).map(|t| t.position),
            Kind::Waypoint => s.waypoint(h.waypoint()?).map(|w| w.position),
            _ => return Err(not_for("position", &h)),
        };
        found(p.is_some(), &h)?;
        Ok(vec3_js(p.unwrap_or_default()))
    }

    /// Set the colour of an atom, trap, AOD, zone, gate, axis, scale bar,
    /// grid or waypoint. For a shape use `setFill` or `setStroke`.
    #[wasm_bindgen(js_name = setColor)]
    pub fn set_color(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Aod | Zone | Gate | Axis | ScaleBar | Grid | Waypoint")]
        target: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Color")] color: JsValue,
    ) -> R<()> {
        let h = handle(&target)?;
        let c = crate::convert::color(&color)?;
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Atom => s.set_atom_color(h.atom()?, c),
            Kind::Trap => s.set_trap_color(h.trap()?, c),
            Kind::Aod => s.edit_aod(h.aod()?, |a| a.style.color = Some(c)),
            Kind::Zone => s.edit_zone(h.zone()?, |z, s| z.set_color(s, c)).is_some(),
            Kind::Gate => s.edit_gate(h.gate()?, |g| g.style.color = c),
            Kind::Axis => s.edit_axis(h.axis()?, |a| {
                a.style.color = c;
                a.style.label_color = c;
            }),
            Kind::ScaleBar => s.edit_scale_bar(h.scale_bar()?, |b| {
                b.style.color = c;
                b.style.label_color = c;
            }),
            Kind::Grid => s.edit_grid(h.grid()?, |g| g.stroke.color = c),
            Kind::Waypoint => s.edit_waypoint(h.waypoint()?, |w| w.style.color = c),
            _ => return Err(not_for("setColor", &h)),
        };
        found(ok, &h)
    }

    /// The displayed colour of an atom or trap, theme and role defaults
    /// filled in.
    #[wasm_bindgen(unchecked_return_type = "Rgba")]
    pub fn color(&self, #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue) -> R<JsValue> {
        let h = handle(&entity)?;
        let s = self.r();
        let c = match h.kind {
            Kind::Atom => s.atom(h.atom()?).map(|a| s.resolve_atom_style(a).color),
            Kind::Trap => s.trap(h.trap()?).map(|t| s.resolve_trap_style(t).color),
            _ => return Err(not_for("color", &h)),
        };
        found(c.is_some(), &h)?;
        Ok(color_js(c.unwrap_or_default()))
    }

    /// Show or hide an atom, trap, shape or AOD in the authored scene.
    #[wasm_bindgen(js_name = setVisible)]
    pub fn set_visible(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape | Aod")] entity: JsValue,
        visible: bool,
    ) -> R<()> {
        let h = handle(&entity)?;
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Atom => s.set_atom_visible(h.atom()?, visible),
            Kind::Trap => s.set_trap_visible(h.trap()?, visible),
            Kind::Shape => s.set_shape_visible(h.shape()?, visible),
            Kind::Aod => s.edit_aod(h.aod()?, |a| a.visible = visible),
            _ => return Err(not_for("setVisible", &h)),
        };
        found(ok, &h)
    }

    /// Whether an atom, trap or shape is displayed at the cursor.
    pub fn visible(&self, #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue) -> R<bool> {
        let h = handle(&entity)?;
        let s = self.r();
        let v = match h.kind {
            Kind::Atom => s.atom(h.atom()?).map(|a| a.visible),
            Kind::Trap => s.trap(h.trap()?).map(|t| t.visible),
            Kind::Shape => s.shape(h.shape()?).map(|x| x.visible),
            _ => return Err(not_for("visible", &h)),
        };
        found(v.is_some(), &h)?;
        Ok(v.unwrap_or(false))
    }

    /// Override style fields of an atom, trap, AOD (its spots) or role.
    /// Fields left out keep their value; the rest of the look comes from the
    /// role, then the theme.
    ///
    /// ```js
    /// scene.setStyle(atom, { radius: 0.4, glow: 0.8, label: "q0" });
    /// ```
    #[wasm_bindgen(js_name = setStyle)]
    pub fn set_style(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Aod | Role")] target: JsValue,
        #[wasm_bindgen(unchecked_param_type = "AtomStyleOptions | TrapStyleOptions")] style: JsValue,
    ) -> R<()> {
        let h = handle(&target)?;
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Atom => {
                let o: AtomOpts = opts(&style)?;
                let id = h.atom()?;
                s.atom_mut(id).map(|a| o.apply(&mut a.style)).is_some()
            }
            Kind::Trap => {
                let o: TrapOpts = opts(&style)?;
                s.trap_mut(h.trap()?).map(|t| o.apply(&mut t.style)).is_some()
            }
            Kind::Aod => {
                let o: TrapOpts = opts(&style)?;
                s.edit_aod(h.aod()?, |a| o.apply(&mut a.style))
            }
            Kind::Role => {
                let o: AtomOpts = opts(&style)?;
                s.edit_role(h.role()?, |r| o.apply(&mut r.style))
            }
            _ => return Err(not_for("setStyle", &h)),
        };
        found(ok, &h)
    }

    /// The displayed style of an atom or trap: every field, with role and
    /// theme defaults filled in.
    #[wasm_bindgen(unchecked_return_type = "ResolvedStyle")]
    pub fn style(&self, #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue) -> R<JsValue> {
        let h = handle(&entity)?;
        let s = self.r();
        match h.kind {
            Kind::Atom => {
                let a = s.atom(h.atom()?);
                found(a.is_some(), &h)?;
                a.map_or(Ok(JsValue::NULL), |a| to_js(&s.resolve_atom_style(a)))
            }
            Kind::Trap => {
                let t = s.trap(h.trap()?);
                found(t.is_some(), &h)?;
                t.map_or(Ok(JsValue::NULL), |t| to_js(&s.resolve_trap_style(t)))
            }
            _ => Err(not_for("style", &h)),
        }
    }

    /// Label an atom, trap or waypoint; `null` removes the label. Atoms and
    /// traps take a string or `{ text, color, scale, anchor, offset }`; a
    /// waypoint takes a string, and `show: false` keeps it hidden.
    #[wasm_bindgen(js_name = setLabel)]
    pub fn set_label(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Waypoint")] entity: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Label | null")] label: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ show?: boolean }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let l = crate::convert::label(&label)?;
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Atom => s.atom_mut(h.atom()?).map(|a| a.style.label = l).is_some(),
            Kind::Trap => s.trap_mut(h.trap()?).map(|t| t.style.label = l).is_some(),
            Kind::Waypoint => {
                let show = opts::<ShowOpts>(&options)?.show;
                s.edit_waypoint(h.waypoint()?, |w| {
                    w.label = l.map(|l| l.text);
                    w.show_label = show;
                })
            }
            _ => return Err(not_for("setLabel", &h)),
        };
        found(ok, &h)
    }

    /// Whether a trap is `"static"` or `"dynamic"` (a tweezer).
    #[wasm_bindgen(js_name = trapKind, unchecked_return_type = "TrapKind")]
    pub fn trap_kind(&self, #[wasm_bindgen(unchecked_param_type = "Trap")] trap: JsValue) -> R<String> {
        let h = handle(&trap)?;
        let s = self.r();
        let t = s.trap(h.trap()?);
        found(t.is_some(), &h)?;
        Ok(t.map_or("static", |t| t.kind.name()).to_string())
    }

    // Shape styling

    /// Set a shape's fill; `null` removes it.
    #[wasm_bindgen(js_name = setFill)]
    pub fn set_fill(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Shape")] shape: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Color | null")] color: JsValue,
    ) -> R<()> {
        let h = handle(&shape)?;
        let c = if color.is_null() || color.is_undefined() { None } else { Some(crate::convert::color(&color)?) };
        found(self.s().set_shape_fill(h.shape()?, c), &h)
    }

    /// Set a shape's outline (`width` in world units, default 0.03); `null`
    /// removes it. An existing dash pattern is kept.
    #[wasm_bindgen(js_name = setStroke)]
    pub fn set_stroke(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Shape")] shape: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Color | null")] color: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ width?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&shape)?;
        let id = h.shape()?;
        let width = opts::<WidthOpts>(&options)?.width.unwrap_or(DEFAULT_STROKE_WIDTH);
        let dash = self.r().shape(id).and_then(|s| s.style.stroke).and_then(|s| s.dash);
        let stroke = if color.is_null() || color.is_undefined() {
            None
        } else {
            let mut s = Stroke::new(crate::convert::color(&color)?, width);
            s.dash = dash;
            Some(s)
        };
        found(self.s().set_shape_stroke(id, stroke), &h)
    }

    /// Set a shape's opacity, `0..1`.
    #[wasm_bindgen(js_name = setOpacity)]
    pub fn set_opacity(&self, #[wasm_bindgen(unchecked_param_type = "Shape")] shape: JsValue, opacity: f32) -> R<()> {
        let h = handle(&shape)?;
        found(self.s().set_shape_opacity(h.shape()?, opacity), &h)
    }

    /// Dash a shape's stroke: `dash` long, `gap` apart (default `dash`), in
    /// world units; `null` draws it solid. Throws if the shape has no stroke.
    #[wasm_bindgen(js_name = setDash)]
    pub fn set_dash(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Shape")] shape: JsValue,
        dash: Option<f32>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ gap?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&shape)?;
        let gap = opts::<GapOpts>(&options)?.gap;
        let mut s = self.s();
        let shp = s.shape_mut(h.shape()?);
        found(shp.is_some(), &h)?;
        let stroke = shp.and_then(|x| x.style.stroke.as_mut()).ok_or_else(|| err("setDash: the shape has no stroke"))?;
        stroke.dash = dash.map(|d| DashPattern::new(d, gap.unwrap_or(d)));
        Ok(())
    }

    /// Round a rectangle's corners with `radius` world units.
    #[wasm_bindgen(js_name = setCornerRadius)]
    pub fn set_corner_radius(&self, #[wasm_bindgen(unchecked_param_type = "Shape")] shape: JsValue, radius: f32) -> R<()> {
        let h = handle(&shape)?;
        let mut s = self.s();
        let shp = s.shape_mut(h.shape()?);
        found(shp.is_some(), &h)?;
        match shp.map(|x| &mut x.kind) {
            Some(ShapeKind::Rect { corner_radius, .. }) => {
                *corner_radius = radius;
                Ok(())
            }
            _ => Err(err("setCornerRadius: the shape is not a rectangle")),
        }
    }

    /// Set a text shape's font family (`null` for the bundled Inter) and
    /// `weight` (default 400).
    #[wasm_bindgen(js_name = setFont)]
    pub fn set_font(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Shape")] shape: JsValue,
        family: Option<String>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ weight?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&shape)?;
        let w = opts::<WeightOpts>(&options)?.weight.unwrap_or(ad::DEFAULT_FONT_WEIGHT);
        let mut s = self.s();
        let shp = s.shape_mut(h.shape()?);
        found(shp.is_some(), &h)?;
        match shp.map(|x| &mut x.kind) {
            Some(ShapeKind::Text { font, weight, .. }) => {
                *font = family;
                *weight = w;
                Ok(())
            }
            _ => Err(err("setFont: the shape is not text")),
        }
    }

    // Animating from the cursor

    /// Move an atom or trap to `(x, y)` over `duration` (default 0.3) from
    /// the cursor on. For a group, `(x, y)` is a displacement: every member
    /// moves by it together.
    #[wasm_bindgen(js_name = moveIn)]
    pub fn move_in(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Group")] entity: JsValue,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number; duration?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let o: MoveInOpts = opts(&options)?;
        let p = Vec3::new(x, y, o.z);
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Atom => s.move_atom_in(h.atom()?, p, o.duration),
            Kind::Trap => s.move_trap_in(h.trap()?, p, o.duration),
            Kind::Group => {
                let g = h.group()?;
                let exists = s.group(g).is_some();
                if exists {
                    s.move_group_in(g, p, o.duration);
                }
                exists
            }
            _ => return Err(not_for("moveIn", &h)),
        };
        found(ok, &h)
    }

    /// Animate the colour of an atom, trap or AOD from the cursor on.
    #[wasm_bindgen(js_name = animateColor)]
    pub fn animate_color(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Aod")] entity: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Color")] color: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "TransitionOptions")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let c = crate::convert::color(&color)?;
        let t = opts::<TransitionOpts>(&options)?.transition();
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Atom => s.animate_atom_color(h.atom()?, c, t),
            Kind::Trap => s.animate_trap_color(h.trap()?, c, t),
            Kind::Aod => {
                let id = h.aod()?;
                let exists = s.aod(id).is_some();
                if exists {
                    s.animate_aod_color(id, c, t);
                }
                exists
            }
            _ => return Err(not_for("animateColor", &h)),
        };
        found(ok, &h)
    }

    /// Animate an atom's opacity from the cursor on.
    #[wasm_bindgen(js_name = animateOpacity)]
    pub fn animate_opacity(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom")] atom: JsValue,
        opacity: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "TransitionOptions")] options: JsValue,
    ) -> R<()> {
        let h = handle(&atom)?;
        let t = opts::<TransitionOpts>(&options)?.transition();
        found(self.s().animate_atom_opacity(h.atom()?, opacity, t), &h)
    }

    /// Animate a trap's intensity from the cursor on.
    #[wasm_bindgen(js_name = animateIntensity)]
    pub fn animate_intensity(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Trap")] trap: JsValue,
        intensity: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "TransitionOptions")] options: JsValue,
    ) -> R<()> {
        let h = handle(&trap)?;
        let t = opts::<TransitionOpts>(&options)?.transition();
        found(self.s().animate_trap_intensity(h.trap()?, intensity, t), &h)
    }

    /// Show or hide an atom, trap or AOD at the cursor, on the timeline:
    /// seeking back before the cursor undoes it.
    #[wasm_bindgen(js_name = visibleAt)]
    pub fn visible_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Aod")] entity: JsValue,
        visible: bool,
    ) -> R<()> {
        let h = handle(&entity)?;
        let mut s = self.s();
        match h.kind {
            Kind::Atom => s.set_atom_visible_at(h.atom()?, visible),
            Kind::Trap => s.set_trap_visible_at(h.trap()?, visible),
            Kind::Aod => s.set_aod_visible_at(h.aod()?, visible),
            _ => return Err(not_for("visibleAt", &h)),
        }
        Ok(())
    }

    /// Lose an atom at the cursor: it fades out over `fade` (default 0.3)
    /// and is gone from then on.
    pub fn lose(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom")] atom: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ fade?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&atom)?;
        let o: LoseOpts = opts(&options)?;
        self.s().lose_atom_at(h.atom()?, o.fade);
        Ok(())
    }

    /// Flash a herald on these atoms at the cursor, in the theme's success or
    /// failure colour (`success`, default true), for `duration` (default 0.5).
    pub fn herald(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom[]")] atoms: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ success?: boolean; duration?: number }")]
        options: JsValue,
    ) -> R<()> {
        let ids = handles(&atoms)?.iter().map(Handle::atom).collect::<R<Vec<_>>>()?;
        let o: HeraldOpts = opts(&options)?;
        self.s().herald_at(&ids, o.success, o.duration);
        Ok(())
    }
}

impl Scene {
    fn spawn_shape(&self, shape: R<ad::Shape>, f: f32) -> R<JsValue> {
        let id = self.s().spawn_shape_at(shape?, fade(f));
        Ok(Handle::new(Kind::Shape, id, true).to_js())
    }
}
