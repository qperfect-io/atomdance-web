// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! The timeline and the cursor: appending schedules, seeking, stepping,
//! committing and reading timeline events.

use atomdance_scene as ad;
use wasm_bindgen::prelude::*;

use super::Scene;
use crate::convert::*;
use crate::sequence::Sequence;
use crate::timeline::Timeline;

#[wasm_bindgen]
impl Scene {
    /// Compile `sequence` from where the timeline ends and append it, so
    /// appended sequences chain. Appending starts no clock: `seek` (or a
    /// `Viewer`) shows the result. Throws on a compile error, such as a pinned
    /// duration too fast for its profile.
    pub fn append(&self, sequence: &Sequence) -> R<()> {
        self.s().append(&sequence.inner).map_err(err)
    }

    /// Append a hand-built timeline after the current end.
    #[wasm_bindgen(js_name = appendTimeline)]
    pub fn append_timeline(&self, timeline: &Timeline) {
        self.s().append_timeline(timeline.inner.clone());
    }

    /// Play a simulator's trajectory document (a JSON string or the parsed
    /// object): its sampled positions become motion on the timeline. Tracks
    /// that name no entity in the scene are skipped and reported.
    #[wasm_bindgen(js_name = playTrajectory, unchecked_return_type = "{ resolved: number; unresolved: number; warnings: string[] }")]
    pub fn play_trajectory(
        &self,
        #[wasm_bindgen(unchecked_param_type = "string | object")] trajectory: JsValue,
    ) -> R<JsValue> {
        let json = match trajectory.as_string() {
            Some(s) => s,
            None => js_sys::JSON::stringify(&trajectory)
                .map_err(|_| err("playTrajectory: the trajectory is not JSON"))?
                .into(),
        };
        let doc = ser_err(ad::Trajectory::from_json(&json), "invalid trajectory")?;
        let report = ser_err(self.s().play_trajectory(&doc), "playTrajectory")?;
        let o = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&o, &"resolved".into(), &(report.resolved as u32).into());
        let _ = js_sys::Reflect::set(&o, &"unresolved".into(), &(report.unresolved as u32).into());
        let warnings = list_js(report.warnings.into_iter().map(JsValue::from));
        let _ = js_sys::Reflect::set(&o, &"warnings".into(), &warnings);
        Ok(o.into())
    }

    /// The timeline events (markers, measurements) crossed by `advance` since
    /// the last call, oldest first. `seek` crosses none.
    #[wasm_bindgen(js_name = drainEvents, unchecked_return_type = "TimelineEvent[]")]
    pub fn drain_events(&self) -> JsValue {
        let events = self.s().drain_timeline_events();
        list_js(events.into_iter().map(|ev| {
            let o = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&o, &"time".into(), &ev.time.into());
            let _ = js_sys::Reflect::set(&o, &"label".into(), &ev.label.into());
            let _ = js_sys::Reflect::set(&o, &"category".into(), &ev.category.name().into());
            if let Some(t) = ev.target {
                let h = match t {
                    ad::AnyRef::Atom(ad::AtomRef::Scene(id)) => Handle::new(Kind::Atom, id, false),
                    ad::AnyRef::Atom(ad::AtomRef::Seq(id)) => Handle::new(Kind::Atom, id, true),
                    ad::AnyRef::Trap(ad::TrapRef::Scene(id)) => Handle::new(Kind::Trap, id, false),
                    ad::AnyRef::Trap(ad::TrapRef::Seq(id)) => Handle::new(Kind::Trap, id, true),
                    ad::AnyRef::Shape(ad::ShapeRef::Scene(id)) => Handle::new(Kind::Shape, id, false),
                    ad::AnyRef::Shape(ad::ShapeRef::Seq(id)) => Handle::new(Kind::Shape, id, true),
                };
                let _ = js_sys::Reflect::set(&o, &"target".into(), &h.to_js());
            }
            o.into()
        }))
    }

    /// Drop the timeline and show the authored scene again.
    #[wasm_bindgen(js_name = resetPlayback)]
    pub fn reset_playback(&self) {
        self.s().reset_playback();
    }

    /// Make the timeline's end state the new authored scene and drop the
    /// timeline.
    pub fn commit(&self) {
        self.s().commit();
    }

    /// Make the state at the cursor the new authored scene and drop the
    /// timeline: what is on screen stays.
    pub fn stop(&self) {
        self.s().stop();
    }

    /// The current time on the timeline.
    #[wasm_bindgen(getter)]
    pub fn cursor(&self) -> f32 {
        self.r().cursor()
    }

    /// Show the scene at `time`. A silent scrub: events crossed do not fire.
    pub fn seek(&self, time: f32) {
        self.s().seek(time);
    }

    /// Step the cursor forward by `dt` scene time units, firing the events it
    /// crosses (read them with `drainEvents`). For loops that keep their own
    /// clock; a `Viewer` calls this for you while playing.
    pub fn advance(&self, dt: f32) {
        self.s().advance(dt);
    }

    /// The start time of every instruction on the timeline, sorted.
    #[wasm_bindgen(getter, js_name = instructionStarts)]
    pub fn instruction_starts(&self) -> Vec<f32> {
        self.r().instruction_starts()
    }

    /// The start time of every step (a run of instructions that begin
    /// together), sorted.
    #[wasm_bindgen(getter, js_name = timelineStepStarts)]
    pub fn timeline_step_starts(&self) -> Vec<f32> {
        self.r().timeline_step_starts()
    }

    /// The first instruction start after `t` (default the cursor), or `null`.
    #[wasm_bindgen(js_name = nextInstruction)]
    pub fn next_instruction(&self, t: Option<f32>) -> Option<f32> {
        let s = self.r();
        s.next_instruction(t.unwrap_or_else(|| s.cursor()))
    }

    /// The last instruction start before `t` (default the cursor), or `null`.
    #[wasm_bindgen(js_name = prevInstruction)]
    pub fn prev_instruction(&self, t: Option<f32>) -> Option<f32> {
        let s = self.r();
        s.prev_instruction(t.unwrap_or_else(|| s.cursor()))
    }

    /// Whether the scene has a timeline.
    #[wasm_bindgen(getter, js_name = hasTimeline)]
    pub fn has_timeline(&self) -> bool {
        self.r().has_timeline()
    }

    /// The cursor as a fraction of the timeline, `0..1`.
    #[wasm_bindgen(getter, js_name = timelineProgress)]
    pub fn timeline_progress(&self) -> f32 {
        self.r().timeline_progress()
    }

    /// The timeline's end time.
    #[wasm_bindgen(getter, js_name = timelineDuration)]
    pub fn timeline_duration(&self) -> f32 {
        self.r().timeline_duration()
    }

    /// Whether the cursor is before the end of the timeline.
    #[wasm_bindgen(getter, js_name = isAnimating)]
    pub fn is_animating(&self) -> bool {
        self.r().is_animating()
    }
}
