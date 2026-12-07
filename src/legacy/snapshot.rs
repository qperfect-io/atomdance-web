// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! JavaScript-facing wrapper around [`Frame`].
//!
//! `JsSnapshot` owns a full scene-state frame and exposes the
//! JSON / postcard round-trip supported by `atomdance-scene`'s `serde`
//! feature, so browser code can persist scenes to IndexedDB, a
//! remote backend, or download them as `.adm.json`.

use atomdance_scene::Frame;
use wasm_bindgen::prelude::*;

/// A point-in-time copy of a [`JsScene`](super::JsScene).
///
/// Take one with `scene.snapshot()` and re-apply it later with
/// `scene.restore(snap)` — useful for undo/redo, A/B comparisons, or
/// storing a scene for reproduction.
///
/// @deprecated Use `Frame`.
#[wasm_bindgen]
pub struct JsSnapshot {
    pub(crate) inner: Frame,
}

impl JsSnapshot {
    pub(crate) fn new(inner: Frame) -> Self {
        Self { inner }
    }
}

#[wasm_bindgen]
impl JsSnapshot {
    /// Serialise to a JSON string.  Pair with
    /// [`JsSnapshot::fromJson`](JsSnapshot::from_json) for round-trip.
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<String, JsError> {
        self.inner
            .to_json()
            .map_err(|e| JsError::new(&format!("serialize snapshot: {e}")))
    }

    /// Pretty-printed variant of [`JsSnapshot::to_json`].
    #[wasm_bindgen(js_name = toJsonPretty)]
    pub fn to_json_pretty(&self) -> Result<String, JsError> {
        self.inner
            .to_json_pretty()
            .map_err(|e| JsError::new(&format!("serialize snapshot: {e}")))
    }

    /// Deserialise a snapshot from a JSON string produced by
    /// [`JsSnapshot::to_json`].
    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(s: &str) -> Result<JsSnapshot, JsError> {
        super::warn_deprecated("JsSnapshot", "Frame");
        Frame::from_json(s)
            .map(JsSnapshot::new)
            .map_err(|e| JsError::new(&format!("parse snapshot JSON: {e}")))
    }

    /// Serialise to a compact postcard buffer. Intended for
    /// Rust-to-Rust persistence — cross-language consumers should use
    /// JSON instead.
    #[wasm_bindgen(js_name = toPostcard)]
    pub fn to_postcard(&self) -> Result<Vec<u8>, JsError> {
        self.inner
            .to_postcard()
            .map_err(|e| JsError::new(&format!("encode snapshot: {e}")))
    }

    /// Deserialise a snapshot from a postcard buffer.
    #[wasm_bindgen(js_name = fromPostcard)]
    pub fn from_postcard(bytes: &[u8]) -> Result<JsSnapshot, JsError> {
        super::warn_deprecated("JsSnapshot", "Frame");
        Frame::from_postcard(bytes)
            .map(JsSnapshot::new)
            .map_err(|e| JsError::new(&format!("decode snapshot: {e}")))
    }
}
