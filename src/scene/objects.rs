// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! First-class objects: AODs, gates, roles, groups, zones, axes, scale bars,
//! grids and waypoints.

use atomdance_scene as ad;
use ad::{Color, Stroke, TrapStyle};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::{Scene, found};
use crate::convert::*;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct AodOpts {
    anchor: Option<Point>,
    color: Option<ColorArg>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct DurationOpts {
    duration: f32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ColorOpts {
    color: Option<ColorArg>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct FireOpts {
    zone: Option<Handle>,
    duration: f32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct AmplitudeOpts {
    amplitude: Option<f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct TolOpts {
    tol: f32,
}

impl Default for TolOpts {
    fn default() -> Self {
        TolOpts { tol: 0.1 }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ZoneOpts {
    name: Option<String>,
    color: Option<ColorArg>,
}

impl ZoneOpts {
    fn style(&self) -> ad::ZoneStyle {
        ad::ZoneStyle { color: self.color.map_or(Color::rgba(0.3, 0.5, 1.0, 1.0), |c| c.0), ..Default::default() }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct AxisOpts {
    kind: Option<E<ad::AxisKind>>,
    width: f32,
    height: f32,
    spacing: f32,
    relative: bool,
    color: Option<ColorArg>,
    stroke_width: Option<f32>,
    tick_length: Option<f32>,
    tick_side: Option<f32>,
    label_decimals: Option<u8>,
    layer: Option<E<ad::Layer>>,
}

impl Default for AxisOpts {
    fn default() -> Self {
        AxisOpts {
            kind: None, width: 5.0, height: 5.0, spacing: 1.0, relative: false, color: None,
            stroke_width: None, tick_length: None, tick_side: None, label_decimals: None, layer: None,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ScaleBarOpts {
    color: Option<ColorArg>,
    stroke_width: Option<f32>,
    cap_length: Option<f32>,
    label_offset: Option<f32>,
    layer: Option<E<ad::Layer>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct GridOpts {
    color: Option<ColorArg>,
    stroke_width: f32,
}

impl Default for GridOpts {
    fn default() -> Self {
        GridOpts { color: None, stroke_width: 0.02 }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct WaypointOpts {
    label: Option<String>,
    show_label: Option<bool>,
    color: Option<ColorArg>,
    radius: Option<f32>,
    shape: Option<E<ad::MarkerShape>>,
    layer: Option<E<ad::Layer>>,
}

fn obj_js(kind: Kind, key: impl slotmap::Key) -> JsValue {
    Handle::new(kind, key, false).to_js()
}

#[wasm_bindgen]
impl Scene {
    // AOD

    /// Add an AOD: a spot at each crossing of the x and y tone offsets from
    /// `anchor` (default the origin). An AOD is drawn, not a set of traps;
    /// it carries atoms through `Sequence.aodPickup` and the sweeps.
    #[wasm_bindgen(js_name = addAod, unchecked_return_type = "Aod")]
    pub fn add_aod(
        &self,
        x_tones: Vec<f32>,
        y_tones: Vec<f32>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ anchor?: Point; color?: Color }")] options: JsValue,
    ) -> R<JsValue> {
        let o: AodOpts = opts(&options)?;
        let style = TrapStyle { color: opt_color(o.color), ..TrapStyle::default() };
        let aod = ad::Aod::new(o.anchor.map_or(Vec3::ZERO, |p| p.0), x_tones, y_tones, style);
        Ok(obj_js(Kind::Aod, self.s().add_aod(aod)))
    }

    /// Switch an AOD on or off in the authored scene.
    #[wasm_bindgen(js_name = setEnabled)]
    pub fn set_enabled(&self, #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue, enabled: bool) -> R<()> {
        let h = handle(&aod)?;
        found(self.s().edit_aod(h.aod()?, |a| a.enabled = enabled), &h)
    }

    /// Set an AOD's tone offsets in the authored scene.
    #[wasm_bindgen(js_name = setTones)]
    pub fn set_tones(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue,
        x_tones: Vec<f32>,
        y_tones: Vec<f32>,
    ) -> R<()> {
        let h = handle(&aod)?;
        found(self.s().edit_aod(h.aod()?, |a| {
            a.x_tones = x_tones;
            a.y_tones = y_tones;
        }), &h)
    }

    /// Turn an AOD on at the cursor with these tones (`duration` fades it in).
    #[wasm_bindgen(js_name = turnOnAt)]
    pub fn turn_on_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue,
        x_tones: Vec<f32>,
        y_tones: Vec<f32>,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&aod)?;
        let d = opts::<DurationOpts>(&options)?.duration;
        self.s().aod_turn_on_at(h.aod()?, x_tones, y_tones, d);
        Ok(())
    }

    /// Turn an AOD off at the cursor (`duration` fades it out).
    #[wasm_bindgen(js_name = turnOffAt)]
    pub fn turn_off_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&aod)?;
        let d = opts::<DurationOpts>(&options)?.duration;
        self.s().aod_turn_off_at(h.aod()?, d);
        Ok(())
    }

    /// Draw (or stop drawing) a line along each AOD tone.
    #[wasm_bindgen(js_name = setToneLines)]
    pub fn set_tone_lines(&self, #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue, on: Option<bool>) -> R<()> {
        let h = handle(&aod)?;
        found(self.s().edit_aod(h.aod()?, |a| a.tone_lines = on.unwrap_or(true)), &h)
    }

    // Gates and roles

    /// Add a gate type, drawn as dashed outlines around the atoms or traps
    /// it acts on when fired (`color` default white).
    #[wasm_bindgen(js_name = addGate, unchecked_return_type = "Gate")]
    pub fn add_gate(
        &self,
        name: &str,
        #[wasm_bindgen(unchecked_optional_param_type = "{ color?: Color }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ColorOpts = opts(&options)?;
        let style = ad::GateStyle { color: o.color.map_or(Color::WHITE, |c| c.0), ..Default::default() };
        Ok(obj_js(Kind::Gate, self.s().add_gate(ad::Gate::styled(name, style))))
    }

    /// Fire a gate at the cursor on groups of atoms or traps: each group is
    /// outlined together. `zone` lights a zone with it; `duration` keeps it
    /// lit that long.
    ///
    /// ```js
    /// scene.fireGate(cz, [[a, b], [c, d]], { duration: 0.2 });
    /// ```
    #[wasm_bindgen(js_name = fireGate)]
    pub fn fire_gate(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Gate")] gate: JsValue,
        #[wasm_bindgen(unchecked_param_type = "(Atom | Trap)[][]")] groups: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ zone?: Zone; duration?: number }")] options: JsValue,
    ) -> R<()> {
        let g = handle(&gate)?.gate()?;
        let groups = gate_groups(&groups)?;
        let o: FireOpts = opts(&options)?;
        let zone = o.zone.map(|z| z.zone()).transpose()?;
        self.s().fire_gate_at(g, groups, zone, o.duration);
        Ok(())
    }

    /// How this gate's fires animate (overrides `setGateAnimation`).
    #[wasm_bindgen(js_name = setAnimation)]
    pub fn set_animation(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Gate")] gate: JsValue,
        #[wasm_bindgen(unchecked_param_type = "GateAnimation")] kind: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ amplitude?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&gate)?;
        let kind: ad::GateAnimation = named(&kind)?;
        let a = opts::<AmplitudeOpts>(&options)?.amplitude;
        found(self.s().edit_gate(h.gate()?, |g| {
            g.style.animation = Some(kind);
            g.style.animation_amplitude = a;
        }), &h)
    }

    /// Add a role: a named atom style. Atoms given the role (`setRole`) take
    /// its fields unless they override them.
    #[wasm_bindgen(js_name = addRole, unchecked_return_type = "Role")]
    pub fn add_role(
        &self,
        name: &str,
        #[wasm_bindgen(unchecked_optional_param_type = "AtomStyleOptions")] style: JsValue,
    ) -> R<JsValue> {
        let o: AtomOpts = opts(&style)?;
        let mut s = ad::AtomStyle::default();
        o.apply(&mut s);
        Ok(obj_js(Kind::Role, self.s().add_role(ad::Role::new(name, s))))
    }

    /// Give an atom a role (a `Role`, or `null` to clear it), or a zone its
    /// purpose (a `ZoneRole` such as `"storage"`, or `null`).
    #[wasm_bindgen(js_name = setRole)]
    pub fn set_role(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Zone")] target: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Role | ZoneRole | null")] role: JsValue,
    ) -> R<()> {
        let h = handle(&target)?;
        let none = role.is_null() || role.is_undefined();
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Atom => {
                let r = if none { None } else { Some(handle(&role)?.role()?) };
                s.set_atom_role(h.atom()?, r)
            }
            Kind::Zone => {
                let r: Option<ad::ZoneRole> = if none { None } else { Some(named(&role)?) };
                s.edit_zone(h.zone()?, |z, _| z.set_role(r)).is_some()
            }
            _ => return Err(not_for("setRole", &h)),
        };
        found(ok, &h)
    }

    /// A zone's purpose, or `null`.
    #[wasm_bindgen(unchecked_return_type = "ZoneRole | null")]
    pub fn role(&self, #[wasm_bindgen(unchecked_param_type = "Zone")] zone: JsValue) -> R<JsValue> {
        let h = handle(&zone)?;
        let s = self.r();
        let z = s.zone(h.zone()?);
        found(z.is_some(), &h)?;
        Ok(z.and_then(|z| z.role()).map_or(JsValue::NULL, |r| r.name().into()))
    }

    /// Rename a zone or gate.
    #[wasm_bindgen(js_name = setName)]
    pub fn set_name(&self, #[wasm_bindgen(unchecked_param_type = "Zone | Gate")] target: JsValue, name: &str) -> R<()> {
        let h = handle(&target)?;
        let mut s = self.s();
        let ok = match h.kind {
            Kind::Zone => s.edit_zone(h.zone()?, |z, s| z.set_name(s, name)).is_some(),
            Kind::Gate => s.edit_gate(h.gate()?, |g| g.name = name.to_string()),
            _ => return Err(not_for("setName", &h)),
        };
        found(ok, &h)
    }

    /// A zone's or gate's name (`null` for an unnamed zone).
    pub fn name(&self, #[wasm_bindgen(unchecked_param_type = "Zone | Gate")] target: JsValue) -> R<Option<String>> {
        let h = handle(&target)?;
        let s = self.r();
        let n = match h.kind {
            Kind::Zone => s.zone(h.zone()?).map(|z| z.name().map(str::to_string)),
            Kind::Gate => s.gate(h.gate()?).map(|g| Some(g.name.clone())),
            _ => return Err(not_for("name", &h)),
        };
        found(n.is_some(), &h)?;
        Ok(n.flatten())
    }

    // Groups

    /// Group atoms, tweezers or other groups so they move together. A group
    /// move rides every member along; the first member is the anchor.
    /// Throws when a member does not exist or the grouping would nest a
    /// group in itself.
    #[wasm_bindgen(js_name = createGroup, unchecked_return_type = "Group")]
    pub fn create_group(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(Atom | Trap | Group)[]")] members: JsValue,
    ) -> R<JsValue> {
        let m = handles(&members)?.iter().map(Handle::group_member).collect::<R<Vec<_>>>()?;
        let id = self.s().create_group(m).ok_or_else(|| err("createGroup: invalid members"))?;
        Ok(obj_js(Kind::Group, id))
    }

    /// Add a member to a group.
    #[wasm_bindgen(js_name = addMember)]
    pub fn add_member(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Group")] group: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Group")] member: JsValue,
    ) -> R<()> {
        let g = handle(&group)?.group()?;
        if self.s().add_to_group(g, handle(&member)?.group_member()?) {
            Ok(())
        } else {
            Err(err("addMember: no such group or member, or the member would nest the group in itself"))
        }
    }

    /// Remove a member from a group.
    #[wasm_bindgen(js_name = removeMember)]
    pub fn remove_member(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Group")] group: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Group")] member: JsValue,
    ) -> R<()> {
        let g = handle(&group)?.group()?;
        if self.s().remove_from_group(g, handle(&member)?.group_member()?) {
            Ok(())
        } else {
            Err(err("removeMember: not a member of this group"))
        }
    }

    /// Make a member the group's anchor: the point group moves are measured from.
    #[wasm_bindgen(js_name = setAnchor)]
    pub fn set_anchor(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Group")] group: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Group")] member: JsValue,
    ) -> R<()> {
        let g = handle(&group)?.group()?;
        if self.s().set_group_anchor(g, handle(&member)?.group_member()?) {
            Ok(())
        } else {
            Err(err("setAnchor: not a member of this group"))
        }
    }

    /// The displayed position of a group's anchor, as `[x, y, z]`.
    #[wasm_bindgen(js_name = anchorPosition, unchecked_return_type = "[number, number, number]")]
    pub fn anchor_position(&self, #[wasm_bindgen(unchecked_param_type = "Group")] group: JsValue) -> R<JsValue> {
        let h = handle(&group)?;
        let p = self.r().group_anchor_position(h.group()?);
        found(p.is_some(), &h)?;
        Ok(vec3_js(p.unwrap_or_default()))
    }

    /// Turn every tweezer in a group on at the cursor (`duration` fades in).
    #[wasm_bindgen(js_name = turnOn)]
    pub fn turn_on(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Group")] group: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number }")] options: JsValue,
    ) -> R<()> {
        let g = handle(&group)?.group()?;
        self.s().group_turn_on_at(g, opts::<DurationOpts>(&options)?.duration);
        Ok(())
    }

    /// Turn every tweezer in a group off at the cursor (`duration` fades out).
    #[wasm_bindgen(js_name = turnOff)]
    pub fn turn_off(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Group")] group: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number }")] options: JsValue,
    ) -> R<()> {
        let g = handle(&group)?.group()?;
        self.s().group_turn_off_at(g, opts::<DurationOpts>(&options)?.duration);
        Ok(())
    }

    /// Have each tweezer in a group pick up the atom within `tol` (default
    /// 0.1) of it, at the cursor.
    pub fn pickup(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Group")] group: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ tol?: number }")] options: JsValue,
    ) -> R<()> {
        let g = handle(&group)?.group()?;
        self.s().group_pickup_at(g, opts::<TolOpts>(&options)?.tol);
        Ok(())
    }

    // Zones

    /// Add a zone over the rectangle `min`–`max`, filled with a `cols × rows`
    /// grid of traps.
    #[wasm_bindgen(js_name = addZoneGrid, unchecked_return_type = "Zone")]
    pub fn add_zone_grid(
        &self,
        #[wasm_bindgen(unchecked_param_type = "[number, number]")] min: JsValue,
        #[wasm_bindgen(unchecked_param_type = "[number, number]")] max: JsValue,
        cols: usize,
        rows: usize,
        #[wasm_bindgen(unchecked_optional_param_type = "{ name?: string; color?: Color }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ZoneOpts = opts(&options)?;
        let (min, max) = (point(&min, "min")?, point(&max, "max")?);
        let mut s = self.s();
        let zone = ad::Zone::with_grid(
            &mut s, o.name.as_deref(), Vec2::new(min.x, min.y), Vec2::new(max.x, max.y),
            o.style(), cols, rows, TrapStyle::default(),
        );
        Ok(obj_js(Kind::Zone, s.add_zone(zone)))
    }

    /// Add a zone around existing traps.
    #[wasm_bindgen(js_name = addZoneFromTraps, unchecked_return_type = "Zone")]
    pub fn add_zone_from_traps(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Trap[]")] traps: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ name?: string; color?: Color }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ZoneOpts = opts(&options)?;
        let ids = handles(&traps)?.iter().map(Handle::trap).collect::<R<Vec<_>>>()?;
        let mut s = self.s();
        let zone = ad::Zone::from_traps(&mut s, o.name.as_deref(), &ids, o.style());
        Ok(obj_js(Kind::Zone, s.add_zone(zone)))
    }

    /// Number of traps in a zone.
    #[wasm_bindgen(js_name = zoneTrapCount)]
    pub fn zone_trap_count(&self, #[wasm_bindgen(unchecked_param_type = "Zone")] zone: JsValue) -> R<u32> {
        self.zone_info(&zone, |z| z.trap_count() as u32)
    }

    /// Number of trap columns in a grid zone.
    pub fn cols(&self, #[wasm_bindgen(unchecked_param_type = "Zone")] zone: JsValue) -> R<u32> {
        self.zone_info(&zone, |z| z.cols() as u32)
    }

    /// Number of trap rows in a grid zone.
    pub fn rows(&self, #[wasm_bindgen(unchecked_param_type = "Zone")] zone: JsValue) -> R<u32> {
        self.zone_info(&zone, |z| z.rows() as u32)
    }

    /// The atoms inside a zone at the cursor.
    #[wasm_bindgen(js_name = atomsInside, unchecked_return_type = "Atom[]")]
    pub fn atoms_inside(&self, #[wasm_bindgen(unchecked_param_type = "Zone")] zone: JsValue) -> R<JsValue> {
        let h = handle(&zone)?;
        let s = self.r();
        let z = s.zone(h.zone()?);
        found(z.is_some(), &h)?;
        Ok(list_js(z.map(|z| z.atoms_inside(&s)).unwrap_or_default().into_iter().map(atom_js)))
    }

    // Axes, scale bars, grids, waypoints

    /// Add an axis at `(x, y)`: `"horizontal"`, `"vertical"` or `"corner"`
    /// (default, both), `width × height` long with ticks every `spacing`.
    /// `relative: true` labels ticks from 0 at the origin.
    #[wasm_bindgen(js_name = addAxis, unchecked_return_type = "Axis")]
    pub fn add_axis(
        &self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "AxisOptions")] options: JsValue,
    ) -> R<JsValue> {
        let o: AxisOpts = opts(&options)?;
        let mut style = ad::AxisStyle::default();
        if let Some(c) = o.color {
            style.color = c.0;
            style.label_color = c.0;
        }
        if let Some(v) = o.stroke_width { style.stroke_width = v; }
        if let Some(v) = o.tick_length { style.tick_length = v; }
        if let Some(v) = o.tick_side { style.tick_side = v; }
        style.label_decimals = o.label_decimals;
        if let Some(l) = o.layer { style.layer = l.0; }
        let mut s = self.s();
        let axis = ad::Axis::new(
            &mut s, Vec3::new(x, y, 0.0), o.kind.map_or(ad::AxisKind::Corner, |k| k.0),
            o.width, o.height, o.spacing, o.relative, style,
        );
        Ok(obj_js(Kind::Axis, s.add_axis(axis)))
    }

    /// Change an axis's tick spacing.
    #[wasm_bindgen(js_name = setSpacing)]
    pub fn set_spacing(&self, #[wasm_bindgen(unchecked_param_type = "Axis")] axis: JsValue, spacing: f32) -> R<()> {
        let h = handle(&axis)?;
        found(self.s().edit_axis(h.axis()?, |a| a.major_spacing = spacing), &h)
    }

    /// Add a horizontal scale bar `length` long centred on `(x, y)`, labelled
    /// with its length in the scene's length unit.
    #[wasm_bindgen(js_name = addScaleBar, unchecked_return_type = "ScaleBar")]
    pub fn add_scale_bar(
        &self,
        x: f32,
        y: f32,
        length: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ color?: Color; strokeWidth?: number; capLength?: number; labelOffset?: number; layer?: Layer }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: ScaleBarOpts = opts(&options)?;
        let mut style = ad::ScaleBarStyle::default();
        if let Some(c) = o.color {
            style.color = c.0;
            style.label_color = c.0;
        }
        if let Some(v) = o.stroke_width { style.stroke_width = v; }
        if let Some(v) = o.cap_length { style.cap_length = v; }
        if let Some(v) = o.label_offset { style.label_offset = v; }
        if let Some(l) = o.layer { style.layer = l.0; }
        let mut s = self.s();
        let bar = ad::ScaleBar::new(&mut s, Vec3::new(x, y, 0.0), length, style);
        Ok(obj_js(Kind::ScaleBar, s.add_scale_bar(bar)))
    }

    /// Change a scale bar's length.
    #[wasm_bindgen(js_name = setLength)]
    pub fn set_length(&self, #[wasm_bindgen(unchecked_param_type = "ScaleBar")] bar: JsValue, length: f32) -> R<()> {
        let h = handle(&bar)?;
        found(self.s().edit_scale_bar(h.scale_bar()?, |b| b.length = length), &h)
    }

    /// Add a grid of `cols × rows` cells, `spacing` apart, from `(x, y)`.
    #[wasm_bindgen(js_name = addGrid, unchecked_return_type = "Grid")]
    pub fn add_grid(
        &self,
        x: f32,
        y: f32,
        cols: usize,
        rows: usize,
        spacing: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ color?: Color; strokeWidth?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: GridOpts = opts(&options)?;
        let color = o.color.map_or(Color::rgba(0.25, 0.25, 0.25, 0.25), |c| c.0);
        let mut s = self.s();
        let grid = ad::Grid::new(&mut s, Vec3::new(x, y, 0.0), cols, rows, spacing, Stroke::new(color, o.stroke_width));
        Ok(obj_js(Kind::Grid, s.add_grid(grid)))
    }

    /// Add a waypoint marker at `(x, y)`, optionally labelled.
    #[wasm_bindgen(js_name = addWaypoint, unchecked_return_type = "Waypoint")]
    pub fn add_waypoint(
        &self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ label?: string; showLabel?: boolean; color?: Color; radius?: number; shape?: MarkerShape; layer?: Layer }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: WaypointOpts = opts(&options)?;
        let mut s = self.s();
        let w = ad::Waypoint::new(&mut s, Vec3::new(x, y, 0.0), o.label.clone());
        let id = s.add_waypoint(w);
        s.edit_waypoint(id, |w| {
            w.show_label = o.show_label.unwrap_or(o.label.is_some());
            if let Some(c) = o.color {
                w.style.color = c.0;
                w.style.label_color = c.0;
            }
            if let Some(r) = o.radius { w.style.radius = r; }
            if let Some(m) = o.shape { w.style.shape = m.0; }
            if let Some(l) = o.layer { w.style.layer = l.0; }
        });
        Ok(obj_js(Kind::Waypoint, id))
    }

    /// Change a waypoint marker's radius.
    #[wasm_bindgen(js_name = setRadius)]
    pub fn set_radius(&self, #[wasm_bindgen(unchecked_param_type = "Waypoint")] waypoint: JsValue, radius: f32) -> R<()> {
        let h = handle(&waypoint)?;
        found(self.s().edit_waypoint(h.waypoint()?, |w| w.style.radius = radius), &h)
    }

    /// Change a waypoint marker's shape.
    #[wasm_bindgen(js_name = setShape)]
    pub fn set_shape(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Waypoint")] waypoint: JsValue,
        #[wasm_bindgen(unchecked_param_type = "MarkerShape")] shape: JsValue,
    ) -> R<()> {
        let h = handle(&waypoint)?;
        let m: ad::MarkerShape = named(&shape)?;
        found(self.s().edit_waypoint(h.waypoint()?, |w| w.style.shape = m), &h)
    }
}

impl Scene {
    fn zone_info<T>(&self, zone: &JsValue, f: impl FnOnce(&ad::Zone) -> T) -> R<T> {
        let h = handle(zone)?;
        let s = self.r();
        let z = s.zone(h.zone()?);
        found(z.is_some(), &h)?;
        z.map(f).ok_or_else(|| err("no such zone"))
    }
}

/// `[[a, b], [c]]` of atom or trap handles.
pub(crate) fn gate_groups(v: &JsValue) -> R<Vec<Vec<ad::GateTarget>>> {
    let groups: Vec<Vec<Handle>> = arg(v, "gate groups")?;
    groups
        .iter()
        .map(|g| g.iter().map(Handle::gate_target).collect())
        .collect()
}
