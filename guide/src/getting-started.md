# Getting started

## Install

```bash
npm install @qperfect/atomdance
```

The package ships a pre-built `.wasm` alongside the JavaScript glue,
so consumers do not need a Rust toolchain to use it.

### Browser requirements

The renderer uses **WebGPU** where the browser has it: Chromium 113+,
Safari 18+, or a Firefox Nightly with `dom.webgpu.enabled` set.
Elsewhere it falls back to **WebGL2**, with the same drawing and API.
`Viewer.create` rejects only when the browser has neither.  The
console says which one is in use (`atomdance: rendering with
BrowserWebGpu` or `… with Gl`).

## Hello, atom

This page builds a scene, gives it an animation and plays it. Save it
as `index.html`:

```html
<!doctype html>
<html>
  <body style="margin:0">
    <canvas id="c" style="width:100vw; height:100vh; display:block"></canvas>
    <script type="module">
      import init, { Scene, Sequence, Viewer } from "@qperfect/atomdance";

      // Load the WebAssembly module once, before using any class.
      await init();

      // The scene is the model; it needs no canvas.
      const scene = new Scene();

      // Five static traps in a row, each holding an atom.
      for (let i = 0; i < 5; i++) scene.addAtom(scene.addTrap(i * 2 - 4, 0));
      // One tweezer: a dynamic trap that moves and carries atoms.
      const tweezer = scene.addTweezer(-4, 0);
      // Point the camera at everything, with one world unit of margin.
      scene.fitToContent(1.0);

      // The viewer draws the scene into the canvas, keeps the canvas sized
      // to the page and lets the mouse pan and zoom.
      const canvas = document.getElementById("c");
      const viewer = await Viewer.create(canvas, scene, { autoResize: true, input: true });

      // The animation: pick up the first atom, carry it up by 2, let go.
      const seq = new Sequence();
      seq.pickup(tweezer);
      seq.move(tweezer, 0, 2);
      seq.release(tweezer);

      // Append the sequence to the scene's timeline and start playing.
      viewer.play(seq);
    </script>
  </body>
</html>
```

### Serving the page

Browsers load WebAssembly only over HTTP, not from `file://` URLs, so
serve the directory with any static server:

```bash
python3 -m http.server 8000
```

and open `http://localhost:8000/`.

The bare import `"@qperfect/atomdance"` works with a bundler such as Vite,
which finds the package in `node_modules` and serves the `.wasm` next to
the JavaScript. Without a bundler, import the file by its path:

```js
import init, { Scene, Sequence, Viewer } from "./node_modules/@qperfect/atomdance/pkg/atomdance_web.js";
```

or map the name once with an import map, before any module script:

```html
<script type="importmap">
  { "imports": { "@qperfect/atomdance": "./node_modules/@qperfect/atomdance/pkg/atomdance_web.js" } }
</script>
```

`init()` fetches `atomdance_web_bg.wasm` from the directory of
`atomdance_web.js`. If your build moves the `.wasm` elsewhere, pass its
URL: `await init({ module_or_path: wasmUrl })`.

### What happens

- `new Scene()` is an empty model. `add*` calls return **handles**,
  plain objects such as `{ kind: "atom", id: 4 }`, that every scene
  method takes.
- A `Sequence` lists instructions. Moves take as long as their motion
  profile needs for the distance; nothing has a time yet.
- `viewer.play(seq)` compiles the sequence into the scene's timeline and
  starts a clock. While it plays, the viewer moves the scene's cursor and
  redraws on every animation frame. At the end it stops on the last
  frame; `viewer.resume()` plays it again from the start.
- When paused, the viewer draws only on `viewer.render()`, `seek`,
  `resize` and mouse input, so call `render()` after editing a paused
  scene.

## Without a browser

`Scene`, `Sequence`, `Timeline`, `Document` and `Frame` need no canvas
or GPU, so the model runs in Node, for tests or to prepare documents:

```js
import { readFileSync } from "node:fs";
import { initSync, Scene, Sequence } from "@qperfect/atomdance";

initSync({ module: readFileSync("node_modules/@qperfect/atomdance/pkg/atomdance_web_bg.wasm") });
const scene = new Scene();
const tw = scene.addTweezer(0, 0);
const seq = new Sequence();
seq.moveTo(tw, 3, 4);
scene.append(seq);
scene.seek(scene.timelineDuration);
console.log(scene.position(tw));   // [3, 4, 0]
```

## Building from source

Clone the repo and build with `wasm-pack`:

```bash
git clone https://github.com/qperfect-io/atomdance-web.git
cd atomdance-web

rustup target add wasm32-unknown-unknown
cargo install wasm-pack            # once per machine

wasm-pack build --target web --release
```

`wasm-pack` writes `pkg/` with the `.wasm`, generated `.d.ts`, and
loader script.  Drop the `pkg/` directory into a static-site test
harness or import it from a local dev server.

### Local development against `atomdance-rs`

If you edit both repos at the same time, clone `atomdance-rs` as a
sibling:

```bash
git clone https://github.com/qperfect-io/atomdance-rs.git ../atomdance-rs
```

Cargo picks up the sibling through the `paths` entries in
`.cargo/config.toml` in place of the crates.io release; builds pick up
local changes with no publish step.  Remove the sibling checkout to
go back to the crates.io version.

## What to read next

- [Scene model](./scene-model.md): traps, atoms, shapes, styles, the
  camera and themes.
- [Animations and sequences](./animations.md): sequences, timing,
  the timeline and the cursor.
- [Examples](./examples.md): runnable pages for each topic, in
  `examples/` of the repository.
