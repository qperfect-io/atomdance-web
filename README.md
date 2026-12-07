<p align="center">
  <img src="https://raw.githubusercontent.com/qperfect-io/atomdance-web/main/logo.svg" alt="AtomDance logo" width="120">
</p>

# @qperfect/atomdance

WebAssembly bindings for **atomdance** — GPU-accelerated neutral-atom
scene rendering in the browser via WebGPU.

Mirrors the Python and Julia wrappers so files (`.adm`, `.adm.json`)
round-trip across languages.

## Installation

```bash
npm install @qperfect/atomdance
```

## Quick start

```typescript
import init, { Scene, Sequence, Viewer } from "@qperfect/atomdance";

await init();

// The scene is the model: it needs no canvas.
const scene = new Scene();
for (let i = 0; i < 5; i++) scene.addTrap(i * 2 - 4, 0);
const tw   = scene.addTweezer(-4, 0);
const atom = scene.addAtom(tw);
scene.setStyle(atom, { color: "#7aa8ff", glow: 0.08, label: "A" });

// A sequence: pick the atom up and carry it to (4, 0).
const seq = new Sequence(6.0);
seq.pickup(tw);
seq.moveTo(tw, 4, 0);
seq.release(tw);

// The viewer draws the scene into a canvas and plays the sequence. The
// options keep the canvas sized to its CSS box and let the mouse pan and zoom.
const canvas = document.getElementById("canvas") as HTMLCanvasElement;
const viewer = await Viewer.create(canvas, scene, { autoResize: true, input: true });
viewer.play(seq);
```

The API uses the vocabulary of the Python wrapper in camelCase.
Entities and objects are plain handles (`{ kind: "atom", id }`) that
`Scene` methods take: `scene.setColor(atom, "#f80")`,
`scene.position(atom)`, `scene.remove(atom)`.

## Features

- [Scene model](guide/src/scene-model.md): traps, tweezers, atoms,
  shapes, roles; orthographic and perspective cameras; themes and a
  fluorescence camera image (CCD) with physical parameters.
- [Sequences and timelines](guide/src/animations.md): relative
  `move` and absolute `moveTo`, multi-point paths, motion profiles,
  barriers, markers, tweezer and AOD on/off, spawn and despawn,
  instruction stepping, and hand-built timelines.
- [Zones, AODs, gates and groups](guide/src/zones-aod.md), plus axes,
  scale bars, grids and waypoints.
- [Frames and documents](guide/src/documents.md) with JSON and
  postcard round-trip; `.adm` / `.adm.json` files are shared with the
  Python and Julia wrappers.
- [PNG / SVG export](guide/src/exporting.md): offscreen GPU readback
  for pixels, SVG without a GPU.
- HUD (clock, progress bar, minimap, Gantt strip), path previews and
  an HTML Gantt view.
- Interaction: click, hover, drag to pan, wheel to zoom, selection.
- The model (`Scene`, `Sequence`, `Timeline`, `Document`, `Frame`)
  runs in Node without a GPU.

## Browser requirements

WebGPU where the browser has it (**Chromium 113+, Safari 18+**, or a
Firefox Nightly with `dom.webgpu.enabled`), otherwise WebGL2, which every
current browser supports.  `Viewer.create` rejects only when neither is
available.  The backend in use is logged to the console
(`atomdance: rendering with BrowserWebGpu` or `… with Gl`).

## Documentation

| Resource            | Path                                  |
|---------------------|---------------------------------------|
| User guide (mdBook) | [`guide/`](guide/src/SUMMARY.md)      |
| Runnable examples   | [`examples/`](examples/README.md)     |
| API reference       | `npm run docs` (TypeDoc)              |

CI builds and deploys both the guide (at `/guide`) and the TypeDoc
API reference (at `/api`) to GitLab Pages on tagged releases.

## Building from source

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack            # once per machine

wasm-pack build --target web --release
# → pkg/atomdance_web.{js,d.ts,wasm}
npm test                           # Node smoke test of the model API
```

### Working on `atomdance-rs` alongside

Clone `atomdance-rs` as a sibling; `.cargo/config.toml` picks it up
automatically in place of the crates.io release, so builds pick up
local edits with no publish step.

```bash
git clone https://github.com/qperfect-io/atomdance-rs.git ../atomdance-rs
wasm-pack build --target web --release   # uses sibling
```

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

## Issues and contributing

All AtomDance repositories share one issue tracker:
<https://github.com/qperfect-io/atomdance/issues>. See
[CONTRIBUTING.md](CONTRIBUTING.md) for how to build, test and send changes.

## Citing

If you use AtomDance in your work, please cite it; see
[CITATION.cff](CITATION.cff).
