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
//! any form the other style setters do (hex, preset name, `0xRRGGBBAA`,
//! `[r, g, b, a]`).

use atomdance_scene::{Color, Gantt, GanttLane, GanttOp, GanttStyle};
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;

use crate::convert::{color, color_js};
use crate::scene::Scene;

#[wasm_bindgen(typescript_custom_section)]
const GANTT_TS: &str = r#"
/** A colour, as {@link Color}. */
export type GanttColor = Color;
/** One operation on a lane, from `start` to `end` in scene time. */
export interface GanttOp {
  start: number;
  end: number;
  title: string;
  /** Shown when hovering the bar. */
  description?: string;
  /** Bar colour; defaults to the lane colour (`ganttLaneColor`). */
  fill?: GanttColor | null;
  /** Outline colour; none by default. */
  stroke?: GanttColor | null;
  /** Title colour; black or white against the fill by default. */
  text?: GanttColor | null;
}
/** A named row of operations. */
export interface GanttLane {
  name: string;
  ops: GanttOp[];
}
/** Lanes of timed operations, drawn top to bottom. */
export interface Gantt {
  lanes: GanttLane[];
}
"#;

fn get(obj: &JsValue, key: &str) -> JsValue {
    Reflect::get(obj, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

fn set(obj: &Object, key: &str, val: JsValue) {
    let _ = Reflect::set(obj, &key.into(), &val);
}

fn opt_color(v: JsValue) -> Result<Option<Color>, JsError> {
    if v.is_null() || v.is_undefined() { Ok(None) } else { color(&v).map(Some) }
}

fn opt_color_to_js(c: Option<Color>) -> JsValue {
    c.map_or(JsValue::NULL, color_js)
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
                        fill: opt_color(get(&op, "fill"))?,
                        stroke: opt_color(get(&op, "stroke"))?,
                        text: opt_color(get(&op, "text"))?,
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
impl Scene {
    /// The Gantt chart as `{ lanes: [{ name, ops: [{ start, end, title,
    /// description, fill, stroke, text }] }] }`. Unset colours are `null`;
    /// `lanes` is empty when no chart is set.
    #[wasm_bindgen(getter, unchecked_return_type = "Gantt")]
    pub fn gantt(&self) -> JsValue {
        gantt_to_js(self.r().gantt())
    }

    /// Attach a Gantt chart (see the `Gantt` type), or remove it with `null`.
    /// Times are scene time, the clock the cursor runs on. Throws, keeping
    /// the current chart, when an operation has a non-numeric time or
    /// `start > end`.
    #[wasm_bindgen(js_name = setGantt)]
    pub fn set_gantt(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Gantt | null")] gantt: JsValue,
    ) -> Result<(), JsError> {
        let gantt = if gantt.is_null() || gantt.is_undefined() {
            Gantt::default()
        } else {
            gantt_from_js(&gantt)?
        };
        self.s().set_gantt(gantt).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Default fill of lane `lane`: the theme's zone colours in turn. Used
    /// for operations without a `fill`.
    #[wasm_bindgen(js_name = ganttLaneColor, unchecked_return_type = "Rgba")]
    pub fn gantt_lane_color(&self, lane: u32) -> JsValue {
        color_js(self.r().gantt_lane_color(lane as usize))
    }
}
