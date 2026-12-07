// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! [`Sequence`]: a list of instructions that compiles into a timeline.

use atomdance_scene as ad;
use ad::{AnyRef, EventCategory, Instruction};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::convert::*;
use crate::scene::Scene;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct MoveOpts {
    z: f32,
    profile: Option<ProfileArg>,
}

impl MoveOpts {
    fn profile(&self) -> R<Option<ad::Profile>> {
        self.profile.as_ref().map(ProfileArg::profile).transpose()
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ProfileOpts {
    profile: Option<ProfileArg>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct ZOpts {
    z: f32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct TurnOnOpts {
    z: f32,
    duration: f32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct DurationOpts {
    duration: f32,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct CameraOpts {
    duration: f32,
    easing: Option<E<ad::Easing>>,
}

impl CameraOpts {
    fn parts(&self) -> (Option<f32>, ad::Easing) {
        (fade(self.duration), self.easing.map_or(ad::Easing::CubicInOut, |e| e.0))
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct FadeOpts {
    fade: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct TolOpts {
    tol: f32,
}

impl Default for TolOpts {
    fn default() -> Self {
        TolOpts { tol: 0.5 }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct MarkOpts {
    category: Option<E<EventCategory>>,
    target: Option<Handle>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct FireOpts {
    zone: Option<Handle>,
    duration: f32,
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
struct CurveOpts {
    curve: Option<String>,
    coeffs: Option<Vec<f32>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct JsonOpts {
    pretty: bool,
}

fn any_refs(v: &JsValue, method: &str) -> R<Vec<AnyRef>> {
    if v.is_undefined() || v.is_null() {
        return Ok(Vec::new());
    }
    handles(v)?.iter().map(|h| h.any_ref(method)).collect()
}

/// A list of timeline instructions: moves, pickups, AOD sweeps, gate fires,
/// spawns, markers. Instructions on one entity run one after another; each
/// entity has its own clock, and `barrier` and `wait` line them up.
///
/// A sequence is compiled against a scene when appended: `scene.append(seq)`
/// compiles it from where the timeline ends, so appended sequences chain.
///
/// ```js
/// const seq = new Sequence(5);           // default peak speed: 5 units/s
/// seq.moveTo(tweezer, 3, 0);             // go to (3, 0)
/// seq.pickup(tweezer);                   // grab the atom under it
/// seq.move(tweezer, 0, 2);               // carry it 2 units up
/// seq.release(tweezer);
/// scene.append(seq);
/// ```
#[wasm_bindgen]
pub struct Sequence {
    pub(crate) inner: ad::Sequence,
}

#[wasm_bindgen]
impl Sequence {
    /// An empty sequence whose moves default to a constant-jerk profile with
    /// peak speed `maxVelocity` (default 5 units per time unit).
    #[wasm_bindgen(constructor)]
    pub fn new(max_velocity: Option<f32>) -> Sequence {
        Sequence { inner: ad::Sequence::new(max_velocity.unwrap_or(5.0)) }
    }

    /// The sequence as JSON (compact unless `pretty: true`).
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self, #[wasm_bindgen(unchecked_optional_param_type = "{ pretty?: boolean }")] options: JsValue) -> R<String> {
        let r = if opts::<JsonOpts>(&options)?.pretty { self.inner.to_json_pretty() } else { self.inner.to_json() };
        ser_err(r, "serialize sequence")
    }

    /// Read a sequence from JSON.
    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(s: &str) -> R<Sequence> {
        ser_err(ad::Sequence::from_json(s), "invalid sequence JSON").map(|inner| Sequence { inner })
    }

    /// The sequence in the compact binary postcard format.
    #[wasm_bindgen(js_name = toPostcard)]
    pub fn to_postcard(&self) -> R<Vec<u8>> {
        ser_err(self.inner.to_postcard(), "encode sequence")
    }

    /// Read a sequence from postcard bytes.
    #[wasm_bindgen(js_name = fromPostcard)]
    pub fn from_postcard(bytes: &[u8]) -> R<Sequence> {
        ser_err(ad::Sequence::from_postcard(bytes), "invalid sequence").map(|inner| Sequence { inner })
    }

    /// The default profile for moves given none.
    #[wasm_bindgen(js_name = setDefaultProfile)]
    pub fn set_default_profile(&mut self, #[wasm_bindgen(unchecked_param_type = "Profile")] profile: JsValue) -> R<()> {
        let p = crate::convert::profile(&profile)?.ok_or_else(|| err("setDefaultProfile: a profile is required"))?;
        self.inner.set_default_profile(p);
        Ok(())
    }

    /// How long the sequence runs when appended to `scene` now. Throws on a
    /// compile error.
    pub fn duration(&self, scene: &Scene) -> R<f32> {
        self.inner.duration(&scene.r()).map_err(err)
    }

    // Carrying

    /// Bind an atom to a tweezer: the atom rides along with the tweezer's
    /// moves until `unbind` or `release`.
    pub fn bind(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom")] atom: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Trap")] tweezer: JsValue,
    ) -> R<()> {
        self.inner.bind(handle(&atom)?.atom_ref()?, handle(&tweezer)?.trap_ref()?);
        Ok(())
    }

    /// Unbind an atom from whatever carries it.
    pub fn unbind(&mut self, #[wasm_bindgen(unchecked_param_type = "Atom")] atom: JsValue) -> R<()> {
        self.inner.unbind(handle(&atom)?.atom_ref()?);
        Ok(())
    }

    /// Have a tweezer pick up the atom within `tol` (default 0.5) of it when
    /// the instruction plays.
    pub fn pickup(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Trap")] tweezer: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ tol?: number }")] options: JsValue,
    ) -> R<()> {
        self.inner.pickup(handle(&tweezer)?.trap_ref()?, opts::<TolOpts>(&options)?.tol);
        Ok(())
    }

    /// Have a tweezer let go of the atoms it carries.
    pub fn release(&mut self, #[wasm_bindgen(unchecked_param_type = "Trap")] tweezer: JsValue) -> R<()> {
        self.inner.release(handle(&tweezer)?.trap_ref()?);
        Ok(())
    }

    /// Bind an atom to the AOD spot at tone indices `(xi, yi)`.
    #[wasm_bindgen(js_name = bindTone)]
    pub fn bind_tone(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom")] atom: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue,
        xi: usize,
        yi: usize,
    ) -> R<()> {
        self.inner.bind_tone(handle(&atom)?.atom_ref()?, handle(&aod)?.aod()?, xi, yi);
        Ok(())
    }

    /// Have every AOD spot pick up the atom within `tol` (default 0.5) of it.
    #[wasm_bindgen(js_name = aodPickup)]
    pub fn aod_pickup(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ tol?: number }")] options: JsValue,
    ) -> R<()> {
        self.inner.aod_pickup(handle(&aod)?.aod()?, opts::<TolOpts>(&options)?.tol);
        Ok(())
    }

    /// Have an AOD let go of the atoms it carries.
    #[wasm_bindgen(js_name = aodRelease)]
    pub fn aod_release(&mut self, #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue) -> R<()> {
        self.inner.aod_release(handle(&aod)?.aod()?);
        Ok(())
    }

    // Moves

    /// Move an atom or trap by `(dx, dy)`, relative to where it is at this
    /// point of the sequence. A tweezer carries its atoms along. `move(tw, 0,
    /// 0)` does not move anything; to go to a position use `moveTo`.
    /// `profile` overrides the sequence's default.
    #[wasm_bindgen(js_name = move)]
    pub fn move_by(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue,
        dx: f32,
        dy: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number; profile?: Profile }")] options: JsValue,
    ) -> R<()> {
        let o: MoveOpts = opts(&options)?;
        self.relative(&entity, Vec3::new(dx, dy, o.z), o.profile()?, "move")
    }

    /// Move an atom or trap by `dx` along x; see `move`.
    #[wasm_bindgen(js_name = moveX)]
    pub fn move_x(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue,
        dx: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ profile?: Profile }")] options: JsValue,
    ) -> R<()> {
        let o: ProfileOpts = opts(&options)?;
        let p = o.profile.as_ref().map(ProfileArg::profile).transpose()?;
        self.relative(&entity, Vec3::new(dx, 0.0, 0.0), p, "moveX")
    }

    /// Move an atom or trap by `dy` along y; see `move`.
    #[wasm_bindgen(js_name = moveY)]
    pub fn move_y(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue,
        dy: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ profile?: Profile }")] options: JsValue,
    ) -> R<()> {
        let o: ProfileOpts = opts(&options)?;
        let p = o.profile.as_ref().map(ProfileArg::profile).transpose()?;
        self.relative(&entity, Vec3::new(0.0, dy, 0.0), p, "moveY")
    }

    /// Move an atom or trap to the position `(x, y)`: the sequence works out
    /// the displacement from where the entity is at this point, so it
    /// animates like `move`. A tweezer carries its atoms along.
    ///
    /// An atom whose position is only known during playback (bound to an AOD
    /// tone, or after a `pickup` earlier in the sequence) cannot be moved
    /// this way: `scene.append` throws. Use `move` for those.
    #[wasm_bindgen(js_name = moveTo)]
    pub fn move_to(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number; profile?: Profile }")] options: JsValue,
    ) -> R<()> {
        let o: MoveOpts = opts(&options)?;
        let h = handle(&entity)?;
        let to = Vec3::new(x, y, o.z);
        let p = o.profile()?;
        match h.kind {
            Kind::Atom => self.inner.move_atom_to(h.atom_ref()?, to, p),
            Kind::Trap => self.inner.move_tweezer_to(h.trap_ref()?, to, p),
            _ => return Err(not_for("moveTo", &h)),
        };
        Ok(())
    }

    /// Move an atom or trap through `waypoints` in one velocity-continuous
    /// motion: it comes to rest only at the last one.
    #[wasm_bindgen(js_name = movePath)]
    pub fn move_path(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] waypoints: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ profile?: Profile }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let pts = points(&waypoints, "waypoints")?;
        let o: ProfileOpts = opts(&options)?;
        let p = o.profile.as_ref().map(ProfileArg::profile).transpose()?;
        let s = &mut self.inner;
        match (h.kind, p) {
            (Kind::Atom, None) => s.move_atom_path(h.atom_ref()?, pts),
            (Kind::Atom, Some(p)) => s.move_atom_path_limited(h.atom_ref()?, pts, p),
            (Kind::Trap, None) => s.move_tweezer_path(h.trap_ref()?, pts),
            (Kind::Trap, Some(p)) => s.move_tweezer_path_limited(h.trap_ref()?, pts, p),
            _ => return Err(not_for("movePath", &h)),
        };
        Ok(())
    }

    /// Put an atom or trap at `(x, y)` instantly. A tweezer takes its atoms
    /// along. `moveTo` is the animated version.
    pub fn teleport(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let at = Vec3::new(x, y, opts::<ZOpts>(&options)?.z);
        match h.kind {
            Kind::Atom => self.inner.place_atom(h.atom_ref()?, at),
            Kind::Trap => self.inner.teleport_tweezer(h.trap_ref()?, at),
            _ => return Err(not_for("teleport", &h)),
        };
        Ok(())
    }

    // Power

    /// Turn a tweezer or an AOD on; `duration` fades it in. A tweezer jumps
    /// to `(x, y)` and becomes active; an AOD takes the tone offsets
    /// `(xTones, yTones)` (on an AOD that is already on, this resets them).
    ///
    /// ```js
    /// seq.turnOn(tweezer, 2, 0, { duration: 0.1 });
    /// seq.turnOn(aod, [0, 1, 2], [0]);
    /// ```
    #[wasm_bindgen(js_name = turnOn)]
    pub fn turn_on(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Trap | Aod")] entity: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | number[]")] a: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | number[]")] b: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ z?: number; duration?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let o: TurnOnOpts = opts(&options)?;
        match h.kind {
            Kind::Trap => {
                let (x, y): (f32, f32) = (arg(&a, "x")?, arg(&b, "y")?);
                self.inner.tweezer_on(h.trap_ref()?, Vec3::new(x, y, o.z), o.duration);
            }
            Kind::Aod => {
                let (xs, ys): (Vec<f32>, Vec<f32>) = (arg(&a, "x tones")?, arg(&b, "y tones")?);
                self.inner.aod_turn_on_in(h.aod()?, xs, ys, o.duration);
            }
            _ => return Err(not_for("turnOn", &h)),
        }
        Ok(())
    }

    /// Turn a tweezer or an AOD off; `duration` fades it out.
    #[wasm_bindgen(js_name = turnOff)]
    pub fn turn_off(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Trap | Aod")] entity: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let d = opts::<DurationOpts>(&options)?.duration;
        match h.kind {
            Kind::Trap => self.inner.tweezer_off(h.trap_ref()?, d),
            Kind::Aod => self.inner.aod_turn_off_in(h.aod()?, d),
            _ => return Err(not_for("turnOff", &h)),
        };
        Ok(())
    }

    // AOD sweeps

    /// Shift every x tone of an AOD by its entry in `deltas` over `duration`,
    /// carrying the atoms it holds. `curve` shapes the motion (default
    /// `"constantJerk"`).
    #[wasm_bindgen(js_name = sweepX)]
    pub fn sweep_x(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue,
        deltas: Vec<f32>,
        duration: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ curve?: Curve; coeffs?: number[] }")] options: JsValue,
    ) -> R<()> {
        let o: CurveOpts = opts(&options)?;
        let c = curve(o.curve.as_deref(), o.coeffs)?;
        self.inner.aod_sweep_x_with_profile(handle(&aod)?.aod()?, deltas, duration, c);
        Ok(())
    }

    /// Shift every y tone of an AOD; see `sweepX`.
    #[wasm_bindgen(js_name = sweepY)]
    pub fn sweep_y(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue,
        deltas: Vec<f32>,
        duration: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ curve?: Curve; coeffs?: number[] }")] options: JsValue,
    ) -> R<()> {
        let o: CurveOpts = opts(&options)?;
        let c = curve(o.curve.as_deref(), o.coeffs)?;
        self.inner.aod_sweep_y_with_profile(handle(&aod)?.aod()?, deltas, duration, c);
        Ok(())
    }

    /// Shift the x tones by `dx` and the y tones by `dy` together (a
    /// diagonal sweep); see `sweepX`.
    pub fn sweep(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Aod")] aod: JsValue,
        dx: Vec<f32>,
        dy: Vec<f32>,
        duration: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ curve?: Curve; coeffs?: number[] }")] options: JsValue,
    ) -> R<()> {
        let o: CurveOpts = opts(&options)?;
        let c = curve(o.curve.as_deref(), o.coeffs)?;
        self.inner.aod_sweep_with_profile(handle(&aod)?.aod()?, dx, dy, duration, c);
        Ok(())
    }

    // Synchronisation

    /// Line entities up. `barrier()` makes every entity wait for the slowest.
    /// `barrier([a, b])` syncs only `a` and `b`. `barrier([a, b], [c])`
    /// makes `a` and `b` wait until `c` gets here, while `c` does not wait.
    pub fn barrier(
        &mut self,
        #[wasm_bindgen(unchecked_optional_param_type = "(Atom | Trap | Shape)[]")] entities: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "(Atom | Trap | Shape)[]")] after: JsValue,
    ) -> R<()> {
        let waiters = any_refs(&entities, "barrier")?;
        if after.is_undefined() || after.is_null() {
            if entities.is_undefined() || entities.is_null() {
                self.inner.barrier();
            } else {
                self.inner.barrier_for(waiters);
            }
        } else {
            self.inner.barrier_after(waiters, any_refs(&after, "barrier")?);
        }
        Ok(())
    }

    /// Idle one entity for `duration`: a gap before its next instruction.
    pub fn wait(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue,
        duration: f32,
    ) -> R<()> {
        self.inner.wait(handle(&entity)?.any_ref("wait")?, duration);
        Ok(())
    }

    /// Sync every entity, then idle `duration`.
    #[wasm_bindgen(js_name = waitAll)]
    pub fn wait_all(&mut self, duration: f32) {
        self.inner.wait_all(duration);
    }

    /// Place a marker here. Playback reports it once when the cursor crosses
    /// it (`scene.drainEvents()`), for readout, logging or UI cues.
    pub fn mark(
        &mut self,
        label: &str,
        #[wasm_bindgen(unchecked_optional_param_type = "{ category?: EventCategory; target?: Atom | Trap | Shape }")]
        options: JsValue,
    ) -> R<()> {
        let o: MarkOpts = opts(&options)?;
        self.inner.instructions.push(Instruction::Marker {
            label: label.to_string(),
            target: o.target.map(|t| t.any_ref("mark")).transpose()?,
            category: Some(o.category.map_or(EventCategory::Marker, |c| c.0)),
        });
        Ok(())
    }

    // Look

    /// Change an atom's or shape's colour over `duration` (default instant).
    #[wasm_bindgen(js_name = animateColor)]
    pub fn animate_color(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Shape")] entity: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Color")] color: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let c = crate::convert::color(&color)?;
        let d = fade(opts::<DurationOpts>(&options)?.duration);
        match h.kind {
            Kind::Atom => self.inner.set_color(h.atom_ref()?, c, d),
            Kind::Shape => self.inner.set_shape_color(h.shape_ref()?, c, d),
            _ => return Err(not_for("animateColor", &h)),
        };
        Ok(())
    }

    /// Change an atom's or shape's opacity over `duration` (default instant).
    #[wasm_bindgen(js_name = animateOpacity)]
    pub fn animate_opacity(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Shape")] entity: JsValue,
        opacity: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let d = fade(opts::<DurationOpts>(&options)?.duration);
        match h.kind {
            Kind::Atom => self.inner.set_opacity(h.atom_ref()?, opacity, d),
            Kind::Shape => self.inner.set_shape_opacity(h.shape_ref()?, opacity, d),
            _ => return Err(not_for("animateOpacity", &h)),
        };
        Ok(())
    }

    /// Change a trap's intensity over `duration` (default instant).
    #[wasm_bindgen(js_name = animateIntensity)]
    pub fn animate_intensity(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Trap")] trap: JsValue,
        intensity: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number }")] options: JsValue,
    ) -> R<()> {
        let d = fade(opts::<DurationOpts>(&options)?.duration);
        self.inner.set_intensity(handle(&trap)?.trap_ref()?, intensity, d);
        Ok(())
    }

    /// Show or hide an atom, trap or shape here; `fade` ramps it in or out.
    #[wasm_bindgen(js_name = setVisibility)]
    pub fn set_visibility(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue,
        visible: bool,
        #[wasm_bindgen(unchecked_optional_param_type = "{ fade?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let f = fade(opts::<FadeOpts>(&options)?.fade);
        let s = &mut self.inner;
        match (h.kind, visible) {
            (Kind::Atom, true) => s.show_atom(h.atom_ref()?, f),
            (Kind::Atom, false) => s.hide_atom(h.atom_ref()?, f),
            (Kind::Trap, true) => s.show_trap(h.trap_ref()?, f),
            (Kind::Trap, false) => s.hide_trap(h.trap_ref()?, f),
            (Kind::Shape, true) => s.show_shape(h.shape_ref()?, f),
            (Kind::Shape, false) => s.hide_shape(h.shape_ref()?, f),
            _ => return Err(not_for("setVisibility", &h)),
        };
        Ok(())
    }

    // Lifetime

    /// Spawn an atom here: it exists from this point on, and not before.
    /// Style it in this call; `fade` ramps it in. Returns a spawned handle
    /// for later instructions of this sequence.
    ///
    /// ```js
    /// const a = seq.spawnAtom(0, 0, { color: "#f93", label: "a1", fade: 0.3 });
    /// seq.move(a, 5, 0);
    /// ```
    #[wasm_bindgen(js_name = spawnAtom, unchecked_return_type = "Atom")]
    pub fn spawn_atom(
        &mut self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "AtomStyleOptions & { z?: number; role?: Role; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: AtomOpts = opts(&options)?;
        let id = self.inner.spawn_atom(o.template(x, y)?, fade(o.fade));
        Ok(Handle::new(Kind::Atom, id, true).to_js())
    }

    /// Spawn a trap here; see `spawnAtom`.
    #[wasm_bindgen(js_name = spawnTrap, unchecked_return_type = "Trap")]
    pub fn spawn_trap(
        &mut self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "TrapStyleOptions & { z?: number; kind?: TrapKind; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: TrapOpts = opts(&options)?;
        let id = self.inner.spawn_trap(o.template(x, y), fade(o.fade));
        Ok(Handle::new(Kind::Trap, id, true).to_js())
    }

    /// Spawn a rectangle here (white outline by default).
    #[wasm_bindgen(js_name = spawnShapeRect, unchecked_return_type = "Shape")]
    pub fn spawn_shape_rect(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point")] min: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Point")] max: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { cornerRadius?: number; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(spawn_rect(&o, &min, &max)?, o.fade)
    }

    /// Spawn a circle here.
    #[wasm_bindgen(js_name = spawnShapeCircle, unchecked_return_type = "Shape")]
    pub fn spawn_shape_circle(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point")] center: JsValue,
        radius: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.circle(point(&center, "center")?, radius)?, o.fade)
    }

    /// Spawn a polygon here.
    #[wasm_bindgen(js_name = spawnShapePolygon, unchecked_return_type = "Shape")]
    pub fn spawn_shape_polygon(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] vertices: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.polygon(points(&vertices, "vertices")?)?, o.fade)
    }

    /// Spawn a polyline here.
    #[wasm_bindgen(js_name = spawnShapeLine, unchecked_return_type = "Shape")]
    pub fn spawn_shape_line(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] points: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { closed?: boolean; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.line(crate::convert::points(&points, "points")?)?, o.fade)
    }

    /// Spawn a text label here.
    #[wasm_bindgen(js_name = spawnShapeText, unchecked_return_type = "Shape")]
    pub fn spawn_shape_text(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        #[wasm_bindgen(unchecked_optional_param_type = "TextOptions & { fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.text(Vec3::new(x, y, o.z), text)?, o.fade)
    }

    /// Spawn an arrow here.
    #[wasm_bindgen(js_name = spawnShapeArrow, unchecked_return_type = "Shape")]
    pub fn spawn_shape_arrow(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point")] from: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Point")] to: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = o.arrow(point(&from, "from")?, point(&to, "to")?)?;
        self.spawn_shape(shape, o.fade)
    }

    /// Make an atom, trap or shape go away from here on, whatever its origin.
    /// A spawned one stops existing. One added with `scene.add*` is hidden
    /// instead: it stays in the scene, and seeking back before this point
    /// shows it again (`scene.remove` deletes it at all times). `fade` ramps
    /// it out first.
    pub fn despawn(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ fade?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let f = fade(opts::<FadeOpts>(&options)?.fade);
        match h.kind {
            Kind::Atom => self.inner.despawn_atom(h.atom_ref()?, f),
            Kind::Trap => self.inner.despawn_trap(h.trap_ref()?, f),
            Kind::Shape => self.inner.despawn_shape(h.shape_ref()?, f),
            _ => return Err(not_for("despawn", &h)),
        };
        Ok(())
    }

    /// Lose an atom here: it fades out over `fade` (default 0.3) and is gone.
    pub fn lose(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom")] atom: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ fade?: number }")] options: JsValue,
    ) -> R<()> {
        self.inner.lose(handle(&atom)?.atom_ref()?, opts::<LoseOpts>(&options)?.fade);
        Ok(())
    }

    /// Flash a herald on these atoms: the theme's success colour, or its
    /// failure colour with `success: false`, for `duration` (default 0.5).
    pub fn herald(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom[]")] atoms: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ success?: boolean; duration?: number }")]
        options: JsValue,
    ) -> R<()> {
        let refs = handles(&atoms)?.iter().map(Handle::atom_ref).collect::<R<Vec<_>>>()?;
        let o: HeraldOpts = opts(&options)?;
        self.inner.herald(refs, o.success, o.duration);
        Ok(())
    }

    /// Fire a gate here on groups of atoms or traps; see `scene.fireGate`.
    #[wasm_bindgen(js_name = fireGate)]
    pub fn fire_gate(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Gate")] gate: JsValue,
        #[wasm_bindgen(unchecked_param_type = "(Atom | Trap)[][]")] groups: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "{ zone?: Zone; duration?: number }")] options: JsValue,
    ) -> R<()> {
        let g = handle(&gate)?.gate()?;
        let groups = crate::scene::gate_groups(&groups)?;
        let o: FireOpts = opts(&options)?;
        match o.zone {
            Some(z) => self.inner.gate_in_zone(g, groups, z.zone()?, o.duration),
            None => self.inner.gate(g, groups, o.duration),
        };
        Ok(())
    }

    // Camera

    /// Pan the camera to `(x, y)` over `duration` (default instant).
    #[wasm_bindgen(js_name = moveCamera)]
    pub fn move_camera(
        &mut self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let (d, e) = opts::<CameraOpts>(&options)?.parts();
        self.inner.set_camera_center_eased(Vec2::new(x, y), d, e);
        Ok(())
    }

    /// Zoom the camera to `zoom` (visible height in world units).
    #[wasm_bindgen(js_name = zoomCamera)]
    pub fn zoom_camera(
        &mut self,
        zoom: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let (d, e) = opts::<CameraOpts>(&options)?.parts();
        self.inner.set_camera_zoom_eased(zoom, d, e);
        Ok(())
    }

    /// Rotate the camera to `rotation` radians.
    #[wasm_bindgen(js_name = rotateCamera)]
    pub fn rotate_camera(
        &mut self,
        rotation: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "{ duration?: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let (d, e) = opts::<CameraOpts>(&options)?.parts();
        self.inner.set_camera_rotation_eased(rotation, d, e);
        Ok(())
    }
}

impl Sequence {
    fn relative(&mut self, entity: &JsValue, delta: Vec3, p: Option<ad::Profile>, method: &str) -> R<()> {
        let h = handle(entity)?;
        let s = &mut self.inner;
        match (h.kind, p) {
            (Kind::Atom, None) => s.move_atom(h.atom_ref()?, delta),
            (Kind::Atom, Some(p)) => s.move_atom_with_profile(h.atom_ref()?, delta, p),
            (Kind::Trap, None) => s.move_tweezer(h.trap_ref()?, delta),
            (Kind::Trap, Some(p)) => s.move_tweezer_with_profile(h.trap_ref()?, delta, p),
            _ => return Err(not_for(method, &h)),
        };
        Ok(())
    }

    fn spawn_shape(&mut self, shape: ad::Shape, f: f32) -> R<JsValue> {
        let id = self.inner.spawn_shape(shape, fade(f));
        Ok(Handle::new(Kind::Shape, id, true).to_js())
    }
}

/// How long a move of `distance` takes under `profile`, without a scene.
///
/// ```js
/// moveDuration(10, { curve: "linear", velocity: 5 });   // 2
/// ```
#[wasm_bindgen(js_name = moveDuration)]
pub fn move_duration(distance: f32, #[wasm_bindgen(unchecked_param_type = "Profile")] profile: JsValue) -> R<f32> {
    let p = crate::convert::profile(&profile)?.ok_or_else(|| err("moveDuration: a profile is required"))?;
    p.trajectory(distance).map(|m| m.duration).map_err(err)
}
