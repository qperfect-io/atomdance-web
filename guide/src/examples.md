# Examples

The `examples/` directory of the repository holds runnable HTML pages,
one self-contained file each. Build the package with `npm run build`
(which also copies `embed.js` into `pkg/`), serve the repository root
with any static server, for example `python3 -m http.server 8000`, and
open `http://localhost:8000/examples/`.

| File                               | Demonstrates                                         |
|------------------------------------|------------------------------------------------------|
| [`01_hello.html`](#01-hello)       | Scene, Viewer options, mouse input and clicks        |
| [`02_pickup.html`](#02-pickup)     | A `Sequence`: pickup, `moveTo`, release, playback    |
| [`03_aod.html`](#03-aod)           | AOD tone sweeps carrying atoms, incl. a diagonal     |
| [`04_zones.html`](#04-zones)       | Zones with roles, axis, scale bar, camera image (CCD) |
| [`05_export.html`](#05-export)     | SVG download + offscreen PNG readback                |
| [`06_document.html`](#06-document) | Save and load a `.adm.json` document file            |
| [`07_gantt.html`](#07-gantt)       | A Gantt chart of the program, drawn as a HUD strip with a clock |
| [`08_gantt_view.html`](#08-gantt-view) | The same chart as HTML next to the canvas, styled with CSS |
| [`09_embed.html`](#09-embed)       | The `embed.js` player, fed a document built in the page |

The snippets below are abbreviated; each linked file has the full
listing with comments.

## 01 Hello

Five atoms on five traps and a tweezer; clicking an atom recolours it.

```js
const scene = new Scene();
for (let i = 0; i < 5; i++) scene.setLabel(scene.addAtom(scene.addTrap(i * 2 - 4, 0)), String(i + 1));
scene.addTweezer(-6, 0);
scene.fitToContent(1.0);

const viewer = await Viewer.create(canvas, scene, { autoResize: true, input: true });
viewer.on("entityClick", (entity) => {
  if (entity.kind === "atom") { scene.setColor(entity, "#ffaa33"); viewer.render(); }
});
```

## 02 Pickup

A tweezer jumps onto an atom, picks it up, carries it to the origin and
lets go.

```js
const tw   = scene.addTweezer(-4, 0);
const atom = scene.addAtom(3, 0);

const seq = new Sequence(6.0);
seq.teleport(tw, 3, 0);
seq.pickup(tw);
seq.moveTo(tw, 0, 0);       // to the origin; seq.move(tw, dx, dy) would go by a distance
seq.release(tw);
viewer.play(seq);
```

## 03 AOD

A 4 × 3 AOD carries two atoms: its columns spread apart, then the
whole array moves diagonally in one straight sweep.

```js
const aod = scene.addAod([-3, -1, 1, 3], [-2, 0, 2], { color: "#77c6ff" });
const a = scene.addAtom(-3, -2);   // on crossing (0, 0)
const b = scene.addAtom(3, 2);     // on crossing (3, 2)

const seq = new Sequence(5.0);
seq.bindTone(a, aod, 0, 0);
seq.bindTone(b, aod, 3, 2);
seq.sweepX(aod, [-1, -0.5, 0.5, 1], 1.0);                     // spread the columns
seq.sweep(aod, [2, 2, 2, 2], [1, 1, 1], 1.0, { curve: "minJerk" }); // diagonal
seq.aodRelease(aod);
viewer.play(seq);
```

## 04 Zones

Two zones with roles, an axis and a scale bar, drawn as a fluorescence
camera image.

```js
const storage = scene.addZoneGrid([-5, -1], [5, 1], 11, 3, { name: "Storage", color: "#5aa8ff" });
scene.setRole(storage, "storage");
scene.addZoneGrid([7, -1], [11, 1], 5, 3, { name: "Readout", color: "#ff8855" });
scene.addAxis(-6, -2, { kind: "horizontal", width: 18, spacing: 2 });
scene.addScaleBar(9, 2.5, 5);
scene.setCcd({ exposure: 0.03, showTraps: true });
```

## 05 Export

SVG export to a blob download, plus a PNG through `OffscreenCanvas`.

```js
download("scene.svg", scene.exportSvg(1024, 768), "image/svg+xml");

const bytes = await viewer.renderToBuffer(1280, 720, { background: "#101018" });
const off   = new OffscreenCanvas(1280, 720);
off.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(bytes), 1280, 720), 0, 0);
const blob  = await off.convertToBlob({ type: "image/png" });
```

## 06 Document

Build, save, reload and replay a document (base frame + timeline).

```js
scene.append(seq);              // the animation, on the scene's timeline

const doc = scene.toDocument();
doc.title = "Pickup demo";
const json = doc.toJson();

Document.fromJson(json).loadInto(scene);
viewer.resume();
```

## 07 Gantt

Show a scheduler's program as lanes of timed operations next to the
scene, with the playback cursor running across it. AtomDance only draws
the chart; it does not check it against the animation.

```js
scene.timeUnit = ["µs", 1.0];
scene.setGantt({ lanes: [
  { name: "AOD 0", ops: [{ start: 0, end: 3, title: "to gate", description: "Carry both atoms to the gate zone" }] },
  { name: "Rydberg", ops: [{ start: 3, end: 4, title: "CZ", fill: "#b07cff" }] },
]});

// Draw it into the canvas (and PNG exports) as a strip along the bottom.
// `window` shows a scrolling window of that much scene time.
scene.setHudGantt(true, { height: 90 });
```

Times are scene time, the clock the cursor runs on. `description`,
`fill`, `stroke` and `text` are optional; a lane without fills cycles
through the theme's colours (`ganttLaneColor`). The chart is saved with
the document, so the web player shows it in its Gantt panel.

## 08 Gantt view

The chart of 07 as HTML elements in the page instead of a strip in the
canvas: `GanttView` takes the chart as data and the playback time, and
calls back when the user clicks it. Unlike the strip it marks the
operations running at the cursor, shows each one's details on hover,
lets the keyboard reach them (Tab, then Enter or Space seeks), and it
is styled with CSS.

```js
const view = new GanttView(document.getElementById("gantt"), {
  unit: scene.timeUnit[0],
  onSeek: (t) => { viewer.seek(t); view.setTime(t); },   // a bar seeks to its start
});
view.setChart(scene.gantt, duration);       // again whenever the chart changes
viewer.on("frame", (t) => view.setTime(t)); // cursor, and `ad-gantt-active` on running bars
```

Every element has an `ad-gantt-*` class (`ad-gantt`, `-names`, `-name`,
`-plot`, `-ruler`, `-tick`, `-track`, `-op`, `-active`, `-cursor`; rows also
carry `ad-gantt-lane-<i>`), and the layout reads custom properties set on
`.ad-gantt`:

| Property | Default | |
|---|---|---|
| `--ad-gantt-row` | `24px` | row height |
| `--ad-gantt-ruler` | `20px` | time ruler height |
| `--ad-gantt-gutter` | `120px` | width of the lane names |
| `--ad-gantt-op` | `#7aa8ff` | fill of operations without a `fill` |
| `--ad-gantt-line` | 18% of the text colour | row separators |

An operation's `fill`, `stroke` and `text` are set on its bar as
`--ad-op-fill`, `--ad-op-stroke` and `--ad-op-text`. The built-in rules sit
in a cascade layer (`atomdance-gantt`) declared before the page's own, and use
`:where()`, so any rule on the page wins, whether it is in a cascade layer
(Tailwind puts its CSS in layers) or not:

```css
.ad-gantt { --ad-gantt-row: 30px; color: #ccd; }
.ad-gantt-op.ad-gantt-active { outline-color: crimson; }
.ad-gantt-lane-1 .ad-gantt-op { border-radius: 10px; }
```

The view does not hold the scene: anything of the chart's shape can be shown.
Freeing it (or its JS object being collected) detaches its click listener and
leaves the elements in place; clear the container to remove them.

## 09 Embed

The player of [Embedding players in a page](./embedding.md). The page
builds a scene, saves it as a document into a Blob URL and gives that
URL to a player. On a real site the document is a file, written once by
any wrapper, and the markup alone does the work.

```js
scene.append(seq);
const url = URL.createObjectURL(new Blob([scene.toDocument().toJson()], { type: "application/json" }));
document.getElementById("player").dataset.src = url;

// embed.js finds the players when it runs, so load it after setting data-src.
const script = document.createElement("script");
script.src = "../pkg/embed.js";
document.body.append(script);
```
