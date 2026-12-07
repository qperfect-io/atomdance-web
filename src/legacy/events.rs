// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! Mouse / wheel entry points for the [`JsScene`].
//!
//! The browser-side code is responsible for attaching the DOM event
//! listeners and translating `clientX`/`clientY` to canvas-local
//! coordinates before calling in:
//!
//! ```js
//! canvas.addEventListener("mousedown", e => {
//!     const r = canvas.getBoundingClientRect();
//!     scene.handleMouseDown(e.clientX - r.left, e.clientY - r.top, e.button);
//! });
//! canvas.addEventListener("wheel", e => {
//!     e.preventDefault();
//!     scene.handleWheel(e.deltaY);
//! }, { passive: false });
//! ```

use wasm_bindgen::prelude::*;
use super::JsScene;

#[wasm_bindgen]
impl JsScene {
    /// Forward a `mousedown` event.  Only the primary button (`0`) is
    /// interpreted; others are ignored.
    #[wasm_bindgen(js_name = handleMouseDown)]
    pub fn handle_mouse_down(&mut self, canvas_x: f32, canvas_y: f32, button: u32) {
        if button == 0 {
            self.drag_state.dragging = true;
            self.drag_state.press_pos = Some((canvas_x, canvas_y));
            self.drag_state.last_cursor = Some((canvas_x, canvas_y));
        }
    }

    /// Forward a `mouseup` event.  A release whose cursor is within
    /// a few pixels of the press counts as a click and dispatches the
    /// `"entityClick"` / `"backgroundClick"` event.
    #[wasm_bindgen(js_name = handleMouseUp)]
    pub fn handle_mouse_up(&mut self, canvas_x: f32, canvas_y: f32, button: u32) {
        if button == 0 {
            self.drag_state.dragging = false;
            if let Some((px, py)) = self.drag_state.press_pos {
                let dx = (canvas_x - px).abs();
                let dy = (canvas_y - py).abs();
                if dx < CLICK_SLOP && dy < CLICK_SLOP {
                    self.handle_click(canvas_x, canvas_y);
                }
            }
            self.drag_state.press_pos = None;
        }
    }

    /// Forward a `mousemove` event — drags pan the camera, free moves
    /// drive hover events.
    #[wasm_bindgen(js_name = handleMouseMove)]
    pub fn handle_mouse_move(&mut self, canvas_x: f32, canvas_y: f32) {
        let prev = self.drag_state.last_cursor;
        self.drag_state.last_cursor = Some((canvas_x, canvas_y));

        if self.drag_state.dragging {
            if let Some((px, py)) = prev {
                let dx = canvas_x - px;
                let dy = canvas_y - py;
                self.handle_pan(dx, dy);
            }
        } else {
            self.handle_hover(canvas_x, canvas_y);
        }
    }

    /// Forward a `wheel` event — scrolling zooms the orthographic
    /// camera.
    #[wasm_bindgen(js_name = handleWheel)]
    pub fn handle_wheel(&mut self, delta_y: f32) {
        let scroll = delta_y / 60.0;
        self.handle_zoom(scroll);
    }
}

// Maximum cursor travel (canvas pixels) between press and release that
// still counts as a click.  Chosen to match a typical OS drag
// threshold so that small hand tremors don't cancel clicks.
const CLICK_SLOP: f32 = 5.0;
