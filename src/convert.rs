// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! Conversions between JavaScript values and core types: entity handles,
//! colours, enum names, option objects and the serde documents (theme, CCD
//! parameters, resolved styles) that cross as plain objects.

use std::fmt;

use atomdance_scene::*;
use glam::{Vec2, Vec3};
use serde::de::{self, DeserializeOwned, Deserializer, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use slotmap::{Key, KeyData};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

pub type R<T> = Result<T, JsError>;

pub fn err(msg: impl fmt::Display) -> JsError {
    JsError::new(&msg.to_string())
}

/// A JavaScript value as JSON. Object fields set to `undefined` count as
/// absent, as JavaScript treats them.
// Going through JSON (rather than reading the value directly) is what lets
// `deny_unknown_fields` reject misspelt option names.
pub fn json_value(v: &JsValue) -> Result<serde_json::Value, String> {
    if v.is_object() && !js_sys::Array::is_array(v) {
        let mut m = serde_json::Map::new();
        for entry in js_sys::Object::entries(v.unchecked_ref()).iter() {
            let pair = js_sys::Array::from(&entry);
            let val = pair.get(1);
            if val.is_undefined() {
                continue;
            }
            let key = pair.get(0).as_string().unwrap_or_default();
            m.insert(key, json_value(&val)?);
        }
        return Ok(serde_json::Value::Object(m));
    }
    serde_wasm_bindgen::from_value(v.clone()).map_err(|e| e.to_string())
}

fn read<T: DeserializeOwned>(v: &JsValue) -> Result<T, String> {
    serde_json::from_value(json_value(v)?).map_err(|e| e.to_string())
}

/// Deserialize an options object; `undefined` and `null` give the defaults.
pub fn opts<T: DeserializeOwned + Default>(v: &JsValue) -> R<T> {
    if v.is_undefined() || v.is_null() {
        return Ok(T::default());
    }
    read(v).map_err(|e| err(format!("invalid options: {e}")))
}

/// Deserialize a required argument, naming it in the error.
pub fn arg<T: DeserializeOwned>(v: &JsValue, what: &str) -> R<T> {
    read(v).map_err(|e| err(format!("invalid {what}: {e}")))
}

// Colours

/// A colour as JavaScript passes it: `"#RRGGBB[AA]"`, `"#RGB"` or a preset
/// name (`"red"`), a `0xRRGGBBAA` number, or an `[r, g, b]` / `[r, g, b, a]`
/// array of floats in `0..1`.
#[derive(Clone, Copy, Debug)]
pub struct ColorArg(pub Color);

impl<'de> Deserialize<'de> for ColorArg {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = ColorArg;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a colour: \"#RRGGBB[AA]\", \"#RGB\", 0xRRGGBBAA or [r, g, b(, a)]")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<ColorArg, E> {
                Color::parse(s)
                    .map(ColorArg)
                    .ok_or_else(|| E::custom(format!("cannot read {s:?} as a colour")))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<ColorArg, E> {
                u32::try_from(v)
                    .map(|v| ColorArg(Color::hex(v)))
                    .map_err(|_| E::custom("a numeric colour is 0xRRGGBBAA (at most 32 bits)"))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<ColorArg, E> {
                u64::try_from(v)
                    .map_err(|_| E::custom("a numeric colour cannot be negative"))
                    .and_then(|v| self.visit_u64(v))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<ColorArg, E> {
                if v.fract() != 0.0 || v < 0.0 {
                    return Err(E::custom("a numeric colour is an integer 0xRRGGBBAA"));
                }
                self.visit_u64(v as u64)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut s: A) -> Result<ColorArg, A::Error> {
                let mut c = [1.0f32; 4];
                let mut n = 0;
                while let Some(v) = s.next_element::<f32>()? {
                    if n == 4 {
                        return Err(de::Error::custom("a colour array has 3 or 4 components"));
                    }
                    c[n] = v;
                    n += 1;
                }
                if n < 3 {
                    return Err(de::Error::custom("a colour array has 3 or 4 components"));
                }
                Ok(ColorArg(Color::rgba(c[0], c[1], c[2], c[3])))
            }
        }
        d.deserialize_any(V)
    }
}

pub fn color(v: &JsValue) -> R<Color> {
    arg::<ColorArg>(v, "colour").map(|c| c.0)
}

pub fn opt_color(c: Option<ColorArg>) -> Option<Color> {
    c.map(|c| c.0)
}

/// `[r, g, b, a]`.
pub fn color_js(c: Color) -> JsValue {
    serde_wasm_bindgen::to_value(&[c.r, c.g, c.b, c.a]).unwrap_or(JsValue::NULL)
}

// Enum names

/// A core enum that crosses to JavaScript as a string. Names are matched
/// ignoring case, `_`, `-` and spaces, so `"topLeft"`, `"TopLeft"` and
/// `"top_left"` are the same.
pub trait Named: Sized + Copy {
    const WHAT: &'static str;
    const NAMES: &'static [&'static str];
    fn from_name(n: &str) -> Option<Self>;
    fn name(&self) -> &'static str;
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .flat_map(char::to_lowercase)
        .collect()
}

macro_rules! named {
    ($t:ty, $what:literal { $($v:ident => $s:literal),* $(,)? }) => {
        impl Named for $t {
            const WHAT: &'static str = $what;
            const NAMES: &'static [&'static str] = &[$($s),*];
            fn from_name(n: &str) -> Option<Self> {
                let k = norm(n);
                $(if k == norm($s) { return Some(<$t>::$v); })*
                None
            }
            fn name(&self) -> &'static str {
                match self { $(<$t>::$v => $s),* }
            }
        }
    };
}

named!(TrapKind, "trap kind" { Static => "static", Dynamic => "dynamic" });
named!(Layer, "layer" {
    Background => "background", Default => "default", Foreground => "foreground", Overlay => "overlay",
});
named!(Anchor, "anchor" {
    Center => "center", TopLeft => "topLeft", TopRight => "topRight",
    BottomLeft => "bottomLeft", BottomRight => "bottomRight",
});
named!(MarkerShape, "marker shape" {
    Circle => "circle", Square => "square", Diamond => "diamond", Cross => "cross", Ring => "ring",
    TriangleUp => "triangleUp", TriangleDown => "triangleDown", TriangleLeft => "triangleLeft",
    TriangleRight => "triangleRight", ThinDiamond => "thinDiamond", Pentagon => "pentagon",
    Hexagon => "hexagon", Star => "star", Plus => "plus", X => "x", Octagon => "octagon",
});
named!(Easing, "easing" {
    Linear => "linear", CubicInOut => "cubicInOut", CubicIn => "cubicIn", CubicOut => "cubicOut", Step => "step",
});
named!(ZoneRole, "zone role" {
    Storage => "storage", Entangling => "entangling", Readout => "readout", Loading => "loading",
});
named!(HudCorner, "HUD corner" {
    TopLeft => "topLeft", TopRight => "topRight", BottomLeft => "bottomLeft", BottomRight => "bottomRight",
});
named!(GateAnimation, "gate animation" {
    None => "none", Grow => "grow", Bounce => "bounce", Pulse => "pulse", Ripple => "ripple",
});
named!(EventCategory, "event category" {
    Marker => "marker", Measurement => "measurement", Custom => "custom",
});
named!(AxisKind, "axis kind" { Horizontal => "horizontal", Vertical => "vertical", Corner => "corner" });

named!(CcdBackground, "CCD background" { Black => "black", White => "white" });
named!(CcdForeground, "CCD foreground" {
    Red => "red", Green => "green", Blue => "blue", Yellow => "yellow",
    Cyan => "cyan", Magenta => "magenta", Black => "black", White => "white",
});

/// A [`Named`] enum read from a string.
#[derive(Clone, Copy, Debug)]
pub struct E<T>(pub T);

impl<'de, T: Named> Deserialize<'de> for E<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        T::from_name(&s).map(E).ok_or_else(|| {
            de::Error::custom(format!("unknown {} {s:?}; expected one of {}", T::WHAT, T::NAMES.join(", ")))
        })
    }
}

pub fn named<T: Named>(v: &JsValue) -> R<T> {
    arg::<E<T>>(v, T::WHAT).map(|e| e.0)
}

/// The curve of a move or sweep, as the strings `"constantJerk"`, `"linear"`,
/// `"minJerk"`, `"smooth7"` or `"staPolynomial"` (the last needs `coeffs`).
pub fn curve(name: Option<&str>, coeffs: Option<Vec<f32>>) -> R<Curve> {
    let Some(name) = name else { return Ok(Curve::ConstantJerk) };
    Ok(match norm(name).as_str() {
        "constantjerk" => Curve::ConstantJerk,
        "linear" => Curve::Linear,
        "minjerk" => Curve::min_jerk(),
        "smooth7" => Curve::smooth_7(),
        "stapolynomial" => Curve::StaPolynomial {
            coeffs: coeffs.ok_or_else(|| err("the staPolynomial curve needs `coeffs`"))?,
        },
        _ => {
            return Err(err(format!(
                "unknown curve {name:?}; expected constantJerk, linear, minJerk, smooth7 or staPolynomial"
            )))
        }
    })
}

/// A theme by its preset name (as the Python wrapper names them).
pub fn theme_by_name(name: &str) -> R<Theme> {
    Theme::by_name(name).ok_or_else(|| err(format!("unknown theme {name:?}")))
}

/// A theme given as a preset name or a full theme object (as `scene.theme`
/// returns it).
pub fn theme(v: &JsValue) -> R<Theme> {
    match v.as_string() {
        Some(name) => theme_by_name(&name),
        None if v.is_undefined() || v.is_null() => Ok(Theme::dark()),
        None => from_js(v, "theme"),
    }
}

// Handles

/// What a handle refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Atom,
    Trap,
    Shape,
    Aod,
    Zone,
    Gate,
    Group,
    Role,
    Waypoint,
    Axis,
    ScaleBar,
    Grid,
}

named!(Kind, "handle kind" {
    Atom => "atom", Trap => "trap", Shape => "shape", Aod => "aod", Zone => "zone", Gate => "gate",
    Group => "group", Role => "role", Waypoint => "waypoint", Axis => "axis", ScaleBar => "scaleBar",
    Grid => "grid",
});

/// A plain `{ kind, id, spawned? }` object naming an entity or object.
/// `spawned` marks an atom, trap or shape owned by a timeline (it exists only
/// from its spawn time on), as opposed to one the scene owns.
#[derive(Clone, Copy, Debug)]
pub struct Handle {
    pub kind: Kind,
    pub key: KeyData,
    pub spawned: bool,
}

impl<'de> Deserialize<'de> for Handle {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            kind: E<Kind>,
            id: f64,
            #[serde(default)]
            spawned: bool,
        }
        let r = Raw::deserialize(d)?;
        if !(r.id.is_finite() && r.id >= 0.0 && r.id.fract() == 0.0) {
            return Err(de::Error::custom("a handle id is a non-negative integer"));
        }
        Ok(Handle { kind: r.kind.0, key: KeyData::from_ffi(r.id as u64), spawned: r.spawned })
    }
}

pub fn handle(v: &JsValue) -> R<Handle> {
    read(v)
        .map_err(|e| err(format!("expected a handle such as {{ kind: \"atom\", id: 1 }}: {e}")))
}

pub fn handles(v: &JsValue) -> R<Vec<Handle>> {
    read(v)
        .map_err(|e| err(format!("expected an array of handles: {e}")))
}

fn article(k: Kind) -> &'static str {
    if matches!(k, Kind::Atom | Kind::Aod) { "an" } else { "a" }
}

/// The error for a method that does not take a handle of this kind.
pub fn not_for(method: &str, h: &Handle) -> JsError {
    err(format!("{method} does not take {} {} handle", article(h.kind), h.kind.name()))
}

impl Handle {
    pub fn new(kind: Kind, key: impl Key, spawned: bool) -> Self {
        Handle { kind, key: key.data(), spawned }
    }

    pub fn to_js(self) -> JsValue {
        let o = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&o, &"kind".into(), &self.kind.name().into());
        let _ = js_sys::Reflect::set(&o, &"id".into(), &(self.key.as_ffi() as f64).into());
        if self.spawned {
            let _ = js_sys::Reflect::set(&o, &"spawned".into(), &true.into());
        }
        o.into()
    }

    fn expect(&self, k: Kind) -> R<KeyData> {
        if self.kind != k {
            return Err(err(format!(
                "expected {} {} handle, got {} {} handle",
                article(k),
                k.name(),
                article(self.kind),
                self.kind.name()
            )));
        }
        Ok(self.key)
    }

    /// The key of a scene-owned entity; a spawned handle has none.
    fn live(&self, k: Kind) -> R<KeyData> {
        let key = self.expect(k)?;
        if self.spawned {
            return Err(err(format!(
                "this {} is spawned: it exists only on the timeline, so there is no scene entity \
                 to read or edit; give it its style in the spawn call and animate it with \
                 Sequence or Timeline calls",
                k.name()
            )));
        }
        Ok(key)
    }

    pub fn atom(&self) -> R<AtomId> { self.live(Kind::Atom).map(AtomId::from) }
    pub fn trap(&self) -> R<TrapId> { self.live(Kind::Trap).map(TrapId::from) }
    pub fn shape(&self) -> R<ShapeId> { self.live(Kind::Shape).map(ShapeId::from) }
    pub fn aod(&self) -> R<AodId> { self.expect(Kind::Aod).map(AodId::from) }
    pub fn zone(&self) -> R<ZoneId> { self.expect(Kind::Zone).map(ZoneId::from) }
    pub fn gate(&self) -> R<GateId> { self.expect(Kind::Gate).map(GateId::from) }
    pub fn group(&self) -> R<GroupId> { self.expect(Kind::Group).map(GroupId::from) }
    pub fn role(&self) -> R<RoleId> { self.expect(Kind::Role).map(RoleId::from) }
    pub fn waypoint(&self) -> R<WaypointId> { self.expect(Kind::Waypoint).map(WaypointId::from) }
    pub fn axis(&self) -> R<AxisId> { self.expect(Kind::Axis).map(AxisId::from) }
    pub fn scale_bar(&self) -> R<ScaleBarId> { self.expect(Kind::ScaleBar).map(ScaleBarId::from) }
    pub fn grid(&self) -> R<GridId> { self.expect(Kind::Grid).map(GridId::from) }

    pub fn atom_ref(&self) -> R<AtomRef> {
        let k = self.expect(Kind::Atom)?;
        Ok(if self.spawned { AtomRef::Seq(k.into()) } else { AtomRef::Scene(k.into()) })
    }
    pub fn trap_ref(&self) -> R<TrapRef> {
        let k = self.expect(Kind::Trap)?;
        Ok(if self.spawned { TrapRef::Seq(k.into()) } else { TrapRef::Scene(k.into()) })
    }
    pub fn shape_ref(&self) -> R<ShapeRef> {
        let k = self.expect(Kind::Shape)?;
        Ok(if self.spawned { ShapeRef::Seq(k.into()) } else { ShapeRef::Scene(k.into()) })
    }

    /// An atom, trap or shape reference, spawned or not.
    pub fn any_ref(&self, method: &str) -> R<AnyRef> {
        Ok(match self.kind {
            Kind::Atom => AnyRef::Atom(self.atom_ref()?),
            Kind::Trap => AnyRef::Trap(self.trap_ref()?),
            Kind::Shape => AnyRef::Shape(self.shape_ref()?),
            _ => return Err(not_for(method, self)),
        })
    }

    pub fn group_member(&self) -> R<GroupMember> {
        Ok(match self.kind {
            Kind::Atom => GroupMember::Atom(self.atom()?),
            Kind::Trap => GroupMember::Trap(self.trap()?),
            Kind::Group => GroupMember::Group(self.group()?),
            _ => return Err(not_for("a group", self)),
        })
    }

    pub fn gate_target(&self) -> R<GateTarget> {
        Ok(match self.kind {
            Kind::Atom => GateTarget::from(self.atom()?),
            Kind::Trap => GateTarget::from(self.trap()?),
            _ => return Err(not_for("a gate group", self)),
        })
    }
}

pub fn atom_js(id: AtomId) -> JsValue { Handle::new(Kind::Atom, id, false).to_js() }
pub fn trap_js(id: TrapId) -> JsValue { Handle::new(Kind::Trap, id, false).to_js() }
pub fn shape_js(id: ShapeId) -> JsValue { Handle::new(Kind::Shape, id, false).to_js() }

pub fn list_js(items: impl IntoIterator<Item = JsValue>) -> JsValue {
    items.into_iter().collect::<js_sys::Array>().into()
}

pub fn entity_js(e: EntityRef) -> JsValue {
    match e {
        EntityRef::Atom(id) => atom_js(id),
        EntityRef::Trap(id) => trap_js(id),
        EntityRef::Shape(id) => shape_js(id),
    }
}

// Positions

/// `[x, y]` or `[x, y, z]`.
#[derive(Clone, Copy, Debug)]
pub struct Point(pub Vec3);

impl<'de> Deserialize<'de> for Point {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Vec::<f32>::deserialize(d)?;
        match v.as_slice() {
            [x, y] => Ok(Point(Vec3::new(*x, *y, 0.0))),
            [x, y, z] => Ok(Point(Vec3::new(*x, *y, *z))),
            _ => Err(de::Error::custom("a point is [x, y] or [x, y, z]")),
        }
    }
}

pub fn point(v: &JsValue, what: &str) -> R<Vec3> {
    arg::<Point>(v, what).map(|p| p.0)
}

pub fn points(v: &JsValue, what: &str) -> R<Vec<Vec3>> {
    arg::<Vec<Point>>(v, what).map(|p| p.into_iter().map(|p| p.0).collect())
}

pub fn vec3_js(v: Vec3) -> JsValue {
    serde_wasm_bindgen::to_value(&[v.x, v.y, v.z]).unwrap_or(JsValue::NULL)
}

pub fn vec2_js(v: Vec2) -> JsValue {
    serde_wasm_bindgen::to_value(&[v.x, v.y]).unwrap_or(JsValue::NULL)
}

// Labels

/// A label: a string, or `{ text, color, scale, anchor, offset }`.
#[derive(Clone, Debug)]
pub struct LabelArg(pub EntityLabel);

impl<'de> Deserialize<'de> for LabelArg {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Full {
            text: String,
            color: Option<ColorArg>,
            scale: Option<f32>,
            anchor: Option<E<Anchor>>,
            offset: Option<[f32; 2]>,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Text(String),
            Full(Full),
        }
        Ok(LabelArg(match Raw::deserialize(d)? {
            Raw::Text(t) => EntityLabel::new(t),
            Raw::Full(f) => {
                let mut l = EntityLabel::new(f.text);
                if let Some(c) = f.color { l.color = c.0; }
                if let Some(s) = f.scale { l.scale = s; }
                if let Some(a) = f.anchor { l.anchor = a.0; }
                if let Some([x, y]) = f.offset { l.offset = [x, y]; }
                l
            }
        }))
    }
}

pub fn label(v: &JsValue) -> R<Option<EntityLabel>> {
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    arg::<LabelArg>(v, "label").map(|l| Some(l.0))
}

// Option objects

/// Atom style and placement options. Each method reads the fields it
/// documents; style fields left out keep their current value (or the theme
/// default for a new atom).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct AtomOpts {
    pub z: f32,
    pub color: Option<ColorArg>,
    pub radius: Option<f32>,
    pub shape: Option<E<MarkerShape>>,
    pub opacity: Option<f32>,
    pub label: Option<LabelArg>,
    pub border_color: Option<ColorArg>,
    pub border_width: Option<f32>,
    pub glow: Option<f32>,
    pub glow_radius: Option<f32>,
    pub glow_core: Option<f32>,
    pub emission: Option<f32>,
    pub role: Option<Handle>,
    pub fade: f32,
    pub time: f32,
}

impl AtomOpts {
    pub fn apply(&self, s: &mut AtomStyle) {
        if let Some(c) = self.color { s.color = Some(c.0); }
        if let Some(v) = self.radius { s.radius = Some(v); }
        if let Some(v) = self.shape { s.shape = Some(v.0); }
        if let Some(v) = self.opacity { s.opacity = Some(v); }
        if let Some(l) = &self.label { s.label = Some(l.0.clone()); }
        if self.border_color.is_some() || self.border_width.is_some() {
            let mut b = s.border.unwrap_or(Border { color: Color::WHITE, width: 0.05 });
            if let Some(c) = self.border_color { b.color = c.0; }
            if let Some(w) = self.border_width { b.width = w; }
            s.border = Some(b);
        }
        if let Some(v) = self.glow { s.glow = Some(v); }
        if let Some(v) = self.glow_radius { s.glow_radius = Some(v); }
        if let Some(v) = self.glow_core { s.glow_core = Some(v); }
        if let Some(v) = self.emission { s.emission = Some(v); }
    }

    /// A new atom at `(x, y, z)` with these style overrides and role.
    pub fn template(&self, x: f32, y: f32) -> R<Atom> {
        let mut atom = Atom::new(Vec3::new(x, y, self.z));
        self.apply(&mut atom.style);
        atom.role = self.role.map(|r| r.role()).transpose()?;
        Ok(atom)
    }
}

/// Trap style and placement options.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TrapOpts {
    pub z: f32,
    pub kind: Option<E<TrapKind>>,
    pub color: Option<ColorArg>,
    pub radius: Option<f32>,
    pub shape: Option<E<MarkerShape>>,
    pub opacity: Option<f32>,
    pub label: Option<LabelArg>,
    pub stroke_width: Option<f32>,
    pub glow: Option<f32>,
    pub glow_radius: Option<f32>,
    pub glow_core: Option<f32>,
    pub fade: f32,
    pub time: f32,
}

impl TrapOpts {
    pub fn apply(&self, s: &mut TrapStyle) {
        if let Some(c) = self.color { s.color = Some(c.0); }
        if let Some(v) = self.radius { s.radius = Some(v); }
        if let Some(v) = self.shape { s.shape = Some(v.0); }
        if let Some(v) = self.opacity { s.opacity = Some(v); }
        if let Some(l) = &self.label { s.label = Some(l.0.clone()); }
        if let Some(v) = self.stroke_width { s.stroke_width = Some(v); }
        if let Some(v) = self.glow { s.glow = Some(v); }
        if let Some(v) = self.glow_radius { s.glow_radius = Some(v); }
        if let Some(v) = self.glow_core { s.glow_core = Some(v); }
    }

    pub fn kind(&self) -> TrapKind {
        self.kind.map_or(TrapKind::Static, |k| k.0)
    }

    pub fn template(&self, x: f32, y: f32) -> Trap {
        let mut trap = Trap::new(Vec3::new(x, y, self.z), self.kind());
        self.apply(&mut trap.style);
        trap
    }
}

/// Shape style options, shared by every shape constructor.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ShapeOpts {
    pub z: f32,
    pub color: Option<ColorArg>,
    pub fill: Option<ColorArg>,
    pub stroke: Option<ColorArg>,
    pub stroke_width: Option<f32>,
    pub opacity: Option<f32>,
    pub layer: Option<E<Layer>>,
    pub corner_radius: Option<f32>,
    pub dash: Option<f32>,
    pub gap: Option<f32>,
    pub radius: Option<f32>,
    pub closed: bool,
    pub anchor: Option<E<Anchor>>,
    pub rotation: f32,
    pub scale: Option<f32>,
    pub font: Option<String>,
    pub weight: Option<u16>,
    pub fade: f32,
    pub time: f32,
}

// Stroke widths are world units, so the default is a fraction of a trap.
pub const DEFAULT_STROKE_WIDTH: f32 = 0.03;

impl ShapeOpts {
    /// The style of an outline shape (circle, line, polygon, arrow):
    /// transparent fill and a thin white stroke unless overridden.
    pub fn outline_style(&self) -> R<ShapeStyle> {
        self.style(None, Some(Color::WHITE), DEFAULT_STROKE_WIDTH, Layer::Default)
    }

    pub fn style(
        &self,
        fill: Option<Color>,
        stroke: Option<Color>,
        stroke_width: f32,
        layer: Layer,
    ) -> R<ShapeStyle> {
        let fill = opt_color(self.fill).or(fill).filter(|c| c.a > 0.0);
        let stroke_color = opt_color(self.stroke).or(stroke);
        let width = self.stroke_width.unwrap_or(stroke_width);
        let mut stroke = stroke_color.filter(|_| width > 0.0).map(|c| Stroke::new(c, width));
        if let Some(dash) = self.dash {
            let s = stroke.as_mut().ok_or_else(|| err("a dash needs a stroke"))?;
            s.dash = Some(DashPattern::new(dash, self.gap.unwrap_or(dash)));
        }
        Ok(ShapeStyle {
            fill,
            stroke,
            opacity: self.opacity.unwrap_or(1.0),
            layer: self.layer.map_or(layer, |l| l.0),
            label: None,
        })
    }

    /// A rectangle: `color` is a quick fill on the background layer, as in
    /// the Python `add_rect`; `fill`/`stroke` give full control.
    pub fn rect(&self, min: Vec3, max: Vec3) -> R<Shape> {
        let style = if self.fill.is_none() && self.stroke.is_none() {
            let c = opt_color(self.color).unwrap_or(Color::rgba(1.0, 1.0, 1.0, 0.1));
            self.style(Some(c), None, 0.0, Layer::Background)?
        } else {
            let width = if self.stroke.is_some() { DEFAULT_STROKE_WIDTH } else { 0.0 };
            self.style(None, None, width, Layer::Background)?
        };
        let mut shape = Shape::rect(min, max, style);
        if let (ShapeKind::Rect { corner_radius, .. }, Some(r)) = (&mut shape.kind, self.corner_radius) {
            *corner_radius = r;
        }
        Ok(shape)
    }

    pub fn circle(&self, center: Vec3, radius: f32) -> R<Shape> {
        Ok(Shape::circle(center, radius, self.outline_style()?))
    }

    pub fn line(&self, points: Vec<Vec3>) -> R<Shape> {
        let mut shape = Shape::line(points, self.outline_style()?);
        if let ShapeKind::Line { closed, .. } = &mut shape.kind {
            *closed = self.closed;
        }
        Ok(shape)
    }

    pub fn polygon(&self, vertices: Vec<Vec3>) -> R<Shape> {
        Ok(Shape { kind: ShapeKind::Polygon { vertices }, style: self.outline_style()?, visible: true })
    }

    pub fn arrow(&self, from: Vec3, to: Vec3) -> R<Shape> {
        Ok(Shape { kind: ShapeKind::Arrow { from, to }, style: self.outline_style()?, visible: true })
    }

    /// Text: white fill, no stroke, overlay layer unless overridden.
    pub fn text(&self, position: Vec3, text: &str) -> R<Shape> {
        let style = self.style(Some(Color::WHITE), None, 0.0, Layer::Overlay)?;
        Ok(Shape {
            kind: ShapeKind::Text {
                position,
                text: text.to_string(),
                anchor: self.anchor.map_or(Anchor::Center, |a| a.0),
                rotation: self.rotation,
                scale: self.scale.filter(|s| *s > 0.0).unwrap_or(DEFAULT_TEXT_SCALE),
                font: self.font.clone(),
                weight: self.weight.unwrap_or(DEFAULT_FONT_WEIGHT),
            },
            style,
            visible: true,
        })
    }
}

/// `{ duration, easing }` for scene animations.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TransitionOpts {
    pub duration: f32,
    pub easing: Option<E<Easing>>,
}

impl Default for TransitionOpts {
    fn default() -> Self {
        TransitionOpts { duration: 0.3, easing: None }
    }
}

impl TransitionOpts {
    pub fn transition(&self) -> Transition {
        Transition::new(self.duration, self.easing.map_or(Easing::CubicInOut, |e| e.0))
    }
}

/// A motion profile: a curve plus the budget that times the move.
///
/// `{ curve, velocity, acceleration, jerk, duration, coeffs }`; see the
/// `Profile` TypeScript type for the rules.
#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ProfileArg {
    pub curve: Option<String>,
    pub velocity: Option<f32>,
    pub acceleration: Option<f32>,
    pub jerk: Option<f32>,
    pub duration: Option<f32>,
    pub coeffs: Option<Vec<f32>>,
}

impl ProfileArg {
    pub fn profile(&self) -> R<Profile> {
        let pinned = |p: Profile| match self.duration {
            Some(d) => p.with_duration(d),
            None => p,
        };
        let v_max = || {
            self.velocity.filter(|v| *v > 0.0).ok_or_else(|| {
                err("this profile needs a positive `velocity` (its peak speed)")
            })
        };
        let c = curve(self.curve.as_deref(), self.coeffs.clone())?;
        Ok(pinned(match c {
            Curve::Linear => Profile::Linear { v_max: v_max()?, duration: None },
            Curve::StaPolynomial { coeffs } => Profile::StaPolynomial { coeffs, v_max: v_max()?, duration: None },
            Curve::ConstantJerk => {
                let budgets: Vec<CjBudget> = [
                    self.velocity.map(CjBudget::Velocity),
                    self.acceleration.map(CjBudget::Acceleration),
                    self.jerk.map(CjBudget::Jerk),
                ]
                .into_iter()
                .flatten()
                .collect();
                let [budget] = budgets[..] else {
                    return Err(err(
                        "a constantJerk profile needs exactly one of velocity, acceleration or jerk",
                    ));
                };
                Profile::ConstantJerk { budget, duration: None }
            }
        }))
    }
}

pub fn profile(v: &JsValue) -> R<Option<Profile>> {
    if v.is_undefined() || v.is_null() {
        return Ok(None);
    }
    arg::<ProfileArg>(v, "profile")?.profile().map(Some)
}

// Serde documents

/// A serde value as a plain object: keys in camelCase and every
/// `{ r, g, b, a }` colour as an `[r, g, b, a]` array.
pub fn to_js<T: Serialize>(v: &T) -> R<JsValue> {
    let mut json = serde_json::to_value(v).map_err(err)?;
    outgoing(&mut json);
    json.serialize(&serde_wasm_bindgen::Serializer::json_compatible()).map_err(err)
}

/// The reverse of [`to_js`]: camelCase keys to snake_case, colour arrays
/// and hex strings to colour objects.
pub fn from_js<T: DeserializeOwned>(v: &JsValue, what: &str) -> R<T> {
    let json = js_json(v, what)?;
    serde_json::from_value(json).map_err(|e| err(format!("invalid {what}: {e}")))
}

pub fn js_json(v: &JsValue, what: &str) -> R<serde_json::Value> {
    let mut json = json_value(v).map_err(|e| err(format!("invalid {what}: {e}")))?;
    incoming(&mut json);
    Ok(json)
}

fn camel(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut up = false;
    for c in s.chars() {
        if c == '_' {
            up = true;
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

fn snake(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn is_color_object(m: &serde_json::Map<String, serde_json::Value>) -> bool {
    m.len() == 4 && ["r", "g", "b", "a"].iter().all(|k| m.get(*k).is_some_and(|v| v.is_number()))
}

fn outgoing(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::Object(m) if is_color_object(m) => {
            *v = Value::Array(["r", "g", "b", "a"].iter().map(|k| m[*k].clone()).collect());
        }
        Value::Object(m) => {
            let old = std::mem::take(m);
            for (k, mut val) in old {
                outgoing(&mut val);
                // Enum variant names (`Gaussian`) stay as the core spells them.
                let key = if k.starts_with(|c: char| c.is_ascii_uppercase()) { k } else { camel(&k) };
                m.insert(key, val);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(outgoing),
        _ => {}
    }
}

// The theme and CCD documents hold no numeric 3- or 4-arrays other than
// colours, so reading those as colours is unambiguous there.
fn incoming(v: &mut serde_json::Value) {
    use serde_json::Value;
    let as_color = match &*v {
        Value::Array(a) if (a.len() == 3 || a.len() == 4) && a.iter().all(Value::is_number) => {
            serde_json::from_value::<ColorArg>(v.clone()).ok()
        }
        Value::String(s) if s.starts_with('#') => Color::parse_hex(s).map(ColorArg),
        _ => None,
    };
    if let Some(c) = as_color {
        let c = c.0;
        *v = serde_json::json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a });
        return;
    }
    match v {
        Value::Object(m) => {
            let old = std::mem::take(m);
            for (k, mut val) in old {
                incoming(&mut val);
                let key = if k.starts_with(|c: char| c.is_ascii_uppercase()) { k } else { snake(&k) };
                m.insert(key, val);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(incoming),
        _ => {}
    }
}

/// Overwrite the fields of `base` named in `patch` (both serde objects).
pub fn merge(base: &mut serde_json::Value, patch: serde_json::Value) -> R<()> {
    let (serde_json::Value::Object(b), serde_json::Value::Object(p)) = (base, patch) else {
        return Err(err("expected an options object"));
    };
    for (k, v) in p {
        if !b.contains_key(&k) {
            return Err(err(format!("unknown field {:?}", camel(&k))));
        }
        b.insert(k, v);
    }
    Ok(())
}

pub fn ser_err<T>(r: Result<T, impl fmt::Display>, what: &str) -> R<T> {
    r.map_err(|e| err(format!("{what}: {e}")))
}

/// A fade time: `0` (or less) means none.
pub fn fade(f: f32) -> Option<f32> {
    (f > 0.0).then_some(f)
}

/// A spawned rectangle: outline style (white stroke), as the other spawned
/// shapes.
pub(crate) fn spawn_rect(o: &ShapeOpts, min: &JsValue, max: &JsValue) -> R<Shape> {
    let mut shape = Shape::rect(point(min, "min")?, point(max, "max")?, o.outline_style()?);
    if let (ShapeKind::Rect { corner_radius, .. }, Some(r)) = (&mut shape.kind, o.corner_radius) {
        *corner_radius = r;
    }
    Ok(shape)
}
