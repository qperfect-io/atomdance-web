// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! WebAssembly bindings for atomdance.
//!
//! [`Scene`] is the model: entities, objects, camera, theme and a timeline
//! with a cursor. It needs no canvas, so it also runs in Node. [`Viewer`]
//! draws a scene into a canvas and plays it. [`Sequence`] and [`Timeline`]
//! build schedules; [`Document`] and [`Frame`] save and load scenes.
//!
//! ```js
//! import init, { Scene, Sequence, Viewer } from "@qperfect/atomdance";
//! await init();
//! const scene = new Scene();
//! const tw = scene.addTweezer(0, 0);
//! const atom = scene.addAtom(tw);
//! const seq = new Sequence();
//! seq.pickup(tw);
//! seq.moveTo(tw, 4, 0);
//! const viewer = await Viewer.create(document.querySelector("canvas"), scene);
//! viewer.play(seq);
//! ```

mod canvas;
mod ccd;
mod convert;
mod document;
mod gantt;
mod gantt_view;
mod legacy;
mod scene;
mod sequence;
mod timeline;
mod ts;
mod viewer;

use wasm_bindgen::prelude::*;

pub use document::{Document, Frame};
pub use gantt_view::GanttView;
pub use scene::Scene;
pub use sequence::{Sequence, move_duration};
pub use timeline::Timeline;
pub use legacy::{JsDocument, JsGanttView, JsScene, JsSequence, JsSnapshot, JsZone};
pub use viewer::Viewer;

// Install the console error hook and route `log` through `console.log` when
// the module loads.
#[wasm_bindgen(start)]
pub fn _start() {
    std::panic::set_hook(Box::new(|info| {
        viewer::PANICKED.store(true, std::sync::atomic::Ordering::Relaxed);
        console_error_panic_hook::hook(info);
    }));
    let _ = console_log::init_with_level(log::Level::Info);
}
