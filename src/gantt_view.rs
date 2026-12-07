// Copyright (c) 2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! A Gantt chart drawn as HTML elements, for pages that show the chart next to
//! the canvas instead of in it (the HUD strip, `setHudGantt`, is drawn into the
//! frame). It takes the chart as data (`scene.gantt`, or any object of the
//! same shape) and the playback time, and never touches the scene:
//!
//! ```js
//! const view = new GanttView(document.getElementById("gantt"), {
//!   unit: scene.timeUnit?.[0], onSeek: (t) => viewer.seek(t),
//! });
//! view.setChart(scene.gantt, scene.timelineDuration);
//! viewer.on("frame", (t) => view.setTime(t));
//! ```
//!
//! Styling is CSS: elements carry `ad-gantt-*` classes and the layout reads
//! `--ad-gantt-*` custom properties. The built-in rules sit in a cascade layer
//! of their own, declared before any other, and use `:where()`, so every rule on
//! the page overrides them, inside a cascade layer (as Tailwind's) or not. An operation's `fill`, `stroke` and
//! `text` colours are set on its bar as `--ad-op-fill`, `--ad-op-stroke` and
//! `--ad-op-text`.

use atomdance_scene::{Color, Gantt};
use js_sys::{Function, Reflect};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, Event, KeyboardEvent, MouseEvent};

use crate::gantt::gantt_from_js;

#[wasm_bindgen(typescript_custom_section)]
const GANTT_VIEW_TS: &str = r#"
/** Options of a {@link GanttView}. */
export interface GanttViewOptions {
  /** Time unit label for the ruler and the tooltips (e.g. `"µs"`). */
  unit?: string;
  /** Called with a time when the user clicks the chart (an operation's start, or the time under the pointer), or presses Enter or Space on a focused operation (its start). */
  onSeek?: (time: number) => void;
}
"#;

const STYLE_ID: &str = "ad-gantt-style";
const STYLE: &str = r#"@layer atomdance-gantt {
:where(.ad-gantt) { --ad-gantt-row: 24px; --ad-gantt-ruler: 20px; --ad-gantt-gutter: 120px;
  --ad-gantt-op: #7aa8ff; --ad-gantt-line: color-mix(in srgb, currentColor 18%, transparent);
  display: grid; grid-template-columns: var(--ad-gantt-gutter) 1fr; font: 12px/1 system-ui, sans-serif;
  user-select: none; }
:where(.ad-gantt-names) { padding-top: var(--ad-gantt-ruler); }
:where(.ad-gantt-name) { height: var(--ad-gantt-row); line-height: calc(var(--ad-gantt-row) - 1px); padding: 0 8px;
  overflow: hidden; white-space: nowrap; text-overflow: ellipsis; border-top: 1px solid var(--ad-gantt-line);
  box-sizing: border-box; }
:where(.ad-gantt-plot) { position: relative; cursor: pointer; }
:where(.ad-gantt-ruler) { position: relative; height: var(--ad-gantt-ruler); }
:where(.ad-gantt-tick) { position: absolute; bottom: 4px; transform: translateX(-50%); opacity: .7;
  white-space: nowrap; font-size: 11px; }
:where(.ad-gantt-tick:first-child) { transform: none; }
:where(.ad-gantt-track) { position: relative; height: var(--ad-gantt-row); border-top: 1px solid var(--ad-gantt-line);
  box-sizing: border-box; }
:where(.ad-gantt-op) { position: absolute; top: 3px; bottom: 3px; min-width: 2px; box-sizing: border-box;
  background: var(--ad-op-fill, var(--ad-gantt-op)); color: var(--ad-op-text, #000);
  border: 1px solid var(--ad-op-stroke, transparent); border-radius: 3px; padding: 0 3px;
  display: flex; align-items: center; justify-content: center; overflow: hidden; white-space: nowrap;
  font-size: 11px; }
:where(.ad-gantt-op > span) { overflow: hidden; text-overflow: ellipsis; }
:where(.ad-gantt-op:focus-visible) { outline: 2px dashed currentColor; outline-offset: 1px; z-index: 1; }
:where(.ad-gantt-op.ad-gantt-active) { outline: 2px solid currentColor; outline-offset: 1px; z-index: 1; }
:where(.ad-gantt-cursor) { position: absolute; top: 0; bottom: 0; width: 0; border-left: 1.5px solid currentColor;
  pointer-events: none; z-index: 2; }
}
"#;

/// A Gantt chart as HTML elements inside a container element. See the module
/// docs for usage and styling.
#[wasm_bindgen]
pub struct GanttView {
    root: Element,
    plot: Element,
    cursor: Element,
    /// Each bar with its operation's start and end.
    ops: Vec<(f32, f32, Element)>,
    /// Whether each bar in `ops` has the `ad-gantt-active` class.
    active: Vec<bool>,
    total: f32,
    unit: String,
    _on_click: Closure<dyn FnMut(Event)>,
}

fn document() -> Result<Document, JsError> {
    web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(|| JsError::new("gantt view: no document"))
}

fn el(doc: &Document, tag: &str, class: &str) -> Result<Element, JsError> {
    let e = doc
        .create_element(tag)
        .map_err(|_| JsError::new("gantt view: cannot create an element"))?;
    e.set_class_name(class);
    Ok(e)
}

fn css(c: Color) -> String {
    format!(
        "rgba({},{},{},{})",
        (c.r * 255.0).round(),
        (c.g * 255.0).round(),
        (c.b * 255.0).round(),
        c.a
    )
}

/// A round tick step that gives about `target` ticks over `range`.
fn nice_step(range: f32, target: f32) -> f32 {
    let raw = (range / target).max(f32::MIN_POSITIVE);
    let base = 10f32.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * base)
        .find(|&s| s >= raw)
        .unwrap_or(10.0 * base)
}

fn fmt_time(t: f32, unit: &str) -> String {
    let s = format!("{:.3}", t);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if unit.is_empty() {
        s.to_string()
    } else {
        format!("{s} {unit}")
    }
}

fn pct(t: f32, total: f32) -> f32 {
    100.0 * (t / total).clamp(0.0, 1.0)
}

#[wasm_bindgen]
impl GanttView {
    /// Build an empty chart inside `container` (its children are replaced).
    #[wasm_bindgen(constructor)]
    pub fn new(
        container: Element,
        #[wasm_bindgen(unchecked_optional_param_type = "GanttViewOptions")] options: JsValue,
    ) -> Result<GanttView, JsError> {
        let doc = document()?;
        if doc.get_element_by_id(STYLE_ID).is_none() {
            let style = el(&doc, "style", "")?;
            style.set_id(STYLE_ID);
            style.set_text_content(Some(STYLE));
            // First in <head>: a cascade layer ranks by where it is first
            // declared, and the first one ranks below every later one.
            if let Some(head) = doc.query_selector("head").ok().flatten() {
                let _ = head.prepend_with_node_1(&style);
            }
        }
        let opt = |key: &str| {
            (!options.is_undefined() && !options.is_null())
                .then(|| Reflect::get(&options, &key.into()).ok())
                .flatten()
                .filter(|v| !v.is_undefined() && !v.is_null())
        };
        let unit = opt("unit").and_then(|v| v.as_string()).unwrap_or_default();
        let on_seek = opt("onSeek").and_then(|v| v.dyn_into::<Function>().ok());

        let root = el(&doc, "div", "ad-gantt")?;
        let plot = el(&doc, "div", "ad-gantt-plot")?;
        let cursor = el(&doc, "div", "ad-gantt-cursor")?;
        container.replace_children_with_node_1(&root);

        // One listener for the whole plot, for clicks and keys: a bar seeks to
        // its start (on a click, or Enter or Space while focused), anywhere
        // else to the time under the pointer.
        let plot_for_click = plot.clone();
        let on_click = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            let Some(f) = &on_seek else { return };
            let key = e.dyn_ref::<KeyboardEvent>().map(|k| k.key());
            if key.as_deref().is_some_and(|k| k != "Enter" && k != " ") {
                return;
            }
            let total: f32 = plot_for_click
                .get_attribute("data-total")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0);
            let bar = e
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .and_then(|t| t.closest(".ad-gantt-op").ok().flatten());
            let time = match bar.and_then(|b| b.get_attribute("data-start")) {
                Some(start) => start.parse().unwrap_or(0.0),
                None if key.is_some() => return,
                None => {
                    let Some(e) = e.dyn_ref::<MouseEvent>() else { return };
                    let r = plot_for_click.get_bounding_client_rect();
                    let x = (e.client_x() as f64 - r.left()) / r.width().max(1.0);
                    (x.clamp(0.0, 1.0) as f32) * total
                }
            };
            if key.is_some() {
                e.prevent_default(); // Space would scroll the page
            }
            let _ = f.call1(&JsValue::NULL, &time.into());
        });
        for ty in ["click", "keydown"] {
            plot.add_event_listener_with_callback(ty, on_click.as_ref().unchecked_ref())
                .map_err(|_| JsError::new("gantt view: cannot listen for clicks or keys"))?;
        }

        Ok(GanttView {
            root,
            plot,
            cursor,
            ops: Vec::new(),
            active: Vec::new(),
            total: 1.0,
            unit,
            _on_click: on_click,
        })
    }

    /// Show `chart` (`scene.gantt`, or `null` for none). The time axis runs
    /// from 0 to `duration`, or to the chart's last `end` when that is later or
    /// `duration` is omitted. Throws, keeping the current chart, on the same
    /// malformed input `setGantt` rejects, or when that end is not finite.
    #[wasm_bindgen(js_name = setChart)]
    pub fn set_chart(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Gantt | null")] chart: JsValue,
        duration: Option<f32>,
    ) -> Result<(), JsError> {
        let gantt = if chart.is_null() || chart.is_undefined() {
            Gantt::default()
        } else {
            gantt_from_js(&chart)?
        };
        let doc = document()?;
        let total = gantt.end().max(duration.unwrap_or(0.0)).max(1e-6);
        if !total.is_finite() {
            return Err(JsError::new("gantt view: the time axis must end at a finite time"));
        }

        let names = el(&doc, "div", "ad-gantt-names")?;
        let ruler = el(&doc, "div", "ad-gantt-ruler")?;
        self.plot.replace_children_with_node_1(&ruler);
        let step = nice_step(total, 6.0);
        let mut v = 0.0;
        while v <= total + step * 1e-3 {
            let tick = el(&doc, "span", "ad-gantt-tick")?;
            tick.set_text_content(Some(&fmt_time(v, &self.unit)));
            tick.set_attribute("style", &format!("left:{}%", pct(v, total)))
                .ok();
            let _ = ruler.append_child(&tick);
            v += step;
        }

        let mut ops = Vec::new();
        for (i, lane) in gantt.lanes.iter().enumerate() {
            let name = el(&doc, "div", &format!("ad-gantt-name ad-gantt-lane-{i}"))?;
            name.set_text_content(Some(&lane.name));
            name.set_attribute("title", &lane.name).ok();
            let _ = names.append_child(&name);

            let track = el(&doc, "div", &format!("ad-gantt-track ad-gantt-lane-{i}"))?;
            for op in &lane.ops {
                let bar = el(&doc, "div", "ad-gantt-op")?;
                let (l, r) = (pct(op.start, total), pct(op.end, total));
                let mut style = format!("left:{l}%;width:{}%;", r - l);
                if let Some(f) = op.style.fill {
                    style += &format!(
                        "--ad-op-fill:{};--ad-op-text:{};",
                        css(f),
                        css(op.style.text.unwrap_or(f.contrast_ink()))
                    );
                } else if let Some(t) = op.style.text {
                    style += &format!("--ad-op-text:{};", css(t));
                }
                if let Some(s) = op.style.stroke {
                    style += &format!("--ad-op-stroke:{};", css(s));
                }
                bar.set_attribute("style", &style).ok();
                bar.set_attribute("data-start", &op.start.to_string()).ok();
                let span = (fmt_time(op.start, &self.unit), fmt_time(op.end, &self.unit));
                let tip = [
                    op.title.as_str(),
                    op.description.as_str(),
                    &format!("{} – {}", span.0, span.1),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
                bar.set_attribute("title", &tip).ok();
                bar.set_attribute("role", "button").ok();
                bar.set_attribute("tabindex", "0").ok();
                if !op.title.is_empty() {
                    let label = el(&doc, "span", "")?;
                    label.set_text_content(Some(&op.title));
                    let _ = bar.append_child(&label);
                }
                let _ = track.append_child(&bar);
                ops.push((op.start, op.end, bar));
            }
            let _ = self.plot.append_child(&track);
        }
        let _ = self.plot.append_child(&self.cursor);
        self.plot
            .set_attribute("data-total", &total.to_string())
            .ok();
        self.root.replace_children_with_node_2(&names, &self.plot);

        self.active = vec![false; ops.len()];
        self.ops = ops;
        self.total = total;
        Ok(())
    }

    /// Move the cursor to `time` and mark the operations running then
    /// (`start <= time < end`) with the `ad-gantt-active` class. Cheap: call
    /// it every frame with `scene.cursor`; only bars whose state changes are
    /// touched.
    #[wasm_bindgen(js_name = setTime)]
    pub fn set_time(&mut self, time: f32) {
        self.cursor
            .set_attribute("style", &format!("left:{}%", pct(time, self.total)))
            .ok();
        // A linear scan over the bars; a sorted index would make it O(log n) if
        // charts grow far past 5000 ops.
        for ((start, end, bar), was) in self.ops.iter().zip(&mut self.active) {
            let now = *start <= time && time < *end;
            if now != *was {
                *was = now;
                let _ = bar.class_list().toggle_with_force("ad-gantt-active", now);
            }
        }
    }

    /// The chart's root element (class `ad-gantt`), e.g. to set CSS variables on it.
    #[wasm_bindgen(getter)]
    pub fn element(&self) -> Element {
        self.root.clone()
    }
}

// Freeing the view (explicitly, or when its JS object is garbage collected)
// detaches the click listener, whose closure is freed with it, and leaves the
// elements in place: a chart must not vanish because nothing referenced it.
// Remove them with the container.
impl Drop for GanttView {
    fn drop(&mut self) {
        for ty in ["click", "keydown"] {
            let _ = self
                .plot
                .remove_event_listener_with_callback(ty, self._on_click.as_ref().unchecked_ref());
        }
    }
}
