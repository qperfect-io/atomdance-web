// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! Conversions between JavaScript values and scene types.
//!
//! The helpers here turn idiomatic JS inputs — hex strings, `[r, g, b, a]`
//! tuples, plain object literals — into the concrete `atomdance_scene`
//! types so the bindings in `lib.rs` read like the Rust API rather than a
//! sequence of positional arguments.

use atomdance_scene::{
    Anchor, AtomStyle, Border, Color, Easing, EntityLabel, Layer, MarkerShape, ShapeStyle,
    Stroke, TrapStyle,
};
use slotmap::KeyData;
use wasm_bindgen::prelude::*;

// Entity IDs: slotmap keys are u64; JS has no u64, so we pack them into
// f64.  Slotmap key bits fit in f64's 53-bit mantissa for any realistic
// scene size (~1e15 entities), so the round-trip is lossless in practice.

pub fn id_to_js(key: impl slotmap::Key) -> f64 {
    key.data().as_ffi() as f64
}

pub fn js_to_key_data(val: f64) -> KeyData {
    KeyData::from_ffi(val as u64)
}

pub fn js_to_trap_id(val: f64) -> atomdance_scene::TrapId {
    atomdance_scene::TrapId::from(js_to_key_data(val))
}

pub fn js_to_atom_id(val: f64) -> atomdance_scene::AtomId {
    atomdance_scene::AtomId::from(js_to_key_data(val))
}

pub fn js_to_shape_id(val: f64) -> atomdance_scene::ShapeId {
    atomdance_scene::ShapeId::from(js_to_key_data(val))
}

pub fn js_to_aod_id(val: f64) -> atomdance_scene::AodId {
    atomdance_scene::AodId::from(js_to_key_data(val))
}

// Colors

/// Parse a JS color value into a [`Color`].
///
/// Accepts:
///   * `"#rgb"`, `"#rrggbb"`, `"#rrggbbaa"` hex strings
///   * CSS-style names in [`NAMED_COLORS`] (case-insensitive —
///     `"red"`, `"BLUE"`, `"transparent"` …)
///   * `[r, g, b]` or `[r, g, b, a]` arrays of floats in `0..=1`
///   * `null`/`undefined` → `fallback`
pub fn js_to_color_or(val: &JsValue, fallback: Color) -> Color {
    if val.is_null() || val.is_undefined() {
        return fallback;
    }
    if let Some(s) = val.as_string() {
        if let Some(c) = parse_hex_color(&s) {
            return c;
        }
        if let Some(c) = named_color(&s) {
            return c;
        }
        return fallback;
    }
    if js_sys::Array::is_array(val) {
        let arr: js_sys::Array = val.clone().into();
        let r = arr.get(0).as_f64().unwrap_or(1.0) as f32;
        let g = arr.get(1).as_f64().unwrap_or(1.0) as f32;
        let b = arr.get(2).as_f64().unwrap_or(1.0) as f32;
        let a = arr.get(3).as_f64().unwrap_or(1.0) as f32;
        return Color::rgba(r, g, b, a);
    }
    fallback
}

/// Shared palette of named CSS-style colors.  Kept in lockstep with
/// the Python `Color` presets so the three wrappers agree.
pub const NAMED_COLORS: &[(&str, [f32; 4])] = &[
    ("transparent", [0.0, 0.0, 0.0, 0.0]),
    ("black",       [0.0, 0.0, 0.0, 1.0]),
    ("white",       [1.0, 1.0, 1.0, 1.0]),
    ("red",         [1.0, 0.1, 0.1, 1.0]),
    ("green",       [0.1, 0.9, 0.2, 1.0]),
    ("blue",        [0.2, 0.4, 1.0, 1.0]),
    ("yellow",      [1.0, 0.9, 0.1, 1.0]),
    ("cyan",        [0.0, 0.9, 0.9, 1.0]),
    ("magenta",     [1.0, 0.2, 1.0, 1.0]),
    ("orange",      [1.0, 0.6, 0.1, 1.0]),
    ("purple",      [0.6, 0.2, 0.9, 1.0]),
    ("pink",        [1.0, 0.5, 0.7, 1.0]),
    ("gray",        [0.5, 0.5, 0.5, 1.0]),
    ("grey",        [0.5, 0.5, 0.5, 1.0]),
];

fn named_color(name: &str) -> Option<Color> {
    let needle = name.trim().to_ascii_lowercase();
    NAMED_COLORS
        .iter()
        .find(|(n, _)| *n == needle)
        .map(|(_, [r, g, b, a])| Color::rgba(*r, *g, *b, *a))
}

pub fn js_to_color(val: &JsValue) -> Color {
    js_to_color_or(val, Color::WHITE)
}

/// Encode a color as `[r, g, b, a]` for return to JS.
pub fn color_to_js(c: Color) -> JsValue {
    let arr = js_sys::Array::new();
    arr.push(&(c.r as f64).into());
    arr.push(&(c.g as f64).into());
    arr.push(&(c.b as f64).into());
    arr.push(&(c.a as f64).into());
    arr.into()
}

fn parse_hex_color(s: &str) -> Option<Color> {
    let s = s.strip_prefix('#')?;
    let (r, g, b, a) = match s.len() {
        // #rgb → each digit expanded to its doubled byte, matching CSS.
        3 => {
            let r = u8::from_str_radix(&s[0..1], 16).ok()?;
            let g = u8::from_str_radix(&s[1..2], 16).ok()?;
            let b = u8::from_str_radix(&s[2..3], 16).ok()?;
            (r * 17, g * 17, b * 17, 255u8)
        }
        6 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            (r, g, b, 255u8)
        }
        8 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            let a = u8::from_str_radix(&s[6..8], 16).ok()?;
            (r, g, b, a)
        }
        _ => return None,
    };
    Some(Color::rgba(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        a as f32 / 255.0,
    ))
}

// Anchors / layers / marker shapes

pub fn js_to_anchor(val: &JsValue) -> Anchor {
    if let Some(s) = val.as_string() {
        return match s.as_str() {
            "center" => Anchor::Center,
            "top-left" | "topLeft" => Anchor::TopLeft,
            "top-right" | "topRight" => Anchor::TopRight,
            "bottom-left" | "bottomLeft" => Anchor::BottomLeft,
            "bottom-right" | "bottomRight" => Anchor::BottomRight,
            _ => Anchor::Center,
        };
    }
    if let Some(n) = val.as_f64() {
        return Anchor::from(n as u32);
    }
    Anchor::Center
}

pub fn js_to_layer(val: &JsValue) -> Layer {
    if let Some(s) = val.as_string() {
        return match s.as_str() {
            "background" => Layer::Background,
            "default" => Layer::Default,
            "foreground" => Layer::Foreground,
            "overlay" => Layer::Overlay,
            _ => Layer::Default,
        };
    }
    if let Some(n) = val.as_f64() {
        return Layer::from(n as u32);
    }
    Layer::Default
}

pub fn js_to_marker_shape(val: &JsValue) -> MarkerShape {
    if let Some(s) = val.as_string() {
        return match s.as_str() {
            "circle" => MarkerShape::Circle,
            "square" => MarkerShape::Square,
            "diamond" => MarkerShape::Diamond,
            "cross" => MarkerShape::Cross,
            "ring" => MarkerShape::Ring,
            _ => MarkerShape::Circle,
        };
    }
    if let Some(n) = val.as_f64() {
        return MarkerShape::from(n as u32);
    }
    MarkerShape::Circle
}

// Labels

/// Parse a label options object.
///
/// Accepts a plain string (shorthand for `{ text }`) or an object with
/// any of `{ text, color, scale, anchor, offset }`.  Returns `None` for
/// `null`/`undefined` so callers can treat it as "clear the label".
pub fn js_to_label(val: &JsValue) -> Option<EntityLabel> {
    if val.is_null() || val.is_undefined() {
        return None;
    }
    if let Some(s) = val.as_string() {
        return Some(EntityLabel::new(s));
    }
    let text = js_sys::Reflect::get(val, &"text".into())
        .ok()?
        .as_string()?;
    let mut label = EntityLabel::new(text);
    if let Ok(c) = js_sys::Reflect::get(val, &"color".into()) {
        if !c.is_undefined() {
            label.color = js_to_color(&c);
        }
    }
    if let Ok(s) = js_sys::Reflect::get(val, &"scale".into()) {
        if let Some(v) = s.as_f64() {
            label.scale = v as f32;
        }
    }
    if let Ok(a) = js_sys::Reflect::get(val, &"anchor".into()) {
        if !a.is_undefined() {
            label.anchor = js_to_anchor(&a);
        }
    }
    if let Ok(o) = js_sys::Reflect::get(val, &"offset".into()) {
        if js_sys::Array::is_array(&o) {
            let arr: js_sys::Array = o.into();
            let ox = arr.get(0).as_f64().unwrap_or(0.0) as f32;
            let oy = arr.get(1).as_f64().unwrap_or(0.0) as f32;
            label.offset = [ox, oy];
        }
    }
    Some(label)
}

// Styles

/// Merge `{ color, radius, shape, opacity, glow, glowRadius, glowCore,
/// strokeWidth, label }` from `opts` into `style` in place.  Keys that
/// are missing are left untouched, so this is safe to call with a
/// partial object.
pub fn apply_trap_style(style: &mut TrapStyle, opts: &JsValue) {
    if !opts.is_object() {
        return;
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"color".into()) {
        if !v.is_undefined() {
            style.color = Some(js_to_color(&v));
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"radius".into()) {
        if let Some(n) = v.as_f64() {
            style.radius = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"shape".into()) {
        if !v.is_undefined() {
            style.shape = Some(js_to_marker_shape(&v));
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"opacity".into()) {
        if let Some(n) = v.as_f64() {
            style.opacity = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"glow".into()) {
        if let Some(n) = v.as_f64() {
            style.glow = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"glowRadius".into()) {
        if let Some(n) = v.as_f64() {
            style.glow_radius = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"glowCore".into()) {
        if let Some(n) = v.as_f64() {
            style.glow_core = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"strokeWidth".into()) {
        if let Some(n) = v.as_f64() {
            style.stroke_width = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"label".into()) {
        if !v.is_undefined() {
            style.label = js_to_label(&v);
        }
    }
}

/// Merge atom style options from `opts` into `style` in place.  Keys:
/// `color, radius, shape, opacity, glow, glowRadius, glowCore, border
/// ({ color, width }), label`.
pub fn apply_atom_style(style: &mut AtomStyle, opts: &JsValue) {
    if !opts.is_object() {
        return;
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"color".into()) {
        if !v.is_undefined() {
            style.color = Some(js_to_color(&v));
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"radius".into()) {
        if let Some(n) = v.as_f64() {
            style.radius = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"shape".into()) {
        if !v.is_undefined() {
            style.shape = Some(js_to_marker_shape(&v));
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"opacity".into()) {
        if let Some(n) = v.as_f64() {
            style.opacity = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"glow".into()) {
        if let Some(n) = v.as_f64() {
            style.glow = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"glowRadius".into()) {
        if let Some(n) = v.as_f64() {
            style.glow_radius = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"glowCore".into()) {
        if let Some(n) = v.as_f64() {
            style.glow_core = Some(n as f32);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"border".into()) {
        if v.is_null() {
            style.border = None;
        } else if v.is_object() {
            let color = js_sys::Reflect::get(&v, &"color".into())
                .map(|c| js_to_color_or(&c, Color::WHITE))
                .unwrap_or(Color::WHITE);
            let width = js_sys::Reflect::get(&v, &"width".into())
                .ok()
                .and_then(|w| w.as_f64())
                .unwrap_or(1.0) as f32;
            style.border = if width > 0.0 {
                Some(Border::new(color, width))
            } else {
                None
            };
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"label".into()) {
        if !v.is_undefined() {
            style.label = js_to_label(&v);
        }
    }
}

/// Merge shape style options from `opts` into `style` in place.  Keys:
/// `fill, stroke ({ color, width, dash }), opacity, layer, label`.
/// `fill: null` explicitly clears the fill; absent key leaves it alone.
pub fn apply_shape_style(style: &mut ShapeStyle, opts: &JsValue) {
    if !opts.is_object() {
        return;
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"fill".into()) {
        if v.is_null() {
            style.fill = None;
        } else if !v.is_undefined() {
            style.fill = Some(js_to_color(&v));
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"stroke".into()) {
        if v.is_null() {
            style.stroke = None;
        } else if v.is_object() {
            let color = js_sys::Reflect::get(&v, &"color".into())
                .map(|c| js_to_color_or(&c, Color::WHITE))
                .unwrap_or(Color::WHITE);
            let width = js_sys::Reflect::get(&v, &"width".into())
                .ok()
                .and_then(|w| w.as_f64())
                .unwrap_or(1.0) as f32;
            style.stroke = Some(Stroke::new(color, width));
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"opacity".into()) {
        if let Some(n) = v.as_f64() {
            style.opacity = n as f32;
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"layer".into()) {
        if !v.is_undefined() {
            style.layer = js_to_layer(&v);
        }
    }
    if let Ok(v) = js_sys::Reflect::get(opts, &"label".into()) {
        if v.is_null() {
            style.label = None;
        } else if let Some(s) = v.as_string() {
            style.label = Some(s);
        }
    }
}

/// Encode a [`TrapStyle`] as a JS object matching `apply_trap_style`'s
/// key set. Fields that are `None` (theme-driven) are omitted from the
/// output so round-tripping preserves the override state. Callers that
/// want concrete values should resolve against the scene's theme first
/// (see `resolved_trap_style_to_js`).
pub fn trap_style_to_js(style: &TrapStyle) -> JsValue {
    let obj = js_sys::Object::new();
    if let Some(c) = style.color {
        let _ = js_sys::Reflect::set(&obj, &"color".into(), &color_to_js(c));
    }
    if let Some(r) = style.radius {
        let _ = js_sys::Reflect::set(&obj, &"radius".into(), &(r as f64).into());
    }
    if let Some(s) = style.shape {
        let _ = js_sys::Reflect::set(&obj, &"shape".into(), &(s as u32).into());
    }
    if let Some(o) = style.opacity {
        let _ = js_sys::Reflect::set(&obj, &"opacity".into(), &(o as f64).into());
    }
    if let Some(g) = style.glow {
        let _ = js_sys::Reflect::set(&obj, &"glow".into(), &(g as f64).into());
    }
    if let Some(g) = style.glow_radius {
        let _ = js_sys::Reflect::set(&obj, &"glowRadius".into(), &(g as f64).into());
    }
    if let Some(g) = style.glow_core {
        let _ = js_sys::Reflect::set(&obj, &"glowCore".into(), &(g as f64).into());
    }
    if let Some(sw) = style.stroke_width {
        let _ = js_sys::Reflect::set(&obj, &"strokeWidth".into(), &(sw as f64).into());
    }
    if let Some(ref label) = style.label {
        let _ = js_sys::Reflect::set(&obj, &"label".into(), &label_to_js(label));
    }
    obj.into()
}

/// Encode an [`AtomStyle`] as a JS object matching `apply_atom_style`'s
/// key set. Fields left as `None` (theme-driven) are omitted.
pub fn atom_style_to_js(style: &AtomStyle) -> JsValue {
    let obj = js_sys::Object::new();
    if let Some(c) = style.color {
        let _ = js_sys::Reflect::set(&obj, &"color".into(), &color_to_js(c));
    }
    if let Some(r) = style.radius {
        let _ = js_sys::Reflect::set(&obj, &"radius".into(), &(r as f64).into());
    }
    if let Some(s) = style.shape {
        let _ = js_sys::Reflect::set(&obj, &"shape".into(), &(s as u32).into());
    }
    if let Some(o) = style.opacity {
        let _ = js_sys::Reflect::set(&obj, &"opacity".into(), &(o as f64).into());
    }
    if let Some(g) = style.glow {
        let _ = js_sys::Reflect::set(&obj, &"glow".into(), &(g as f64).into());
    }
    if let Some(g) = style.glow_radius {
        let _ = js_sys::Reflect::set(&obj, &"glowRadius".into(), &(g as f64).into());
    }
    if let Some(g) = style.glow_core {
        let _ = js_sys::Reflect::set(&obj, &"glowCore".into(), &(g as f64).into());
    }
    if let Some(ref b) = style.border {
        let border = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&border, &"color".into(), &color_to_js(b.color));
        let _ = js_sys::Reflect::set(&border, &"width".into(), &(b.width as f64).into());
        let _ = js_sys::Reflect::set(&obj, &"border".into(), &border.into());
    }
    if let Some(ref label) = style.label {
        let _ = js_sys::Reflect::set(&obj, &"label".into(), &label_to_js(label));
    }
    obj.into()
}

pub fn easing_from_u32(v: u32) -> Easing {
    Easing::from(v)
}

pub fn label_to_js(label: &EntityLabel) -> JsValue {
    let obj = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&obj, &"text".into(), &label.text.clone().into());
    let _ = js_sys::Reflect::set(&obj, &"color".into(), &color_to_js(label.color));
    let _ = js_sys::Reflect::set(&obj, &"scale".into(), &(label.scale as f64).into());
    let _ = js_sys::Reflect::set(&obj, &"anchor".into(), &(label.anchor as u32).into());
    let offset = js_sys::Array::new();
    offset.push(&(label.offset[0] as f64).into());
    offset.push(&(label.offset[1] as f64).into());
    let _ = js_sys::Reflect::set(&obj, &"offset".into(), &offset);
    obj.into()
}
