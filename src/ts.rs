// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

//! TypeScript declarations for the plain objects that cross the boundary:
//! handles, colours, enum names and option objects.

use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r##"
/**
 * A colour: `"#RRGGBB"`, `"#RRGGBBAA"`, `"#RGB"` or a preset name such as
 * `"red"`; a `0xRRGGBBAA` number; or `[r, g, b]` / `[r, g, b, a]` in `0..1`.
 */
export type Color = string | number | [number, number, number] | [number, number, number, number];
/** A colour as the library returns it: `[r, g, b, a]` in `0..1`. */
export type Rgba = [number, number, number, number];
/** A position: `[x, y]` or `[x, y, z]`. */
export type Point = [number, number] | [number, number, number];

/**
 * An atom. Returned by `scene.addAtom` (owned by the scene, exists at all
 * times) or by a `spawnAtom` call (`spawned: true`, exists only from its
 * spawn time on, and can only be used in timeline calls).
 */
export interface Atom { readonly kind: "atom"; readonly id: number; readonly spawned?: boolean }
/** A trap or tweezer (a `"dynamic"` trap). See {@link Atom} for `spawned`. */
export interface Trap { readonly kind: "trap"; readonly id: number; readonly spawned?: boolean }
/** A shape. See {@link Atom} for `spawned`. */
export interface Shape { readonly kind: "shape"; readonly id: number; readonly spawned?: boolean }
/** An AOD: a spot at each crossing of its x and y tones. */
export interface Aod { readonly kind: "aod"; readonly id: number }
/** A zone: a named region, usually holding a grid of traps. */
export interface Zone { readonly kind: "zone"; readonly id: number }
/** A gate type, fired on groups of atoms or traps. */
export interface Gate { readonly kind: "gate"; readonly id: number }
/** A group of atoms, tweezers or groups that move together. */
export interface Group { readonly kind: "group"; readonly id: number }
/** A role: a named atom style. */
export interface Role { readonly kind: "role"; readonly id: number }
/** A waypoint marker. */
export interface Waypoint { readonly kind: "waypoint"; readonly id: number }
/** An axis with ticks and labels. */
export interface Axis { readonly kind: "axis"; readonly id: number }
/** A scale bar. */
export interface ScaleBar { readonly kind: "scaleBar"; readonly id: number }
/** A grid of lines. */
export interface Grid { readonly kind: "grid"; readonly id: number }
/** Any handle. */
export type Handle = Atom | Trap | Shape | Aod | Zone | Gate | Group | Role | Waypoint | Axis | ScaleBar | Grid;

export type TrapKind = "static" | "dynamic";
export type Layer = "background" | "default" | "foreground" | "overlay";
export type Anchor = "center" | "topLeft" | "topRight" | "bottomLeft" | "bottomRight";
export type MarkerShape =
  | "circle" | "square" | "diamond" | "cross" | "ring" | "triangleUp" | "triangleDown"
  | "triangleLeft" | "triangleRight" | "thinDiamond" | "pentagon" | "hexagon" | "star"
  | "plus" | "x" | "octagon";
export type Easing = "linear" | "cubicInOut" | "cubicIn" | "cubicOut" | "step";
export type ZoneRole = "storage" | "entangling" | "readout" | "loading";
export type HudCorner = "topLeft" | "topRight" | "bottomLeft" | "bottomRight";
export type GateAnimation = "none" | "grow" | "bounce" | "pulse" | "ripple";
export type EventCategory = "marker" | "measurement" | "custom";
export type AxisKind = "horizontal" | "vertical" | "corner";
/** The shape of a move or sweep. `"staPolynomial"` takes its `coeffs`. */
export type Curve = "constantJerk" | "linear" | "minJerk" | "smooth7" | "staPolynomial";
/** A bundled theme. */
export type ThemeName =
  | "dark" | "light" | "tight_dark" | "tight_light" | "high_contrast" | "high_contrast_light"
  | "ccd_fluorescence" | "ccd_fluorescence_on_white" | "ccd_fluorescence_negative"
  | "ccd_emccd" | "ccd_emccd_on_white" | "ccd_emccd_negative";

/**
 * A motion profile: a `curve` and the budget that times the move.
 *
 * - `"constantJerk"` (the default curve) takes exactly one of `velocity`,
 *   `acceleration` or `jerk`;
 * - `"linear"`, `"minJerk"`, `"smooth7"` and `"staPolynomial"` take a peak
 *   `velocity`; `"staPolynomial"` also takes `coeffs`.
 *
 * `duration` pins the move's length; a duration too short for the budget
 * makes `scene.append` throw.
 *
 * ```js
 * seq.move(tw, 5, 0, { profile: { acceleration: 4 } });
 * seq.move(tw, 5, 0, { profile: { curve: "linear", velocity: 2, duration: 3 } });
 * ```
 */
export interface Profile {
  curve?: Curve;
  velocity?: number;
  acceleration?: number;
  jerk?: number;
  duration?: number;
  coeffs?: number[];
}

/** A label: its text, or the text with its look. */
export type Label = string | { text: string; color?: Color; scale?: number; anchor?: Anchor; offset?: [number, number] };

/** Atom style overrides. Fields left out come from the role, then the theme. */
export interface AtomStyleOptions {
  color?: Color;
  radius?: number;
  shape?: MarkerShape;
  opacity?: number;
  label?: Label;
  borderColor?: Color;
  borderWidth?: number;
  glow?: number;
  glowRadius?: number;
  glowCore?: number;
  emission?: number;
}

/** Trap style overrides. Fields left out come from the theme. */
export interface TrapStyleOptions {
  color?: Color;
  radius?: number;
  shape?: MarkerShape;
  opacity?: number;
  label?: Label;
  strokeWidth?: number;
  glow?: number;
  glowRadius?: number;
  glowCore?: number;
}

/**
 * Shape style. `strokeWidth` is in world units (default 0.03). `dash` (and
 * `gap`, default `dash`) dashes the stroke.
 */
export interface ShapeOptions {
  fill?: Color;
  stroke?: Color;
  strokeWidth?: number;
  opacity?: number;
  layer?: Layer;
  dash?: number;
  gap?: number;
}

/** Options of `addRect`: `color` is a quick fill; `fill`/`stroke` give full control. */
export interface RectOptions extends ShapeOptions {
  color?: Color;
  cornerRadius?: number;
}

/** Options of the text constructors. */
export interface TextOptions extends ShapeOptions {
  z?: number;
  anchor?: Anchor;
  rotation?: number;
  scale?: number;
  font?: string;
  weight?: number;
}

/** Options of `addAxis`. */
export interface AxisOptions {
  kind?: AxisKind;
  width?: number;
  height?: number;
  spacing?: number;
  relative?: boolean;
  color?: Color;
  strokeWidth?: number;
  tickLength?: number;
  tickSide?: number;
  labelDecimals?: number;
  layer?: Layer;
}

/** A scene animation's length and easing. `duration` defaults to 0.3. */
export interface TransitionOptions {
  duration?: number;
  easing?: Easing;
}

/** A displayed atom or trap style, every field filled in. */
export interface ResolvedStyle {
  color: Rgba;
  radius: number;
  shape: string;
  opacity: number;
  label: { text: string; color: Rgba; scale: number; anchor: string; offset: [number, number] } | null;
  glow: number;
  glowRadius: number;
  glowCore: number;
  /** Atoms only. */
  border?: { color: Rgba; width: number } | null;
  /** Atoms only. */
  emission?: number;
  /** Traps only. */
  strokeWidth?: number;
}

/** The camera, as `scene.camera` returns it. */
export type CameraState =
  | { mode: "orthographic"; center: [number, number]; zoom: number; rotation: number }
  | { mode: "perspective"; eye: [number, number, number]; target: [number, number, number]; up: [number, number, number]; fovY: number };

/** A timeline event crossed during playback. */
export interface TimelineEvent {
  time: number;
  label: string;
  category: EventCategory;
  target?: Atom | Trap | Shape;
}

/**
 * The theme: every default colour, radius and glow. Colours are `Rgba`.
 * Read it with `scene.theme`, edit fields and pass it to `setTheme`.
 */
export interface Theme {
  background: Rgba;
  trapColor: Rgba;
  tweezerColor: Rgba;
  atomColor: Rgba;
  [field: string]: unknown;
}

/** Which HUD parts are shown (`null` when hidden) and their settings. */
export interface Hud {
  clock: { corner: string; size: number; decimals: number; showTotal: boolean; color: Rgba | null } | null;
  progress: { top: boolean; thickness: number; color: Rgba | null } | null;
  minimap: { corner: string; size: number; color: Rgba | null; region: [[number, number], [number, number]] | null } | null;
  gantt: { top: boolean; height: number; window: number | null } | null;
}

/**
 * The fluorescence camera model, in physical units (1 world unit = 1 µm).
 * Each atom scatters `scatteringRate` photons/s for `exposure` s; the
 * objective (`numericalAperture`) collects them, `transmission` and
 * `quantumEfficiency` convert them; the PSF spreads them over sensor pixels
 * of `pixelPitch / magnification`; shot noise, `backgroundLevel` and the
 * sensor's noise are added; counts divided by `whiteLevel` (0 = auto) map to
 * the display.
 */
export interface CcdParams {
  wavelength: number;
  numericalAperture: number;
  magnification: number;
  transmission: number;
  /** Width (σ, µm) of a Gaussian spot; `null` for the diffraction PSF (default). */
  psfSigma: number | null;
  /** Zernike coefficients (waves), Noll indices 4 to 11. */
  aberrations: [number, number, number, number, number, number, number, number];
  focusZ: number;
  scatteringRate: number;
  exposure: number;
  sensor: "cmos" | "emccd";
  /** Mean gain of the EMCCD register. */
  emGain: number;
  pixelPitch: number;
  quantumEfficiency: number;
  readNoise: number;
  backgroundLevel: number;
  wellDepth: number;
  whiteLevel: number;
  /** `0` draws new noise each frame; any other value freezes it. */
  seed: number;
  background: "black" | "white";
  foreground: "red" | "green" | "blue" | "yellow" | "cyan" | "magenta" | "black" | "white";
  showTraps: boolean;
  invertColors: boolean;
}
"##;
