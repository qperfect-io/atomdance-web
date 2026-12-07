// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! JavaScript-facing wrapper around [`Document`].
//!
//! A document is the serialisable projection of a scene: the authored base
//! [`Frame`](atomdance_scene::Frame) + the [`Timeline`](atomdance_scene::Timeline)
//! that animates it + metadata.  Mirrors the `.adm` (postcard) and
//! `.adm.json` (JSON) formats used by the Python and Julia wrappers so files
//! round-trip across languages.

use atomdance_scene::{Document, DocumentMetadata};
use wasm_bindgen::prelude::*;

use super::JsSnapshot;

/// A saved scene: base frame + timeline + metadata.  Build one with
/// `scene.toDocument()`, save it as JSON (`.adm.json`) for diff-friendly
/// archival or postcard (`.adm`) for compact storage, and load it back
/// into a scene with `scene.loadDocument(doc)`.
///
/// @deprecated Use `Document`.
#[wasm_bindgen]
pub struct JsDocument {
    pub(crate) inner: Document,
}

fn metadata_set_string(meta: &mut DocumentMetadata, key: &str, value: Option<String>) {
    match key {
        "title" => meta.title = value,
        "author" => meta.author = value,
        "lengthUnit" | "length_unit" => meta.length_unit = value,
        "createdAt" | "created_at" => meta.created_at = value,
        "appVersion" | "app_version" => meta.app_version = value,
        _ => {}
    }
}

#[wasm_bindgen]
impl JsDocument {
    /// The document's base frame (cloned).
    pub fn frame(&self) -> JsSnapshot {
        JsSnapshot::new(self.inner.frame().clone())
    }

    // Metadata

    /// Get the document metadata as a plain object.  Keys: `formatVersion`,
    /// `title`, `author`, `lengthUnit`, `createdAt`, `appVersion`.
    /// Missing fields are absent from the object.
    pub fn metadata(&self) -> JsValue {
        let m = self.inner.metadata();
        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(
            &obj,
            &"formatVersion".into(),
            &(m.format_version as f64).into(),
        );
        for (key, value) in [
            ("title", &m.title),
            ("author", &m.author),
            ("lengthUnit", &m.length_unit),
            ("createdAt", &m.created_at),
            ("appVersion", &m.app_version),
        ] {
            if let Some(v) = value {
                let _ = js_sys::Reflect::set(&obj, &key.into(), &v.clone().into());
            }
        }
        obj.into()
    }

    /// Overwrite the metadata from a plain object (keys as in
    /// [`JsDocument::metadata`]).  Unknown keys are ignored; absent keys
    /// clear the field.
    #[wasm_bindgen(js_name = setMetadata)]
    pub fn set_metadata(&mut self, meta: JsValue) {
        if !meta.is_object() {
            return;
        }
        let m = self.inner.metadata_mut();
        for key in ["title", "author", "lengthUnit", "createdAt", "appVersion"] {
            let v = js_sys::Reflect::get(&meta, &key.into())
                .ok()
                .and_then(|v| v.as_string());
            metadata_set_string(m, key, v);
        }
    }

    // Serialisation

    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> Result<String, JsError> {
        self.inner
            .to_json()
            .map_err(|e| JsError::new(&format!("serialize document: {e}")))
    }

    #[wasm_bindgen(js_name = toJsonPretty)]
    pub fn to_json_pretty(&self) -> Result<String, JsError> {
        self.inner
            .to_json_pretty()
            .map_err(|e| JsError::new(&format!("serialize document: {e}")))
    }

    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(s: &str) -> Result<JsDocument, JsError> {
        super::warn_deprecated("JsDocument", "Document");
        Document::from_json(s)
            .map(|inner| JsDocument { inner })
            .map_err(|e| JsError::new(&format!("parse document JSON: {e}")))
    }

    #[wasm_bindgen(js_name = toPostcard)]
    pub fn to_postcard(&self) -> Result<Vec<u8>, JsError> {
        self.inner
            .to_postcard()
            .map_err(|e| JsError::new(&format!("encode document: {e}")))
    }

    #[wasm_bindgen(js_name = fromPostcard)]
    pub fn from_postcard(bytes: &[u8]) -> Result<JsDocument, JsError> {
        super::warn_deprecated("JsDocument", "Document");
        Document::from_postcard(bytes)
            .map(|inner| JsDocument { inner })
            .map_err(|e| JsError::new(&format!("decode document: {e}")))
    }
}
