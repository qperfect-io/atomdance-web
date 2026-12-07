// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! [`Document`] (a saved scene) and [`Frame`] (one still moment).
//!
//! Both read and write the formats the Python and Julia wrappers use: JSON
//! (`.adm.json`) and postcard (`.adm`), so files move between languages.

use atomdance_scene as ad;
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::convert::*;
use crate::scene::Scene;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct JsonOpts {
    pretty: Option<bool>,
}

fn json(r: Result<String, impl std::fmt::Display>) -> R<String> {
    ser_err(r, "serialize")
}

/// A saved scene: its authored base {@link Frame}, its timeline and metadata.
///
/// ```js
/// const json = scene.toDocument().toJson();       // save
/// const copy = Document.fromJson(json).toScene(); // load into a new scene
/// ```
#[wasm_bindgen]
pub struct Document {
    pub(crate) inner: ad::Document,
}

#[wasm_bindgen]
impl Document {
    /// The document of `scene` (same as `scene.toDocument()`).
    #[wasm_bindgen(js_name = fromScene)]
    pub fn from_scene(scene: &Scene) -> Document {
        Document { inner: scene.r().to_document() }
    }

    /// A copy of this document.
    #[wasm_bindgen(js_name = clone)]
    pub fn clone_js(&self) -> Document {
        Document { inner: self.inner.clone() }
    }

    /// The file-format version the document was written with.
    #[wasm_bindgen(getter, js_name = formatVersion)]
    pub fn format_version(&self) -> u32 {
        self.inner.metadata().format_version
    }

    /// The authored base frame (a copy).
    pub fn frame(&self) -> Frame {
        Frame { inner: self.inner.frame().clone() }
    }

    /// Replace `scene`'s contents and timeline with this document.
    #[wasm_bindgen(js_name = loadInto)]
    pub fn load_into(&self, scene: &Scene) {
        scene.s().load_document(self.inner.clone());
    }

    /// A new scene holding this document.
    #[wasm_bindgen(js_name = toScene)]
    pub fn to_scene(&self) -> Scene {
        Scene::wrap(ad::Scene::from_document(self.inner.clone()))
    }

    /// Title, or `undefined`.
    #[wasm_bindgen(getter)]
    pub fn title(&self) -> Option<String> {
        self.inner.metadata().title.clone()
    }
    #[wasm_bindgen(setter)]
    pub fn set_title(&mut self, v: Option<String>) {
        self.inner.metadata_mut().title = v;
    }

    /// Author, or `undefined`.
    #[wasm_bindgen(getter)]
    pub fn author(&self) -> Option<String> {
        self.inner.metadata().author.clone()
    }
    #[wasm_bindgen(setter)]
    pub fn set_author(&mut self, v: Option<String>) {
        self.inner.metadata_mut().author = v;
    }

    /// Length unit label (for example `"µm"`), or `undefined`.
    #[wasm_bindgen(getter, js_name = lengthUnit)]
    pub fn length_unit(&self) -> Option<String> {
        self.inner.metadata().length_unit.clone()
    }
    #[wasm_bindgen(setter, js_name = lengthUnit)]
    pub fn set_length_unit(&mut self, v: Option<String>) {
        self.inner.metadata_mut().length_unit = v;
    }

    /// Creation time (free text, ISO 8601 by convention), or `undefined`.
    #[wasm_bindgen(getter, js_name = createdAt)]
    pub fn created_at(&self) -> Option<String> {
        self.inner.metadata().created_at.clone()
    }
    #[wasm_bindgen(setter, js_name = createdAt)]
    pub fn set_created_at(&mut self, v: Option<String>) {
        self.inner.metadata_mut().created_at = v;
    }

    /// Version of the application that wrote the document, or `undefined`.
    #[wasm_bindgen(getter, js_name = appVersion)]
    pub fn app_version(&self) -> Option<String> {
        self.inner.metadata().app_version.clone()
    }
    #[wasm_bindgen(setter, js_name = appVersion)]
    pub fn set_app_version(&mut self, v: Option<String>) {
        self.inner.metadata_mut().app_version = v;
    }

    /// The document as JSON, indented unless `pretty: false`.
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "{ pretty?: boolean }")] options: JsValue,
    ) -> R<String> {
        if opts::<JsonOpts>(&options)?.pretty.unwrap_or(true) {
            json(self.inner.to_json_pretty())
        } else {
            json(self.inner.to_json())
        }
    }

    /// Read a document from JSON.
    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(s: &str) -> R<Document> {
        ser_err(ad::Document::from_json(s), "invalid document JSON").map(|inner| Document { inner })
    }

    /// The document in the compact binary postcard format.
    #[wasm_bindgen(js_name = toPostcard)]
    pub fn to_postcard(&self) -> R<Vec<u8>> {
        ser_err(self.inner.to_postcard(), "encode document")
    }

    /// Read a document from postcard bytes.
    #[wasm_bindgen(js_name = fromPostcard)]
    pub fn from_postcard(bytes: &[u8]) -> R<Document> {
        ser_err(ad::Document::from_postcard(bytes), "invalid document").map(|inner| Document { inner })
    }

    /// Read a document from a saved file's bytes, JSON or postcard. The format
    /// comes from the content (JSON starts with `{`), so a file opens whatever
    /// its extension says.
    #[wasm_bindgen(js_name = fromBytes)]
    pub fn from_bytes(bytes: &[u8]) -> R<Document> {
        ser_err(ad::Document::from_bytes(bytes), "invalid document").map(|inner| Document { inner })
    }
}

/// One still moment of a scene: its entities, objects, camera, background
/// and theme, with no timeline. Take one with `scene.snapshot()` and put it
/// back with `scene.restore(frame)`, for undo or to compare states.
///
/// ```js
/// const before = scene.snapshot();
/// scene.setColor(atom, "#f00");
/// scene.restore(before);              // atom is back to its old colour
/// const json = before.toJson();       // or keep it as text
/// ```
#[wasm_bindgen]
pub struct Frame {
    pub(crate) inner: ad::Frame,
}

#[wasm_bindgen]
impl Frame {
    /// A copy of this frame.
    #[wasm_bindgen(js_name = clone)]
    pub fn clone_js(&self) -> Frame {
        Frame { inner: self.inner.clone() }
    }

    /// The frame as JSON, compact unless `pretty: true`.
    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(
        &self,
        #[wasm_bindgen(unchecked_optional_param_type = "{ pretty?: boolean }")] options: JsValue,
    ) -> R<String> {
        if opts::<JsonOpts>(&options)?.pretty.unwrap_or(false) {
            json(self.inner.to_json_pretty())
        } else {
            json(self.inner.to_json())
        }
    }

    /// Read a frame from JSON.
    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(s: &str) -> R<Frame> {
        ser_err(ad::Frame::from_json(s), "invalid frame JSON").map(|inner| Frame { inner })
    }

    /// The frame in the compact binary postcard format.
    #[wasm_bindgen(js_name = toPostcard)]
    pub fn to_postcard(&self) -> R<Vec<u8>> {
        ser_err(self.inner.to_postcard(), "encode frame")
    }

    /// Read a frame from postcard bytes.
    #[wasm_bindgen(js_name = fromPostcard)]
    pub fn from_postcard(bytes: &[u8]) -> R<Frame> {
        ser_err(ad::Frame::from_postcard(bytes), "invalid frame").map(|inner| Frame { inner })
    }
}
