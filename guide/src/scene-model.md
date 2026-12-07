# Scene model

A [`Scene`](./api-reference.md) holds a camera, a theme and flat
collections of entities: **traps** (tweezers are dynamic traps),
**atoms** and **shapes**, plus first-class **objects**: AODs, zones,
gates, groups, roles, axes, scale bars, grids and waypoints. There is
no hierarchy.

A scene is only the model. It needs no canvas: create it with
`new Scene()`, and attach it to a canvas with a `Viewer` when you
want to see it.

## Handles

Every `add*` call returns a **handle**, a plain object naming what was
added:

```js
const scene = new Scene();
const trap  = scene.addTrap(0, 0);        // { kind: "trap", id: … }
const tw    = scene.addTweezer(2, 0);     // a trap with kind "dynamic"
const atom  = scene.addAtom(trap);        // { kind: "atom", id: … }, on the trap
const rect  = scene.addRect(-1, -1, 1, 1, { color: "#3366ff20" });
```

Handles have no methods. Scene methods are named after a verb and take
any handle the verb applies to:

```js
scene.setColor(atom, "#ff8800");
scene.setColor(tw, "#ff66aa");
scene.setPosition(trap, 0, 1);
scene.setVisible(rect, false);
scene.position(atom);          // [x, y, z]
scene.remove(atom);
```

A handle of a kind the method does not take throws an `Error` that
says what it expected (`expected a shape handle, got an atom handle`).
Methods that only exist for one kind say so in their name:
`trapKind(trap)`, `setFill(shape, …)`, `zoneTrapCount(zone)`.

Handles are valid as long as their entity exists, including across
`snapshot`/`restore` and `toDocument`/`loadInto`. They are plain data:
store them, compare them by `kind` and `id`, or send them as JSON.

## Colours

Anywhere a colour is taken, it can be:

- a hex string: `"#RRGGBB"`, `"#RRGGBBAA"` or `"#RGB"`, or a preset
  name such as `"red"`;
- a `0xRRGGBBAA` number;
- an array `[r, g, b]` or `[r, g, b, a]` of floats in `0..1`.

Colours read back from the scene are `[r, g, b, a]` arrays.

## Traps

A **trap** is an optical potential: `"static"` (the default) or
`"dynamic"`, a tweezer that can move, pick up and release atoms.

```js
scene.setStyle(tw, {
  color: "#ff66aa",
  radius: 0.35,
  glow: 0.12,
  glowRadius: 1.6,
  glowCore: 0.3,
  label: { text: "A1", scale: 0.22, anchor: "topLeft", offset: [0.1, 0.3] },
});
```

Style fields are overrides: those left out come from the theme, so
switching theme restyles them. `scene.style(trap)` returns the
displayed style with every field filled in.

## Atoms

An **atom** is a particle. The scene does not link atoms to traps; it
draws what you tell it. A sequence carries an atom with a tweezer.

```js
scene.setStyle(atom, {
  color: "#7aa8ff",
  radius: 0.18,
  borderColor: "#ffffff",
  borderWidth: 0.04,
  glow: 0.08,
  label: "q0",
});
```

A **role** is a named atom style. Atoms given a role take its fields
unless they set their own:

```js
const ancilla = scene.addRole("ancilla", { color: "#ff9933" });
scene.setRole(atom, ancilla);
```

## Shapes

**Shapes** are annotations: rectangles, circles, polygons, lines,
text and arrows. Each sits on one of four draw-order layers
(`"background"`, `"default"`, `"foreground"`, `"overlay"`).

```js
// A quick translucent fill on the background layer.
scene.addRect(-4, -2, 4, 2, { color: "#ffffff10" });
// An outlined, dashed, rounded rectangle.
scene.addRect(-3, -1, 3, 1, { stroke: "#ffffff80", strokeWidth: 0.03, dash: 0.2, cornerRadius: 0.2 });
// A filled triangle in front of the atoms.
scene.addPolygon([[-3, -1], [0, 1], [3, -1]], { fill: "#2aff2a33", stroke: "#2aff2a", layer: "foreground" });
scene.addText(0, 2.5, "storage", { scale: 0.4 });
scene.addArrow([0, 0], [2, 1]);
```

Change a shape later with `setFill`, `setStroke`, `setOpacity`,
`setDash`, `setCornerRadius` and `setFont`.

## Camera

```js
scene.setCameraOrtho(0, 0, { zoom: 8 });   // looking down at (0, 0), 8 units tall
scene.fitToContent(1.0);                   // frame everything, 1 unit of margin
scene.setCameraPerspective([0, -12, 10]);  // a 3D view, looking at the origin
scene.camera;                              // { mode: "orthographic", center, zoom, rotation }
```

`scene.moveCamera(x, y, { zoom, duration })` animates the camera on
the timeline from the cursor on.

## Themes and the camera image

A theme bundles the background and the default look of traps, atoms
and zones:

```js
scene.applyTheme("light");    // and clear per-entity overrides
scene.setTheme("tight_dark"); // keep overrides
const t = scene.theme;        // the theme as an object
t.atomColor = [1, 0.5, 0, 1];
scene.setTheme(t);            // a custom theme
```

Bundled themes: `"dark"` (the default), `"light"`, `"tight_dark"` and
`"tight_light"` (for publication figures), `"high_contrast"`,
`"high_contrast_light"`, and the `ccd_*` themes, which switch to the
camera image below.

### Camera image (CCD mode)

`scene.setCcd(params)` draws the scene as a fluorescence camera sees
it. The image is computed from physical parameters: each atom scatters
photons for the exposure time, the objective collects them, the
diffraction pattern (with optional Zernike aberrations, and defocus for
atoms off the focal plane) spreads them over the sensor pixels, and
shot noise, background and the sensor's own noise are added. Each call
starts from the default camera (rubidium, NA 0.5, a qCMOS sensor), and
the parameters given replace its fields:

```js
scene.setCcd({
  exposure: 0.05,      // 50 ms
  focusZ: 2.0,         // focal plane at z = 2 µm; atoms elsewhere blur
  sensor: "emccd",     // an EMCCD instead of the qCMOS
  emGain: 1000,
  seed: 7,             // freeze the noise
  showTraps: true,     // draw trap outlines over the image
  foreground: "cyan",  // colour of the photons
});
scene.isCcd;           // true
scene.ccdParams();     // every parameter in effect
scene.setSchematic();  // back to the vector view
```

The `CcdParams` type lists every parameter with its unit. With
`seed: 0` (the default) the noise changes on every frame, as a live
camera's would. SVG export always draws the schematic view.

`setCcd` changes how this scene draws, not the scene itself: documents,
frames and `restore` do not keep it. To save a scene that opens as a
camera image, use one of the `ccd_*` themes, which carry their own
camera parameters (`scene.applyTheme("ccd_emccd")`).

## Units

World units are micrometres by convention. `scene.lengthScale` sets
micrometres per world unit (scale bars and axes label lengths with it),
`scene.timeUnit` names the time unit and its length in microseconds
(`["µs", 1]`, shown by the HUD clock and the Gantt chart), and
`scene.timeScale` sets how many scene time units play per wall-clock
second: a 10 µs protocol with `timeScale = 5` plays in two seconds.

## Selection and picking

The selection is a set of atoms and traps drawn with a ring:

```js
scene.select(atom);
scene.toggleSelect(trap);
scene.isSelected(atom);   // true
scene.selected;           // [atom, trap]
scene.clearSelection();
```

`scene.pick(x, y, radius)` returns the entities near a world point,
closest first, and `scene.nearestAtom(x, y)` the closest atom. A
`Viewer` does the same from canvas pixels (`viewer.pick(px, py)`).

## Trajectories

Record each atom's path during playback and draw it as a fading trail:

```js
scene.enableTrajectories(true);
// … play a sequence …
scene.clearTrajectories();
```
