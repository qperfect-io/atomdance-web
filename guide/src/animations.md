# Animations and sequences

A scene's animation is its **timeline**: a schedule of segments per
entity (moves, colour fades, spawns, gate fires …) and a **cursor**
into it. What you see is the authored scene with the timeline applied
up to the cursor. Seeking never changes the authored scene, so you can
scrub back and forth freely.

There are three ways to put things on the timeline:

1. **Sequences**: a list of instructions (move, pick up, sweep,
   barrier …) that works out the timing for you. The usual way.
2. **Timelines**: segments placed at explicit start times, for full
   control over timing and overlap.
3. **Scene `*At` calls** such as `moveIn`, `animateColor`,
   `turnOnAt`, `spawnAtomAt`: one operation starting at the cursor.

**Positions are physical.** Entities always travel along a motion
profile (constant-jerk by default), never a visual easing. Easing
(`"linear"`, `"cubicInOut"` (default), `"cubicIn"`, `"cubicOut"`,
`"step"`) applies only to colour, opacity, intensity and the camera.

## Sequences

A [`Sequence`](./api-reference.md) records instructions. Each entity
runs its own instructions one after another, on its own clock;
`barrier` and `wait` line entities up.

```js
import { Sequence } from "@qperfect/atomdance";

const seq = new Sequence(8.0);   // default peak speed: 8 units per time unit

seq.pickup(tw);                  // grab the atom under the tweezer
seq.moveTo(tw, 0, 0);            // carry it to (0, 0)
seq.release(tw);                 // let go
seq.barrier();                   // every entity waits here for the slowest
seq.move(tw, -4, 0);             // go 4 units left, empty

// A colour change on the atom, in parallel with the tweezer.
seq.animateColor(atomA, "#ff3300", { duration: 0.5 });
```

`move(entity, dx, dy)` is **relative**: it moves by that much from
where the entity is at that point of the sequence, so `move(tw, 0, 0)`
does nothing. `moveTo(entity, x, y)` goes to a position; the sequence
works out the displacement. `teleport` jumps without animating, and
`movePath(entity, points)` follows several points in one smooth
motion. A tweezer carries the atoms it holds.

`moveTo` cannot move an atom whose position is only known during
playback (bound to an AOD tone, or after a `pickup` earlier in the
sequence); `scene.append` throws in that case. Use `move` there.

### Appending and playing

`scene.append(seq)` compiles the sequence from where the timeline ends
and adds it to the timeline, so appended sequences chain. It starts no
clock and throws on a compile error.

```js
scene.append(seq);
scene.seek(scene.timelineDuration);   // show the end
```

With a canvas, `viewer.play(seq)` appends and starts playing. The
viewer advances the cursor every animation frame by itself:

```js
viewer.play(seq, { speed: 2 });   // twice the scene's own pace
viewer.pause();
viewer.seek(2.5);                 // pause and show t = 2.5
viewer.setSpeed(0.25);
viewer.resume();                  // at the end, plays again from t = 0
viewer.isPlaying;
```

The cursor and timeline are read from the scene:

```js
scene.cursor;               // current time
scene.timelineDuration;     // end time
scene.timelineProgress;     // 0..1
seq.duration(scene);        // how long seq would run, without appending it
```

`seek(t)` is a silent scrub. `advance(dt)` steps the cursor forward as
playback does and records the markers it crosses; `drainEvents()`
returns them:

```js
seq.mark("readout", { category: "measurement" });
// …
scene.advance(0.016);
for (const ev of scene.drainEvents()) console.log(ev.time, ev.label);
```

### Stepping through instructions

```js
scene.instructionStarts;        // start time of every instruction
scene.timelineStepStarts;       // start of every step (instructions that begin together)
scene.nextInstruction();        // first start after the cursor, or undefined
scene.prevInstruction();        // last start before the cursor
viewer.seek(scene.nextInstruction() ?? scene.timelineDuration);
```

### Ending a take

- `scene.stop()` makes what is on screen (the state at the cursor) the
  new authored scene and drops the timeline.
- `scene.commit()` does the same with the state at the end.
- `scene.resetPlayback()` drops the timeline and shows the authored
  scene as it was.

### Timing

A move takes as long as its profile needs for its distance. Pin a
duration, or pick another profile, per move:

```js
seq.move(tw, 5, 0, { profile: { acceleration: 4 } });                  // constant-jerk, acceleration-limited
seq.move(tw, 5, 0, { profile: { curve: "minJerk", velocity: 3 } });
seq.moveTo(tw, 0, 0, { profile: { velocity: 10, duration: 2 } });     // exactly 2 time units
seq.setDefaultProfile({ curve: "linear", velocity: 2 });               // for later moves
moveDuration(10, { curve: "linear", velocity: 5 });                    // 2, without a scene
```

`moveDuration` is a function exported by the package, next to the
classes.

The profile's `curve` is the shape of the move: `"constantJerk"` (the
default), `"linear"`, `"minJerk"`, `"smooth7"`, or `"staPolynomial"`
with its `coeffs`. The budget times it: a constant-jerk move takes one
of `velocity`, `acceleration` or `jerk`; the other curves take a peak
`velocity`.

A pinned duration too short for the profile's budget makes `append`
throw.

Gaps and barriers line entities up:

```js
seq.wait(atomA, 0.3);           // atomA idles 0.3 before its next instruction
seq.waitAll(0.3);               // everyone syncs, then idles 0.3
seq.barrier([a, b]);            // only a and b wait for each other
seq.barrier([a], [tw]);         // a waits until tw gets here; tw does not wait
```

### Tweezers, AODs and gates

```js
seq.turnOn(tw, 2, 0, { duration: 0.1 });   // the tweezer appears at (2, 0), fading in
seq.turnOff(tw);

seq.turnOn(aod, [0, 1, 2], [0]);           // an AOD with three x tones and one y tone
seq.aodPickup(aod);                        // its spots grab the atoms under them
seq.sweepX(aod, [1, 1, 1], 1.0);           // shift every x tone by 1 over 1 time unit
seq.aodRelease(aod);

seq.fireGate(cz, [[a, b]], { duration: 0.2 });   // outline a and b as one gate
```

### Camera

The camera centre, zoom and rotation each have their own clock, so a
pan and a zoom can run together:

```js
seq.moveCamera(2, 0, { duration: 1 });
seq.zoomCamera(3, { duration: 1 });
seq.rotateCamera(Math.PI / 6, { duration: 1, easing: "linear" });
```

## Lifetime

Every atom, trap and shape exists either at all times or from some
point of the timeline on:

- **add** (`scene.addAtom`, `addTrap`, `addRect` …): the scene owns
  it, and it exists from `t = 0`.
- **spawn** (`seq.spawnAtom`, `timeline.spawnAtom`, `scene.spawnAtomAt`
  …): the timeline owns it, and it exists from that point on. Give it
  its style, label and role in the spawn call. The call returns a
  handle with `spawned: true`, which works in timeline calls (moves,
  colour changes, `despawn`) but not in scene methods that read or
  edit an entity, since there is no entity before its spawn time.

And it goes away in one of these ways:

- **remove** (`scene.remove(atom)`): deleted at all times, as if it
  had never been added.
- **hide** (`seq.setVisibility(atom, false)`, `scene.setVisible`):
  still there, not drawn.
- **lose** (`seq.lose(atom)`, `scene.lose(atom)`): fades out at that
  point and is gone from then on, as an atom lost from its trap.
- **despawn** (`seq.despawn(entity)`, `scene.despawnAt`): goes away at
  that point. A spawned entity stops existing. One added with `add*`
  is hidden instead: it stays in the scene, and seeking back before
  that point shows it again.

```js
const ancilla = seq.spawnAtom(5, 5, { color: "#ff9933", label: "a1", fade: 0.3 });
seq.move(ancilla, -2, 0);
seq.despawn(ancilla, { fade: 0.3 });
seq.despawn(oldAtom);           // an added atom: hidden from here on
```

### Loss and heralds

`lose` shows an atom lost from its trap: it is dropped by whatever
carried it, stays where it was, fades out over `fade` (default 0.3) and
is hidden from then on. A **herald** flashes a ring on atoms, in the
theme's success colour or, with `success: false`, its failure colour,
for `duration` (default 0.5). Both record a `"measurement"` event, which
`drainEvents()` reports when playback crosses it.

```js
seq.herald([a, b]);                        // both loaded
seq.herald([c], { success: false });       // c failed
seq.lose(c, { fade: 0.5 });
```

`scene.lose(atom)` and `scene.herald(atoms)` do the same at the cursor.

## Timelines

A [`Timeline`](./api-reference.md) places each segment at an explicit
`start` for an explicit `duration`. Channels (motion, colour, opacity
…) are independent, but each holds one value at a time: a segment that
overlaps another on the same channel of the same entity throws. A gap
between segments is a wait.

```js
const tl = new Timeline();
tl.move(atom, 10, 0, { start: 0, duration: 2 });               // relative, pinned to 2
tl.animateColor(atom, "#ff0000", "#00ff00", { start: 0, duration: 1 });
tl.zoomCamera(20, 12, { start: 0.5, duration: 1.5 });
const late = tl.spawnAtom(0, 3, { time: 1, fade: 0.2 });
tl.despawn(late, { at: 2.5 });
tl.mark("done", { at: 2.5 });
scene.appendTimeline(tl);
```

Timeline moves pin their own duration, so they take a shape-only
`curve` (`"constantJerk"`, `"linear"`, `"minJerk"`, `"smooth7"`) rather
than a budgeted profile.

## Scene operations at the cursor

These add one operation starting at the cursor, on the same timeline:

```js
scene.moveIn(atom, 3, 0, { duration: 0.6 });       // to (3, 0)
scene.animateColor(atom, "#ff3333", { duration: 0.6 });
scene.animateOpacity(atom, 0.3);
scene.animateIntensity(tw, 0.4, { duration: 0.3, easing: "linear" });
scene.moveCamera(0, 0, { zoom: 4, duration: 0.8 });
scene.visibleAt(atom, false);
```

`scene.moveIn` goes **to** a position, while `seq.move` goes **by** a
displacement. For a group, `moveIn` takes a displacement: every
member moves by it together.

## Simulator trajectories

A simulator already knows where each atom is at each time step.
`scene.playTrajectory(doc)` turns those samples into motion on the
timeline, interpolated linearly between samples, with no motion
profile. The document is a JSON string or the parsed object:

```js
const report = scene.playTrajectory({
  schema_version: 1,
  units: { length: "µm", time: "µs" },
  trajectories: [
    // `key` is a handle's id; `name` matches an atom's or trap's label instead.
    { target: { kind: "Atom", key: atom.id }, times: [0, 1, 2], positions: [[0, 0, 0], [5, 0, 0], [5, 5, 0]] },
    { target: { kind: "Trap", name: "T1" },   times: [0, 2],    positions: [[3, 0, 0], [3, 4, 0]] },
  ],
  events: [{ time: 1.5, label: "readout", category: "Measurement" }],
});
report;   // { resolved: 2, unresolved: 0, warnings: [] }
```

Tracks only move entities that already exist. A track whose target is
not in the scene is skipped and listed in `warnings`; playing the rest
goes on. `events` (and `measurements`) become markers that
`drainEvents()` reports.

`scene.enableTrajectories(true)` draws a fading trail behind each atom
as it moves, whatever moves it.

## On-screen aids

These draw on top of the scene while it plays. They are scene settings,
saved with the document, and they show in `viewer.renderToBuffer`
images too (not in SVG exports).

### HUD

```js
scene.timeUnit = ["µs", 1];                          // the clock's unit
scene.setHudClock(true, { corner: "topLeft", decimals: 2, showTotal: true });
scene.setHudProgress(true, { thickness: 4 });         // a bar along the bottom edge
scene.setHudMinimap(true, { corner: "bottomRight", size: 160 });
scene.setHudGantt(true, { height: 90, window: 5 });   // the Gantt chart as a strip
scene.hud;                                            // what is shown, and how
scene.setHudClock(false);                             // hide one part again
```

Options left out keep their current value. The Gantt strip draws the
chart set with `scene.setGantt`; see [example 07](./examples.md#07-gantt).

### Path previews

`setPathPreview` draws the path of each upcoming move as a dashed line,
per kind of mover:

```js
scene.setPathPreview({ tweezers: true, aods: true, color: "#ffffff80", width: 0.04 });
scene.setPathPreview({ atoms: true, dash: null });   // solid lines, atoms only
scene.setPathPreview({});                             // none
```
