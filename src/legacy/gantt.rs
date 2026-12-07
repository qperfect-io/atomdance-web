// Copyright (c) 2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! Gantt charts: a scheduler's program shown as lanes of timed operations.
//!
//! The JS shape is plain objects, mirroring the Python and Julia wrappers:
//!
//! ```js
//! scene.setGantt({ lanes: [
//!   { name: "AOD 0", ops: [{ start: 0, end: 3, title: "move", description: "row 2 → gate" }] },
//!   { name: "Rydberg", ops: [{ start: 3, end: 4, title: "CZ", fill: "#b07cff" }] },
//! ]});
//! ```
//!
//! `description`, `fill`, `stroke` and `text` may be omitted. Colours take
//! any form the other style setters do (hex, CSS name, `[r, g, b, a]`).

use atomdance_scene::{Color, Gantt, GanttLane, GanttOp, GanttStyle, HudGantt};
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;

use super::JsScene;
use super::convert::{color_to_js, js_to_color};

#[wasm_bindgen(typescript_custom_section)]
const GANTT_TS: &str = r#"
/** A colour: hex string, CSS name, or `[r, g, b, a]` in 0..1. */
export type JsGanttColor = string | number[];
/** One operation on a lane, from `start` to `end` in scene time. */
export interface JsGanttOp {
  start: number;
  end: number;
  title: string;
  /** Shown when hovering the bar. */
  description?: string;
  /** Bar colour; defaults to the lane colour (`ganttLaneColor`). */
  fill?: JsGanttColor | null;
  /** Outline colour; none by default. */
  stroke?: JsGanttColor | null;
  /** Title colour; black or white against the fill by default. */
  text?: JsGanttColor | null;
}
/** A named row of operations. */
export interface JsGanttLane {
  name: string;
  ops: JsGanttOp[];
}
/** Lanes of timed operations, drawn top to bottom. */
export interface JsGantt {
  lanes: JsGanttLane[];
}
"#;

fn get(obj: &JsValue, key: &str) -> JsValue {
    Reflect::get(obj, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

fn set(obj: &Object, key: &str, val: JsValue) {
    let _ = Reflect::set(obj, &key.into(), &val);
}

fn opt_color(v: JsValue) -> Option<Color> {
    (!v.is_null() && !v.is_undefined()).then(|| js_to_color(&v))
}

fn opt_color_to_js(c: Option<Color>) -> JsValue {
    c.map_or(JsValue::NULL, color_to_js)
}

fn num(obj: &JsValue, key: &str, lane: usize, op: usize) -> Result<f32, JsError> {
    get(obj, key)
        .as_f64()
        .map(|v| v as f32)
        .ok_or_else(|| JsError::new(&format!("gantt lane {lane} op {op}: `{key}` must be a number")))
}

pub(crate) fn gantt_from_js(val: &JsValue) -> Result<Gantt, JsError> {
    let lanes = get(val, "lanes");
    if !Array::is_array(&lanes) {
        return Err(JsError::new("gantt: expected an object with a `lanes` array"));
    }
    let mut gantt = Gantt::new();
    for (i, lane) in Array::from(&lanes).iter().enumerate() {
        let mut out = GanttLane::new(get(&lane, "name").as_string().unwrap_or_default());
        let ops = get(&lane, "ops");
        if Array::is_array(&ops) {
            for (j, op) in Array::from(&ops).iter().enumerate() {
                out.ops.push(GanttOp {
                    start: num(&op, "start", i, j)?,
                    end: num(&op, "end", i, j)?,
                    title: get(&op, "title").as_string().unwrap_or_default(),
                    description: get(&op, "description").as_string().unwrap_or_default(),
                    style: GanttStyle {
                        fill: opt_color(get(&op, "fill")),
                        stroke: opt_color(get(&op, "stroke")),
                        text: opt_color(get(&op, "text")),
                    },
                });
            }
        }
        gantt.lanes.push(out);
    }
    Ok(gantt)
}

fn gantt_to_js(gantt: &Gantt) -> JsValue {
    let lanes = Array::new();
    for lane in &gantt.lanes {
        let ops = Array::new();
        for op in &lane.ops {
            let o = Object::new();
            set(&o, "start", op.start.into());
            set(&o, "end", op.end.into());
            set(&o, "title", op.title.as_str().into());
            set(&o, "description", op.description.as_str().into());
            set(&o, "fill", opt_color_to_js(op.style.fill));
            set(&o, "stroke", opt_color_to_js(op.style.stroke));
            set(&o, "text", opt_color_to_js(op.style.text));
            ops.push(&o);
        }
        let l = Object::new();
        set(&l, "name", lane.name.as_str().into());
        set(&l, "ops", ops.into());
        lanes.push(&l);
    }
    let g = Object::new();
    set(&g, "lanes", lanes.into());
    g.into()
}

#[wasm_bindgen]
impl JsScene {
    /// The scene's Gantt chart as `{ lanes: [{ name, ops: [{ start, end,
    /// title, description, fill, stroke, text }] }] }`. Unset colours are
    /// `null`; `lanes` is empty when no chart is set.
    #[wasm_bindgen(unchecked_return_type = "JsGantt")]
    pub fn gantt(&self) -> JsValue {
        gantt_to_js(self.scene.gantt())
    }

    /// Attach a Gantt chart (see the module docs for its shape), or remove it
    /// with `null`. Times are scene time, the clock the playback cursor runs
    /// on. Throws, keeping the current chart, when an operation has a
    /// non-numeric time or `start > end`.
    #[wasm_bindgen(js_name = setGantt)]
    pub fn set_gantt(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "JsGantt | null")] gantt: JsValue,
    ) -> Result<(), JsError> {
        let gantt = if gantt.is_null() || gantt.is_undefined() {
            Gantt::default()
        } else {
            gantt_from_js(&gantt)?
        };
        self.scene.set_gantt(gantt).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Default fill of lane `lane` as `[r, g, b, a]`: the theme's zone
    /// colours in turn. Used for operations without a `fill`.
    #[wasm_bindgen(js_name = ganttLaneColor, unchecked_return_type = "number[]")]
    pub fn gantt_lane_color(&self, lane: u32) -> JsValue {
        color_to_js(self.scene.gantt_lane_color(lane as usize))
    }

    /// Show or hide the Gantt chart as a HUD strip in rendered frames and
    /// exports, along the top edge when `top`, else the bottom one.
    /// `height` is the strip height in pixels; `window` is the span of scene
    /// time shown at once (the strip scrolls with the cursor), or `undefined`
    /// to fit the whole program.
    #[wasm_bindgen(js_name = setHudGantt)]
    pub fn set_hud_gantt(&mut self, enabled: bool, top: bool, height: Option<f32>, window: Option<f32>) {
        let mut hud = self.scene.hud().clone();
        hud.gantt = enabled.then(|| {
            let base = hud.gantt.unwrap_or_default();
            HudGantt {
                top,
                height: height.unwrap_or(base.height),
                window: window.filter(|w| *w > 0.0),
            }
        });
        self.scene.set_hud(hud);
    }

    /// Label of the scene's time unit (e.g. `"µs"`), or `undefined` when the
    /// scene counts plain seconds.
    #[wasm_bindgen(js_name = timeUnit)]
    pub fn time_unit(&self) -> Option<String> {
        self.scene.time_unit().map(|(label, _)| label.to_string())
    }

    /// Name the scene's time unit: a display `label` (e.g. `"µs"`) and the
    /// `microseconds` one unit stands for. The label is shown by the HUD
    /// clock and the Gantt chart; it does not change playback speed (see
    /// [`setTimeScale`](#setTimeScale)). An empty label clears it.
    #[wasm_bindgen(js_name = setTimeUnit)]
    pub fn set_time_unit(&mut self, label: &str, microseconds: f32) {
        self.scene.set_time_unit(label, microseconds);
    }
}
