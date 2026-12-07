// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! JavaScript-facing wrapper around [`Sequence`].
//!
//! Mirrors the tweezer-centric builder API from `atomdance-scene`
//! (`pickup` → `moveTweezer` → `drop`) plus camera panning / zooming /
//! rotation, property tweens, motion profiles, and serde round-trip.
//!
//! Compile-and-play lives on [`JsScene`](super::JsScene) because
//! compilation needs the scene state.

use atomdance_scene::{AnyRef, Color, Curve, Profile, Sequence};
use glam::{Vec2, Vec3};
use wasm_bindgen::prelude::*;

use super::convert::{
    easing_from_u32, js_to_aod_id, js_to_atom_id, js_to_color_or, js_to_shape_id, js_to_trap_id,
};

/// A declarative movement / animation program that compiles to a
/// [`Timeline`](atomdance_scene::Timeline).
///
/// The primary workflow is tweezer-centric: pick up an atom, move the
/// tweezer to transport it, drop.  The atom follows automatically.
///
/// @deprecated Use `Sequence`.
#[wasm_bindgen]
pub struct JsSequence {
    pub(crate) inner: Sequence,
    // JS profile kinds carry only a curve shape, no velocity budget. A budgeted
    // `Profile` needs a peak velocity, so we reuse the one the sequence was
    // constructed with — otherwise profiled moves would run at a fixed default
    // speed and bake the wrong durations into the saved timeline.
    max_velocity: f32,
}

/// Build a budgeted [`Profile`] from a JS profile kind. `v_max` is the peak
/// velocity to apply (the curve shape only comes from `kind`/`coeffs`).
///
/// `kind`: `0 = ConstantJerk`, `1 = Linear`, `2 = StaPolynomial` (min-jerk if
/// `coeffs` is empty). Unknown kinds yield `None`.
fn profile_from(kind: u32, coeffs: &[f32], v_max: f32) -> Option<Profile> {
    match kind {
        0 => Some(Profile::constant_jerk_v(v_max)),
        1 => Some(Profile::Linear { v_max, duration: None }),
        2 => {
            if coeffs.is_empty() {
                Some(Profile::min_jerk(v_max))
            } else {
                Some(Profile::StaPolynomial { coeffs: coeffs.to_vec(), v_max, duration: None })
            }
        }
        _ => None,
    }
}

/// Recover a representative peak velocity from a deserialized sequence's
/// default profile, so profiled moves appended after a `fromJson`/`fromPostcard`
/// load reuse it. A `ConstantJerk` default carries a jerk/accel budget rather
/// than a flat velocity; in that case fall back to the constructor default
/// (this only matters if profiled moves are added to a loaded sequence — rare).
fn velocity_of(profile: &Profile) -> f32 {
    match profile {
        Profile::Linear { v_max, .. } | Profile::StaPolynomial { v_max, .. } => *v_max,
        Profile::ConstantJerk { .. } => 5.0,
    }
}

/// Build a shape-only [`Curve`] from a JS profile kind, for AOD tone sweeps
/// (which carry their own duration, so no velocity budget is needed).
/// `kind`: `0 = ConstantJerk`, `1 = Linear`, `2 = min-jerk StaPolynomial`.
fn curve_from(kind: u32) -> Curve {
    match kind {
        1 => Curve::Linear,
        2 => Curve::min_jerk(),
        _ => Curve::ConstantJerk,
    }
}

#[wasm_bindgen]
impl JsSequence {
    /// Create a new sequence.  `maxVelocity` sets the default peak
    /// velocity (world units / second) for position moves.
    #[wasm_bindgen(constructor)]
    pub fn new(max_velocity: f32) -> Self {
        super::warn_deprecated("JsSequence", "Sequence");
        Self {
            inner: Sequence::new(max_velocity),
            max_velocity,
        }
    }

    /// Override the default motion profile for all subsequent moves.
    ///
    /// `kind`: `0 = ConstantJerk` (default, smooth trapezoidal),
    /// `1 = Linear`, `2 = StaPolynomial`.  For `2`, pass the
    /// polynomial coefficients (lowest-order first) via `coeffs`; an
    /// empty array uses the built-in minimum-jerk polynomial.
    #[wasm_bindgen(js_name = setDefaultProfile)]
    pub fn set_default_profile(&mut self, kind: u32, coeffs: Vec<f32>) {
        if let Some(p) = profile_from(kind, &coeffs, self.max_velocity) {
            self.inner.set_default_profile(p);
        }
    }

    // Tweezer-centric

    /// Bind a named atom to a dynamic tweezer so it rides the tweezer's moves.
    /// (Binding is now explicit per-atom; see `release` to drop it.)
    pub fn pickup(&mut self, tweezer: f64, atom: f64) {
        self.inner.bind(js_to_atom_id(atom), js_to_trap_id(tweezer));
    }

    /// Release whatever atom the tweezer is currently holding.
    pub fn drop(&mut self, tweezer: f64) {
        self.inner.release(js_to_trap_id(tweezer));
    }

    /// Move a tweezer (and any held atom).  `velocity` ≤ 0 uses the
    /// sequence default.
    #[wasm_bindgen(js_name = moveTweezer)]
    pub fn move_tweezer(&mut self, tweezer: f64, x: f32, y: f32, velocity: f32) {
        if velocity > 0.0 {
            self.inner
                .move_tweezer_v(js_to_trap_id(tweezer), Vec3::new(x, y, 0.0), velocity);
        } else {
            self.inner
                .move_tweezer(js_to_trap_id(tweezer), Vec3::new(x, y, 0.0));
        }
    }

    /// Move a tweezer with a specific motion profile (see
    /// [`setDefaultProfile`](JsSequence::set_default_profile) for the
    /// `kind` / `coeffs` contract).
    #[wasm_bindgen(js_name = moveTweezerWithProfile)]
    pub fn move_tweezer_with_profile(
        &mut self,
        tweezer: f64,
        x: f32,
        y: f32,
        kind: u32,
        coeffs: Vec<f32>,
    ) {
        if let Some(p) = profile_from(kind, &coeffs, self.max_velocity) {
            self.inner.move_tweezer_with_profile(
                js_to_trap_id(tweezer),
                Vec3::new(x, y, 0.0),
                p,
            );
        }
    }

    /// Instantly teleport a tweezer (and any held atom).
    #[wasm_bindgen(js_name = teleportTweezer)]
    pub fn teleport_tweezer(&mut self, tweezer: f64, x: f32, y: f32) {
        self.inner
            .teleport_tweezer(js_to_trap_id(tweezer), Vec3::new(x, y, 0.0));
    }

    /// Instantly place an atom at a position (zero duration).
    #[wasm_bindgen(js_name = placeAtom)]
    pub fn place_atom(&mut self, atom: f64, x: f32, y: f32) {
        self.inner
            .place_atom(js_to_atom_id(atom), Vec3::new(x, y, 0.0));
    }

    // Direct entity control

    #[wasm_bindgen(js_name = moveAtom)]
    pub fn move_atom(&mut self, atom: f64, x: f32, y: f32, velocity: f32) {
        if velocity > 0.0 {
            self.inner
                .move_atom_v(js_to_atom_id(atom), Vec3::new(x, y, 0.0), velocity);
        } else {
            self.inner
                .move_atom(js_to_atom_id(atom), Vec3::new(x, y, 0.0));
        }
    }

    #[wasm_bindgen(js_name = moveTrap)]
    pub fn move_trap(&mut self, trap: f64, x: f32, y: f32, velocity: f32) {
        if velocity > 0.0 {
            self.inner
                .move_trap_v(js_to_trap_id(trap), Vec3::new(x, y, 0.0), velocity);
        } else {
            self.inner
                .move_trap(js_to_trap_id(trap), Vec3::new(x, y, 0.0));
        }
    }

    // Fixed-duration moves.  These pin the move to an exact `duration`
    // (seconds) and pick the peak velocity to fit, rather than deriving
    // the duration from a velocity limit.

    /// Move a tweezer (and any held atom) to `(x, y)` over exactly
    /// `duration` seconds.
    #[wasm_bindgen(js_name = moveTweezerIn)]
    pub fn move_tweezer_in(&mut self, tweezer: f64, x: f32, y: f32, duration: f32) {
        self.inner
            .move_tweezer_in(js_to_trap_id(tweezer), Vec3::new(x, y, 0.0), duration);
    }

    /// Move an atom to `(x, y)` over exactly `duration` seconds.
    #[wasm_bindgen(js_name = moveAtomIn)]
    pub fn move_atom_in(&mut self, atom: f64, x: f32, y: f32, duration: f32) {
        self.inner
            .move_atom_in(js_to_atom_id(atom), Vec3::new(x, y, 0.0), duration);
    }

    /// Move a trap to `(x, y)` over exactly `duration` seconds.
    #[wasm_bindgen(js_name = moveTrapIn)]
    pub fn move_trap_in(&mut self, trap: f64, x: f32, y: f32, duration: f32) {
        self.inner
            .move_trap_in(js_to_trap_id(trap), Vec3::new(x, y, 0.0), duration);
    }

    // Property changes.  `duration` ≤ 0 means "instant" (no tween).

    #[wasm_bindgen(js_name = setColor)]
    pub fn set_color(&mut self, atom: f64, color: JsValue, duration: f32) {
        let c = js_to_color_or(&color, Color::WHITE);
        let dur = if duration > 0.0 { Some(duration) } else { None };
        self.inner.set_color(js_to_atom_id(atom), c, dur);
    }

    #[wasm_bindgen(js_name = setOpacity)]
    pub fn set_opacity(&mut self, atom: f64, opacity: f32, duration: f32) {
        let dur = if duration > 0.0 { Some(duration) } else { None };
        self.inner.set_opacity(js_to_atom_id(atom), opacity, dur);
    }

    #[wasm_bindgen(js_name = setIntensity)]
    pub fn set_intensity(&mut self, trap: f64, intensity: f32, duration: f32) {
        let dur = if duration > 0.0 { Some(duration) } else { None };
        self.inner.set_intensity(js_to_trap_id(trap), intensity, dur);
    }

    // Camera.  Each axis (center, zoom, rotation) has an independent
    // cursor so it animates in parallel with the others.

    #[wasm_bindgen(js_name = setCameraCenter)]
    pub fn set_camera_center(&mut self, x: f32, y: f32, duration: f32, easing: u32) {
        let dur = if duration > 0.0 { Some(duration) } else { None };
        self.inner
            .set_camera_center_eased(Vec2::new(x, y), dur, easing_from_u32(easing));
    }

    #[wasm_bindgen(js_name = setCameraZoom)]
    pub fn set_camera_zoom(&mut self, zoom: f32, duration: f32, easing: u32) {
        let dur = if duration > 0.0 { Some(duration) } else { None };
        self.inner
            .set_camera_zoom_eased(zoom, dur, easing_from_u32(easing));
    }

    #[wasm_bindgen(js_name = setCameraRotation)]
    pub fn set_camera_rotation(&mut self, rotation: f32, duration: f32, easing: u32) {
        let dur = if duration > 0.0 { Some(duration) } else { None };
        self.inner
            .set_camera_rotation_eased(rotation, dur, easing_from_u32(easing));
    }

    // Synchronisation

    /// Wait for every entity cursor to reach the global maximum time.
    pub fn barrier(&mut self) {
        self.inner.barrier();
    }

    /// Hold one entity idle for `duration` seconds, leaving a gap in its
    /// lane.  `entityType`: `0 = Atom`, `1 = Trap`, `2 = Shape`.
    #[wasm_bindgen(js_name = wait)]
    pub fn wait(&mut self, entity_type: u32, id: f64, duration: f32) {
        let target: AnyRef = match entity_type {
            1 => js_to_trap_id(id).into(),
            2 => js_to_shape_id(id).into(),
            _ => js_to_atom_id(id).into(),
        };
        self.inner.wait(target, duration);
    }

    /// Timed barrier: sync every entity to the frontier, then hold them
    /// all idle for `duration` seconds.
    #[wasm_bindgen(js_name = waitAll)]
    pub fn wait_all(&mut self, duration: f32) {
        self.inner.wait_all(duration);
    }

    // First-class AOD ops — authored on the timeline like any other instruction.

    /// Turn an AOD on with explicit tone offsets. `duration > 0` fades the spots in.
    #[wasm_bindgen(js_name = aodTurnOn)]
    pub fn aod_turn_on(&mut self, aod: f64, x_tones: Vec<f32>, y_tones: Vec<f32>, duration: f32) {
        self.inner
            .aod_turn_on_in(js_to_aod_id(aod), x_tones, y_tones, duration);
    }

    /// Turn an AOD off. `duration > 0` fades the spots out.
    #[wasm_bindgen(js_name = aodTurnOff)]
    pub fn aod_turn_off(&mut self, aod: f64, duration: f32) {
        self.inner.aod_turn_off_in(js_to_aod_id(aod), duration);
    }

    /// Sweep the x-tones by per-tone `deltas` over `duration` (relative). `profile`
    /// is the motion-profile kind (`0 = constant-jerk`, `1 = linear`,
    /// `2 = min-jerk`); carried atoms inherit it.
    #[wasm_bindgen(js_name = aodSweepX)]
    pub fn aod_sweep_x(&mut self, aod: f64, deltas: Vec<f32>, duration: f32, profile: u32) {
        self.inner
            .aod_sweep_x_with_profile(js_to_aod_id(aod), deltas, duration, curve_from(profile));
    }

    /// Sweep the y-tones by per-tone `deltas` over `duration` (relative). See
    /// [`aodSweepX`](Self::aod_sweep_x) for `profile`.
    #[wasm_bindgen(js_name = aodSweepY)]
    pub fn aod_sweep_y(&mut self, aod: f64, deltas: Vec<f32>, duration: f32, profile: u32) {
        self.inner
            .aod_sweep_y_with_profile(js_to_aod_id(aod), deltas, duration, curve_from(profile));
    }

    /// Sweep the x-tones by `dx` and the y-tones by `dy` together over
    /// `duration` (relative). Both deflectors move at the same time, so a
    /// diagonal move is one straight line taking one `duration`, where
    /// [`aodSweepX`](Self::aod_sweep_x) then [`aodSweepY`](Self::aod_sweep_y)
    /// would trace an L taking two. Pass an empty array to keep an axis still.
    /// See [`aodSweepX`](Self::aod_sweep_x) for `profile`.
    #[wasm_bindgen(js_name = aodSweep)]
    pub fn aod_sweep(&mut self, aod: f64, dx: Vec<f32>, dy: Vec<f32>, duration: f32, profile: u32) {
        self.inner
            .aod_sweep_with_profile(js_to_aod_id(aod), dx, dy, duration, curve_from(profile));
    }

    /// Bind a scene atom to the AOD tone crossing `(xi, yi)` so it rides the sweeps.
    ///
    /// Binding is per-atom: an atom holds one binding at a time. For a handoff
    /// (AOD→tweezer or AOD→AOD), bind the new carrier before releasing the old
    /// one — the later bind wins, so the atom rides the new carrier from that
    /// instant. Overlapping bindings are surfaced by the scene's binding-conflict
    /// diagnostics.
    #[wasm_bindgen(js_name = aodPickup)]
    pub fn aod_pickup(&mut self, aod: f64, xi: u32, yi: u32, atom: f64) {
        self.inner
            .bind_tone(js_to_atom_id(atom), js_to_aod_id(aod), xi as usize, yi as usize);
    }

    /// Release the given atom from its AOD tone binding. Binding is now keyed by
    /// atom rather than tone, so this takes the atom id (the tone coords are no
    /// longer needed).
    #[wasm_bindgen(js_name = aodDrop)]
    pub fn aod_drop(&mut self, atom: f64) {
        self.inner.unbind(js_to_atom_id(atom));
    }

    /// Number of instructions recorded so far.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> u32 {
        self.inner.instructions.len() as u32
    }

    // Serialisation

    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<String, JsError> {
        self.inner
            .to_json()
            .map_err(|e| JsError::new(&format!("serialize sequence: {e}")))
    }

    #[wasm_bindgen(js_name = toJsonPretty)]
    pub fn to_json_pretty(&self) -> Result<String, JsError> {
        self.inner
            .to_json_pretty()
            .map_err(|e| JsError::new(&format!("serialize sequence: {e}")))
    }

    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(s: &str) -> Result<JsSequence, JsError> {
        super::warn_deprecated("JsSequence", "Sequence");
        Sequence::from_json(s)
            .map(|inner| JsSequence { max_velocity: velocity_of(&inner.default_profile), inner })
            .map_err(|e| JsError::new(&format!("parse sequence JSON: {e}")))
    }

    #[wasm_bindgen(js_name = toPostcard)]
    pub fn to_postcard(&self) -> Result<Vec<u8>, JsError> {
        self.inner
            .to_postcard()
            .map_err(|e| JsError::new(&format!("encode sequence: {e}")))
    }

    #[wasm_bindgen(js_name = fromPostcard)]
    pub fn from_postcard(bytes: &[u8]) -> Result<JsSequence, JsError> {
        super::warn_deprecated("JsSequence", "Sequence");
        Sequence::from_postcard(bytes)
            .map(|inner| JsSequence { max_velocity: velocity_of(&inner.default_profile), inner })
            .map_err(|e| JsError::new(&format!("decode sequence: {e}")))
    }
}
