# atomdance-web examples

Each `.html` file is a self-contained page. To try them, build the
WebAssembly bundle from the repository root:

```bash
npm run build
```

This runs `wasm-pack build --target web --release` and copies
`embed/embed.js` into `pkg/` for example 09.

Then serve the repository over HTTP (browsers do not load WebAssembly
from `file://` URLs):

```bash
python3 -m http.server 8000
```

and open `http://localhost:8000/examples/01_hello.html`, or any of the
others. A browser with WebGPU or WebGL2 is needed.

| File                 | Topic                                                         |
|----------------------|---------------------------------------------------------------|
| `01_hello.html`      | Scene, Viewer options, mouse input and click events           |
| `02_pickup.html`     | A Sequence: teleport, pickup, `moveTo`, release, playback     |
| `03_aod.html`        | AOD tone sweeps carrying atoms, including a diagonal sweep    |
| `04_zones.html`      | Zones with roles, axis, scale bar, camera image (CCD mode)    |
| `05_export.html`     | SVG download and PNG readback through an OffscreenCanvas      |
| `06_document.html`   | Save and load a `.adm.json` document, replay it               |
| `07_gantt.html`      | A Gantt chart of the program, drawn as a HUD strip with a clock |
| `08_gantt_view.html` | The same chart as HTML under the canvas, styled with CSS      |
| `09_embed.html`      | The `embed.js` player, fed a document built in the page       |

The user guide walks through them under
[Examples](../guide/src/examples.md).
