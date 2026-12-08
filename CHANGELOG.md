# Changelog

All notable changes to `@qperfect/atomdance` (the atomdance WebAssembly bindings)
are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/),
and the project adheres to [Semantic Versioning](https://semver.org/).

## [1.0.1] - 2026-12-08

### Changed
- Built on atomdance-rs v1.0.1. The package is published to npm from GitHub
  Actions with Trusted Publishing. No change to the API.

## [1.0.0] - 2026-12-07

### Changed
- First stable release, built on atomdance-rs v1.0.0 from crates.io. From here
  on, breaking changes to the JavaScript API come only with a new major
  version.
- AtomDance is open source under the Apache-2.0 licence.
- The package is renamed `@qperfect/atomdance` (was `@atomdance/core`) and
  installs from npm with `npm install @qperfect/atomdance`.

## [0.14.1] - 2026-12-06

### Added
- `embed.js` players keep their final size from page load and show a loading
  spinner until the animation is ready, so the page no longer shifts.

### Changed
- Built on atomdance-rs v0.24.1: every group a gate fire acts on is labelled
  with the gate's name, and translucent dashed strokes no longer overlap
  inside a dash.

## [0.14.0] - 2026-12-03

The API is rebuilt on the vocabulary and model of the Python wrapper: new
class names, handles instead of entity ids, and the canvas moves from the
scene to a new `Viewer`. The old `Js*` classes remain, unchanged and
deprecated, and will be removed in the next release. The migration table
below maps the old names to the new ones.

### Added
- `Scene` is a pure model, created with `new Scene()`: no canvas, no GPU, so
  it also runs in Node. `Viewer` (`await Viewer.create(canvas, scene)`)
  draws it, runs its own `requestAnimationFrame` loop while playing, takes
  mouse input and raises events, including a new `"frame"` event after each
  frame drawn while playing.
- The `Viewer` keeps its own view: pan, zoom and `viewer.fit()` no longer
  edit the scene camera, so they survive seeking and playback.
  `viewer.resetView()` returns to the scene camera. An exception thrown by
  an event handler is logged to the console.
- Handles: `add*` and `spawn*` return plain objects such as
  `{ kind: "atom", id: 3 }` (`spawned: true` for timeline-owned entities),
  typed in TypeScript (`Atom`, `Trap`, `Shape`, `Aod`, `Zone`, `Gate`,
  `Group`, `Role`, `Waypoint`, `Axis`, `ScaleBar`, `Grid`). Scene methods
  named after a verb take any handle the verb applies to and throw a clear
  `Error` for one it does not.
- Colours accept `"#RRGGBB[AA]"`, `"#RGB"`, a preset name, a `0xRRGGBBAA`
  number, or `[r, g, b(, a)]` everywhere.
- Options are one trailing object; a misspelt option name throws.
- `Timeline`: a schedule built segment by segment, appended with
  `scene.appendTimeline`.
- Sequences: `moveTo` (absolute target), `movePath`, `moveX`/`moveY`,
  `teleport`, `turnOn`/`turnOff` for tweezers and AODs, `sweep`,
  `bindTone`, `aodPickup`, `mark`, `barrier(entities, after)`,
  `spawnAtom`/`spawnTrap`/`spawnShape*`, `despawn` (a scene-owned entity is
  hidden from that point), `setVisibility`, `lose`, `herald`, `fireGate`,
  motion profiles as `{ curve, velocity | acceleration | jerk, duration }`,
  and `moveDuration(distance, profile)`.
- Scene: spawn and despawn at the cursor, gates, roles, groups, lose and
  herald, first-class zones with roles, axes, scale bars, grids, waypoints,
  shape dash, corner radius and font, the perspective camera, CCD
  parameters (`setCcd`, `ccdParams`), custom themes (`theme`, `setTheme`
  with an object), path preview, gate animation, HUD options, instruction
  stepping (`instructionStarts`, `timelineStepStarts`, `nextInstruction`,
  `prevInstruction`), `stop` (keep the state at the cursor), resolved
  style read-back (`style`), and the queries `atoms`, `traps`,
  `atomsInside`, `atomsOutside`, `trapsOutside`.
- `Document`: `fromScene`, `clone`, `loadInto`, `toScene`, and the metadata
  as properties.
- `Document.fromBytes` reads a saved file's bytes in either format, picked
  from the content, so a file opens whatever its extension.
- `npm test`: a Node smoke test of the model API.
- `Viewer.create(canvas, scene, { autoResize, input })`: `autoResize` keeps
  the canvas's drawing buffer at its CSS size in device pixels, following
  layout and `devicePixelRatio` changes; `input` listens to the canvas's
  pointer and wheel events (primary pointer only) and sets the canvas's
  `touch-action` to `none`. Both are off by default. With either on, the
  viewer stays alive until `viewer.detach()` or `free()`, which remove the
  listeners. A cancelled pointer ends a drag without a click. After a panic
  the listeners stop calling into the module. A new `"viewChange"` event fires when the user
  pans or zooms.

### Changed
- Built against the atomdance-rs revision that adds `Sequence::move_*_to`,
  unified lifetimes and the instruction-stepping read APIs.
- Enumerations are strings (`"dynamic"`, `"topLeft"`, `"cubicInOut"`,
  `"light"`) instead of integers.
- Properties of the Python wrapper are getters: `scene.cursor`,
  `timelineDuration`, `hasTimeline`, `atomCount`, `lengthScale`,
  `timeScale`, `timeUnit` …
- Colours read back are `[r, g, b, a]` arrays.
- `viewer.fit()` frames the content for the canvas aspect, so a wide figure
  fits a landscape canvas edge to edge instead of inside a square.
- Theme names are resolved by atomdance-scene's `Theme::by_name`; the names
  and aliases are unchanged.
- Pan and zoom honour a rotated camera.
- The examples size the canvas and take input through the new `Viewer`
  options, so they follow window resizes.

### Deprecated
- `JsScene`, `JsSequence`, `JsDocument`, `JsSnapshot`, `JsZone` and
  `JsGanttView` work as before. Each is marked `@deprecated` in the typings
  and logs one console warning the first time it is constructed. They will
  be removed in the next release.
- With no counterpart in the new API: the client-side `JsZone` and its
  label, padding, tint and area helpers (zones are the core's first-class
  objects), `createZoneEmpty`, `setLengthUnit`, the free-direction
  `createAxis`, `JsSequence.length`, and CSS colour names other than the
  presets.
- The old Gantt chart types are renamed `JsGantt`, `JsGanttLane`,
  `JsGanttOp` and `JsGanttColor`, as used by `JsScene.gantt`,
  `JsScene.setGantt` and `JsGanttView.setChart`. `Gantt`, `GanttLane`,
  `GanttOp` and `GanttColor` are the new API's types, whose colours take
  any `Color`.

### Fixed
- `viewer.renderToBuffer` returns RGBA bytes when the canvas uses a BGRA
  format (typical on Windows and macOS). It used to return them in the
  canvas byte order.

### Migration

| Old | New |
|-----|-----|
| `JsScene.create(canvas)` | `new Scene()` + `await Viewer.create(canvas, scene)` |
| `tickAndRender(t)` loop | none: the viewer runs its own loop; `viewer.render()` when paused |
| `scene.play(seq, speed)` | `viewer.play(seq, { speed })` |
| `scene.pause/resume/setSpeed/isPlaying()` | `viewer.pause/resume/setSpeed`, `viewer.isPlaying` |
| `scene.render/resize/renderToBuffer` | `viewer.render/resize/renderToBuffer(w, h, { background })` |
| `scene.on/off`, `handleMouse*`, `handleWheel` | same names on `viewer` |
| event args `(entityType, id, …)` | `(entity, …)`, a handle |
| `scene.pick(x, y, r)` (world) | `scene.pick(x, y, r)`; `viewer.pick(px, py)` for canvas pixels |
| `scene.screenToWorld(sx, sy)` | `viewer.screenToWorld(px, py)` |
| `JsSnapshot` | `Frame` |
| `JsDocument` | `Document` |
| `JsSequence` | `Sequence` |
| `JsGanttView` | `GanttView` |
| `scene.loadDocument(doc)` | `doc.loadInto(scene)` |
| `doc.metadata()` / `setMetadata({…})` | `doc.title`, `author`, `lengthUnit`, `createdAt`, `appVersion`, `formatVersion` |
| `toJsonPretty()` | `toJson({ pretty: true })` |
| `addTrap(x, y, kind)` | `addTrap(x, y, { kind: "dynamic" })` or `addTweezer(x, y)` |
| `addRect(…, r, g, b, a)` and other `add*` colour floats | colour in the options: `{ color }`, `{ fill, stroke }` |
| `removeAtom/removeTrap/removeShape/removeAod(id)` | `remove(handle)` |
| `setAtomPosition/setTrapPosition` | `setPosition(entity, x, y)` |
| `getAtomPosition/getTrapPosition` | `position(entity)` |
| `setAtomColor(id, r, g, b, a)`, `aodSetColor` | `setColor(entity, color)` |
| `getAtomColor` | `color(entity)` |
| `setAtomVisible/setTrapVisible/setShapeVisible`, `aodSetVisible` | `setVisible(entity, visible)` |
| `setAtomStyle/setTrapStyle` | `setStyle(entity, style)` |
| `getAtomStyle/getTrapStyle` | `style(entity)` (resolved) |
| `setAtomLabel/setTrapLabel` | `setLabel(entity, label)` |
| `setShapeFill/setShapeStroke/setShapeOpacity/setShapeStyle` | `setFill`, `setStroke`, `setOpacity`, `setDash` |
| `moveAtomIn/moveTrapIn` (scene) | `moveIn(entity, x, y, { duration })` |
| `animateAtomColor`, `animateAodColor` | `animateColor(entity, color, { duration, easing })` |
| `animateAtomOpacity` | `animateOpacity(atom, opacity, { duration, easing })` |
| `animateTrapIntensity` | `animateIntensity(trap, intensity, { duration, easing })` |
| `animateCamera(x, y, zoom, d, e)` | `moveCamera(x, y, { zoom, duration, easing })` |
| `setCamera(x, y, zoom, rotation)` | `setCameraOrtho(x, y, { zoom, rotation })` |
| `setDrawMode(0 / 1)` | `setSchematic()` / `setCcd(params)` |
| `applyTheme(id)`, `setTheme(id)` | `applyTheme(name)`, `setTheme(name or theme object)` |
| `setLengthScale/getLengthScale` | `lengthScale` property |
| `setTimeScale/timeScale()` | `timeScale` property |
| `setTimeUnit(label, us)/timeUnit()` | `timeUnit = [label, us]` property |
| `setHudClock(on, corner)` etc. | `setHudClock(on, { corner, … })`; `setHudGantt(on, { top, height, window })` |
| `select/deselect/toggleSelect/isSelected(type, id)` | same names, `(entity)` |
| `atomsOutsideRect/trapsOutsideRect` | `atomsOutside/trapsOutside` |
| `cursor()`, `timelineDuration()`, `timelineProgress()`, `hasTimeline()`, `isAnimating()`, `atomCount()`, `trapCount()`, `aodCount()`, `gantt()`, `hud()` | properties of the same names |
| `timelineKeyframes()` | `timelineStepStarts` |
| `sequenceDuration(seq)` | `seq.duration(scene)` |
| `createAodGrid(xs, ys, style)`, `addAod(x, y, xs, ys, r, g, b, a)` | `addAod(xTones, yTones, { anchor, color })` |
| `aodSetEnabled/aodSetTones` | `setEnabled(aod, on)`, `setTones(aod, xs, ys)` |
| `aodTurnOnAt/aodTurnOffAt/aodVisibleAt` | `turnOnAt(aod, xs, ys, { duration })`, `turnOffAt(aod, { duration })`, `visibleAt(entity, visible)` |
| `createZoneGrid(name, …)` / `createZoneFromTraps` | `addZoneGrid(min, max, cols, rows, { name, color })` / `addZoneFromTraps(traps, { name, color })` |
| `zone.cols`, `zone.rows`, `zone.trapCount`, `zone.setColor` | `scene.cols(zone)`, `rows(zone)`, `zoneTrapCount(zone)`, `setColor(zone, c)` |
| `createAxis(x, y, dx, dy, len, spacing, opts)` | `addAxis(x, y, { kind, width, height, spacing, … })` |
| `createScaleBar(x, y, len, opts)` | `addScaleBar(x, y, len, opts)` |
| `createTrapArray([x0, y0, x1, y1, …], kind, style)` | `createTrapArray([[x0, y0], [x1, y1]], { kind })` |
| `seq.moveTweezer/moveAtom/moveTrap(id, dx, dy, v)` | `seq.move(entity, dx, dy, { profile })` (relative) |
| `seq.moveTweezerIn/moveAtomIn/moveTrapIn(id, dx, dy, d)` | `seq.move(entity, dx, dy, { profile: { velocity, duration: d } })` |
| `seq.moveTweezerWithProfile(id, dx, dy, kind, coeffs)` | `seq.move(entity, dx, dy, { profile: { curve, … } })` |
| `seq.teleportTweezer`, `seq.placeAtom` | `seq.teleport(entity, x, y)` |
| `seq.pickup(tw, atom)` | `seq.bind(atom, tw)`, or `seq.pickup(tw)` for the atom under the tweezer |
| `seq.drop(tw)` | `seq.release(tw)` |
| `seq.aodPickup(aod, xi, yi, atom)` | `seq.bindTone(atom, aod, xi, yi)` |
| `seq.aodDrop(atom)` | `seq.unbind(atom)` or `seq.aodRelease(aod)` |
| `seq.aodSweepX/aodSweepY/aodSweep(aod, …, d, kind)` | `seq.sweepX/sweepY/sweep(aod, …, d, { curve })` |
| `seq.aodTurnOn/aodTurnOff` | `seq.turnOn(aod, xs, ys, { duration })`, `seq.turnOff(aod, { duration })` |
| `seq.setColor/setOpacity/setIntensity(id, v, d)` | `seq.animateColor/animateOpacity/animateIntensity(entity, v, { duration })` |
| `seq.setCameraCenter/setCameraZoom/setCameraRotation` | `seq.moveCamera/zoomCamera/rotateCamera(…, { duration, easing })` |
| `seq.wait(type, id, d)` | `seq.wait(entity, d)` |
| `seq.setDefaultProfile(kind, coeffs)` | `seq.setDefaultProfile({ curve, … })` |

## [0.13.0] - 2026-11-26

### Added
- WebGL2 fallback: `JsScene.create` renders with WebGL2 when the browser has no
  WebGPU adapter, instead of rejecting. The backend in use is logged to the
  console. The package grows by about 2.7 MB (the GL backend).
- `JsGanttView`: the Gantt chart as HTML elements in the page, next to the
  canvas, as an alternative to the HUD strip. It takes the chart as data
  (`setChart(scene.gantt(), duration)`) and the playback time (`setTime`),
  marks the running operations, shows details on hover, and calls `onSeek` when
  the chart is clicked or a focused bar gets Enter or Space. Styled with CSS
  (`ad-gantt-*` classes and custom properties). TypeScript type
  `GanttViewOptions`.
- Example `08_gantt_view.html`.

### Changed
- Built on atomdance-rs v0.22.0: loads document format v8 files, including
  gates that name atoms.

### Fixed
- `renderToBuffer` no longer blocks waiting for the GPU; it polls and yields to
  the browser until the readback is ready, which WebGL2 requires.
- Calling the scene while `renderToBuffer` is in flight no longer throws
  "recursive use of an object". The frame is drawn when `renderToBuffer` is
  called and only the readback is awaited, so a `requestAnimationFrame` loop
  keeps running during an export (#1).
- Atoms and traps draw again under WebGPU in Chrome and Edge (atomdance-rs
  circle shader fix).

## [0.12.0] - 2026-11-08

### Added
- `gantt`, `setGantt`, `ganttLaneColor`: attach a Gantt chart (lanes of timed
  operations with title, description and colours) to the scene. It is saved
  with the document. TypeScript types `Gantt`, `GanttLane`, `GanttOp`.
- `setHudGantt`: draw the chart as a HUD strip, whole or as a scrolling window;
  `hud()` reports it as `gantt`.
- `timeUnit`, `setTimeUnit`: the scene's time-unit label.
- Example `07_gantt.html`.

### Changed
- Built on atomdance-rs v0.19.1: documents in format v6, which carry the
  Gantt chart, load and render.

## [0.11.0] - 2026-11-06

### Added
- `hud()`, `setHudClock`, `setHudProgress`, `setHudMinimap`: show or hide the
  clock, progress bar and minimap drawn over the scene.

### Changed
- Built on atomdance-rs v0.18.0 (wgpu 30, glam 0.34), so documents saved by
  v0.16 to v0.18 render, including HUD, roles, loss/herald and gate animation.
  Timeline segment times are exact on long programs.
- `JsZone.bounds` and `contains` use the trap extent grown by the padding.

## [0.10.0] - 2026-09-25

### Changed

- Updated to atomdance-rs v0.15.0 (from v0.13.1, five releases). Scenes with
  AOD smart pickups now seek quickly (a seek no longer grows with the cube of
  the number of pickup cycles); the earlier releases bring selective barriers,
  an authored base keyed by live entity ids (a removed entity no longer returns
  when a document is reloaded) and Vulkan drivers found on NixOS. v0.13.1 itself
  brought AOD spot styling and a standalone-compilable C ABI header.

- **Playback API renamed to match the Python and Julia wrappers.** The scene's
  cursor verbs and transport controls now share their names across all three
  wrappers (the canvas plays the role the `Viewer` does elsewhere):
  `seekTimeline` → `seek`, `pauseTimeline` → `pause`, `resumeTimeline` →
  `resume`, `setTimelineSpeed` → `setSpeed`, `isTimelinePlaying` → `isPlaying`,
  and `stopTimeline` → `resetPlayback` (its duplicate is removed).
- `play(seq, speed, paused)` is now `play(seq, speed?)` — it appends and starts
  playing at `speed` (default `1×`), and throws on a compile error instead of
  returning an error string.
- `timelineProgress` now reports normalised progress in `[0, 1]`; read the
  playhead in seconds with `cursor`.

### Added

- `append(seq)` — extend the schedule without starting the clock (the paused
  counterpart of `play`).
- `advance(dt)` — a time-scaled playback step that fires crossed events, for
  host-driven loops (the raw scene verb behind `tickAndRender`).
- `drainEvents()` — the timeline events crossed since the last call.
- `playTrajectory(json)` — replay a sampled trajectory document (simulator
  output).
- `timeScale` / `setTimeScale` — the scene-time-per-wall-second playback scale.
- `JsSequence.aodSweep(aod, dx, dy, duration, profile)` — sweep an AOD's x- and
  y-tones together, so a diagonal move is one straight line taking one
  duration instead of `aodSweepX` followed by `aodSweepY`. An empty array keeps
  an axis still.

### Fixed

- The AOD guide section, the API-reference class table and the `03_aod`
  example described a removed grid API (`createAod`, `JsAodArray`,
  `moveXTone`, `pickupRow`); the example threw on load. They now use the
  tone-based AOD (`createAodGrid`, `aodSweepX`, `aodSweep`, `aodPickup`).

## [0.9.0] - 2026-07-14

### Changed

- Updated to atomdance-rs v0.12.0, whose scene is now a pure function of its
  cursor. The WASM bindings own the playback transport (speed + play/pause)
  internally and drive the scene with `seek`/`advance`; the JavaScript API
  (`play`, `tickAndRender`, `pauseTimeline`, `seekTimeline`, `setTimelineSpeed`,
  …) is unchanged.

## [0.8.0] - 2026-06-25

Built against atomdance-rs v0.10.0.

### Changed

- **AOD is a drawn overlay, not a trap manager.** `JsAodArray` is removed; create
  AODs with `Scene.addAod(...)`, returning a first-class `Aod` (tone-defined
  spots). Tones, enable/visibility, colour, and timeline turn on/off act on the
  AOD handle (`aodSetTones`, `aodSetEnabled`, `aodTurnOnAt`, …).
- Adopted the atomdance-rs v0.10.0 scene model (first-class scene objects).

## [0.7.1] - 2026-06-14

First published release. Built against atomdance-rs v0.9.0.

### Changed

- **Positions are physical.** `animateAtomPosition` and `animateTrapPosition`
  are replaced by `moveAtomIn` / `moveTrapIn`, which move an entity to a target
  over a fixed duration along a constant-jerk profile. Easing now applies only
  to visual properties (colour, opacity, intensity, camera).
- Adopted the atomdance-rs v0.9.0 scene model (`Frame`, the Timeline-as-Tracks
  schedule, physical motion profiles).

### Added

- Scene: `animateAtomOpacity`, `commit`, `cursor`, `sequenceDuration`,
  `timelineKeyframes`.
- Sequence: `moveTweezerIn`, `moveAtomIn`, `moveTrapIn`, `wait`, `waitAll`.
