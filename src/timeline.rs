// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! [`Timeline`]: a schedule built segment by segment.

use atomdance_scene as ad;
use ad::{ChannelKind, EventCategory, EventSegment, Segment, SegmentKind, TrackId};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::convert::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MoveOpts {
    #[serde(default)]
    z: f32,
    start: f64,
    duration: f64,
    #[serde(default)]
    curve: Option<String>,
    #[serde(default)]
    coeffs: Option<Vec<f32>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SpanOpts {
    start: f64,
    duration: f64,
    #[serde(default)]
    easing: Option<E<ad::Easing>>,
}

impl SpanOpts {
    fn easing(&self) -> ad::Easing {
        self.easing.map_or(ad::Easing::CubicInOut, |e| e.0)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AtOpts {
    at: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DespawnOpts {
    at: f32,
    #[serde(default)]
    fade: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MarkOpts {
    at: f32,
    #[serde(default)]
    category: Option<E<EventCategory>>,
}

fn required<T: serde::de::DeserializeOwned>(v: &JsValue, method: &str) -> R<T> {
    let json = json_value(v).map_err(|e| err(format!("{method}: invalid options: {e}")))?;
    serde_json::from_value(json).map_err(|e| err(format!("{method}: invalid options: {e}")))
}

fn track(h: &Handle, method: &str) -> R<TrackId> {
    Ok(match h.kind {
        Kind::Atom => TrackId::Atom(h.atom_ref()?),
        Kind::Trap => TrackId::Trap(h.trap_ref()?),
        Kind::Shape => TrackId::Shape(h.shape_ref()?),
        _ => return Err(not_for(method, h)),
    })
}

/// A hand-built schedule. Where a `Sequence` lists instructions and works out
/// the timing, a `Timeline` places each segment at an explicit `start` for an
/// explicit `duration`. Channels (motion, colour, opacity, …) are
/// independent, but each holds one value at a time: a segment that overlaps
/// another on the same channel of the same entity throws. A gap between
/// segments is a wait.
///
/// ```js
/// const tl = new Timeline();
/// tl.move(atom, 10, 0, { start: 0, duration: 2 });
/// tl.animateColor(atom, "#f00", "#0f0", { start: 0, duration: 1 });
/// scene.appendTimeline(tl);
/// ```
#[wasm_bindgen]
pub struct Timeline {
    pub(crate) inner: ad::Timeline,
}

impl Timeline {
    fn insert(&mut self, owner: TrackId, channel: ChannelKind, seg: Segment, method: &str) -> R<()> {
        self.inner.insert(owner, channel, seg).map_err(|e| err(format!("{method}: {e}")))
    }
}

#[wasm_bindgen]
impl Timeline {
    /// An empty timeline.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Timeline {
        Timeline { inner: ad::Timeline::new() }
    }

    /// Move an atom or trap by `(dx, dy)` from `start` for `duration`. The
    /// move is relative and pins its own duration, so `curve` only shapes it
    /// (default `"constantJerk"`).
    #[wasm_bindgen(js_name = move)]
    pub fn move_by(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap")] entity: JsValue,
        dx: f32,
        dy: f32,
        #[wasm_bindgen(unchecked_param_type = "{ start: number; duration: number; z?: number; curve?: Curve; coeffs?: number[] }")]
        options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        if h.kind == Kind::Shape {
            return Err(not_for("move", &h));
        }
        let o: MoveOpts = required(&options, "move")?;
        let delta = Vec3::new(dx, dy, o.z);
        let profile = curve(o.curve.as_deref(), o.coeffs)?.to_motion_profile(delta.length(), o.duration as f32);
        let seg = Segment { start: o.start, duration: o.duration, kind: SegmentKind::Move { delta, profile } };
        self.insert(track(&h, "move")?, ChannelKind::Motion, seg, "move")
    }

    /// Fade an atom's colour from `from` to `to`.
    #[wasm_bindgen(js_name = animateColor)]
    pub fn animate_color(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom")] atom: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Color")] from: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Color")] to: JsValue,
        #[wasm_bindgen(unchecked_param_type = "{ start: number; duration: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let owner = TrackId::Atom(handle(&atom)?.atom_ref()?);
        let o: SpanOpts = required(&options, "animateColor")?;
        let kind = SegmentKind::Color { from: color(&from)?, to: color(&to)?, easing: o.easing() };
        let seg = Segment { start: o.start, duration: o.duration, kind };
        self.insert(owner, ChannelKind::Color, seg, "animateColor")
    }

    /// Fade an atom's, trap's or shape's opacity from `from` to `to`.
    #[wasm_bindgen(js_name = animateOpacity)]
    pub fn animate_opacity(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue,
        from: f32,
        to: f32,
        #[wasm_bindgen(unchecked_param_type = "{ start: number; duration: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let owner = track(&handle(&entity)?, "animateOpacity")?;
        let o: SpanOpts = required(&options, "animateOpacity")?;
        let seg = Segment { start: o.start, duration: o.duration, kind: SegmentKind::Opacity { from, to, easing: o.easing() } };
        self.insert(owner, ChannelKind::Opacity, seg, "animateOpacity")
    }

    /// Fade a trap's intensity from `from` to `to`.
    #[wasm_bindgen(js_name = animateIntensity)]
    pub fn animate_intensity(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Trap")] trap: JsValue,
        from: f32,
        to: f32,
        #[wasm_bindgen(unchecked_param_type = "{ start: number; duration: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let owner = TrackId::Trap(handle(&trap)?.trap_ref()?);
        let o: SpanOpts = required(&options, "animateIntensity")?;
        let seg = Segment { start: o.start, duration: o.duration, kind: SegmentKind::Intensity { from, to, easing: o.easing() } };
        self.insert(owner, ChannelKind::Intensity, seg, "animateIntensity")
    }

    /// Show or hide an atom, trap or shape at time `at`.
    #[wasm_bindgen(js_name = setVisibility)]
    pub fn set_visibility(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue,
        visible: bool,
        #[wasm_bindgen(unchecked_param_type = "{ at: number }")] options: JsValue,
    ) -> R<()> {
        let owner = track(&handle(&entity)?, "setVisibility")?;
        let o: AtOpts = required(&options, "setVisibility")?;
        let seg = Segment { start: o.at, duration: 0.0, kind: SegmentKind::Visibility { visible } };
        self.insert(owner, ChannelKind::Visibility, seg, "setVisibility")
    }

    /// Spawn an atom at `time` (default 0): it exists from then on. Style it
    /// here; `fade` ramps it in. Returns a spawned handle.
    #[wasm_bindgen(js_name = spawnAtom, unchecked_return_type = "Atom")]
    pub fn spawn_atom(
        &mut self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "AtomStyleOptions & { z?: number; role?: Role; time?: number; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: AtomOpts = opts(&options)?;
        let id = self.inner.spawn_atom(o.template(x, y)?, o.time, fade(o.fade));
        Ok(Handle::new(Kind::Atom, id, true).to_js())
    }

    /// Spawn a trap at `time`; see `spawnAtom`.
    #[wasm_bindgen(js_name = spawnTrap, unchecked_return_type = "Trap")]
    pub fn spawn_trap(
        &mut self,
        x: f32,
        y: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "TrapStyleOptions & { z?: number; kind?: TrapKind; time?: number; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: TrapOpts = opts(&options)?;
        let id = self.inner.spawn_trap(o.template(x, y), o.time, fade(o.fade));
        Ok(Handle::new(Kind::Trap, id, true).to_js())
    }

    /// Spawn a rectangle at `time` (white outline by default).
    #[wasm_bindgen(js_name = spawnShapeRect, unchecked_return_type = "Shape")]
    pub fn spawn_shape_rect(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point")] min: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Point")] max: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { cornerRadius?: number; time?: number; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(spawn_rect(&o, &min, &max)?, &o)
    }

    /// Spawn a circle at `time`.
    #[wasm_bindgen(js_name = spawnShapeCircle, unchecked_return_type = "Shape")]
    pub fn spawn_shape_circle(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point")] center: JsValue,
        radius: f32,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { time?: number; fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.circle(point(&center, "center")?, radius)?, &o)
    }

    /// Spawn a polygon at `time`.
    #[wasm_bindgen(js_name = spawnShapePolygon, unchecked_return_type = "Shape")]
    pub fn spawn_shape_polygon(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] vertices: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { time?: number; fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.polygon(points(&vertices, "vertices")?)?, &o)
    }

    /// Spawn a polyline at `time`.
    #[wasm_bindgen(js_name = spawnShapeLine, unchecked_return_type = "Shape")]
    pub fn spawn_shape_line(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point[]")] points: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { closed?: boolean; time?: number; fade?: number }")]
        options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.line(crate::convert::points(&points, "points")?)?, &o)
    }

    /// Spawn a text label at `time`.
    #[wasm_bindgen(js_name = spawnShapeText, unchecked_return_type = "Shape")]
    pub fn spawn_shape_text(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        #[wasm_bindgen(unchecked_optional_param_type = "TextOptions & { time?: number; fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        self.spawn_shape(o.text(Vec3::new(x, y, o.z), text)?, &o)
    }

    /// Spawn an arrow at `time`.
    #[wasm_bindgen(js_name = spawnShapeArrow, unchecked_return_type = "Shape")]
    pub fn spawn_shape_arrow(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Point")] from: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Point")] to: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "ShapeOptions & { time?: number; fade?: number }")] options: JsValue,
    ) -> R<JsValue> {
        let o: ShapeOpts = opts(&options)?;
        let shape = o.arrow(point(&from, "from")?, point(&to, "to")?)?;
        self.spawn_shape(shape, &o)
    }

    /// Make an atom, trap or shape go away at `at`: a spawned one stops
    /// existing, one the scene owns is hidden. `fade` ramps it out first.
    pub fn despawn(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue,
        #[wasm_bindgen(unchecked_param_type = "{ at: number; fade?: number }")] options: JsValue,
    ) -> R<()> {
        let h = handle(&entity)?;
        let o: DespawnOpts = required(&options, "despawn")?;
        let f = fade(o.fade);
        match h.kind {
            Kind::Atom => self.inner.despawn_atom(h.atom_ref()?, o.at, f),
            Kind::Trap => self.inner.despawn_trap(h.trap_ref()?, o.at, f),
            Kind::Shape => self.inner.despawn_shape(h.shape_ref()?, o.at, f),
            _ => return Err(not_for("despawn", &h)),
        }
        Ok(())
    }

    /// Pan the camera from `from` to `to` (`[x, y]` each).
    #[wasm_bindgen(js_name = moveCamera)]
    pub fn move_camera(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "[number, number]")] from: JsValue,
        #[wasm_bindgen(unchecked_param_type = "[number, number]")] to: JsValue,
        #[wasm_bindgen(unchecked_param_type = "{ start: number; duration: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let o: SpanOpts = required(&options, "moveCamera")?;
        let (f, t): ([f32; 2], [f32; 2]) = (arg(&from, "from")?, arg(&to, "to")?);
        let kind = SegmentKind::CameraCenter { from: Vec2::from(f), to: Vec2::from(t), easing: o.easing() };
        let seg = Segment { start: o.start, duration: o.duration, kind };
        self.insert(TrackId::Camera, ChannelKind::CameraCenter, seg, "moveCamera")
    }

    /// Zoom the camera from `from` to `to`.
    #[wasm_bindgen(js_name = zoomCamera)]
    pub fn zoom_camera(
        &mut self,
        from: f32,
        to: f32,
        #[wasm_bindgen(unchecked_param_type = "{ start: number; duration: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let o: SpanOpts = required(&options, "zoomCamera")?;
        let seg = Segment { start: o.start, duration: o.duration, kind: SegmentKind::CameraZoom { from, to, easing: o.easing() } };
        self.insert(TrackId::Camera, ChannelKind::CameraZoom, seg, "zoomCamera")
    }

    /// Rotate the camera from `from` to `to` radians.
    #[wasm_bindgen(js_name = rotateCamera)]
    pub fn rotate_camera(
        &mut self,
        from: f32,
        to: f32,
        #[wasm_bindgen(unchecked_param_type = "{ start: number; duration: number; easing?: Easing }")] options: JsValue,
    ) -> R<()> {
        let o: SpanOpts = required(&options, "rotateCamera")?;
        let seg = Segment { start: o.start, duration: o.duration, kind: SegmentKind::CameraRotation { from, to, easing: o.easing() } };
        self.insert(TrackId::Camera, ChannelKind::CameraRotation, seg, "rotateCamera")
    }

    /// Place a marker at `at`, reported by `scene.drainEvents()` when
    /// playback crosses it.
    pub fn mark(
        &mut self,
        label: &str,
        #[wasm_bindgen(unchecked_param_type = "{ at: number; category?: EventCategory }")] options: JsValue,
    ) -> R<()> {
        let o: MarkOpts = required(&options, "mark")?;
        self.inner.push_event(EventSegment {
            time: o.at,
            label: label.to_string(),
            target: None,
            category: o.category.map_or(EventCategory::Marker, |c| c.0),
        });
        Ok(())
    }

    /// The end time of the last segment.
    #[wasm_bindgen(getter, js_name = totalDuration)]
    pub fn total_duration(&self) -> f64 {
        self.inner.end()
    }

    /// The end time of the last segment of one entity.
    #[wasm_bindgen(js_name = trackDuration)]
    pub fn track_duration(&self, #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue) -> R<f64> {
        Ok(self.inner.duration_of(track(&handle(&entity)?, "trackDuration")?))
    }

    /// Number of segments of one entity that overlap `[from, to]`.
    #[wasm_bindgen(js_name = opsCount)]
    pub fn ops_count(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Atom | Trap | Shape")] entity: JsValue,
        from: f64,
        to: f64,
    ) -> R<u32> {
        let id = track(&handle(&entity)?, "opsCount")?;
        Ok(self.inner.ops_in(id, from, to).len() as u32)
    }
}

impl Timeline {
    fn spawn_shape(&mut self, shape: ad::Shape, o: &ShapeOpts) -> R<JsValue> {
        let id = self.inner.spawn_shape(shape, o.time, fade(o.fade));
        Ok(Handle::new(Kind::Shape, id, true).to_js())
    }
}
