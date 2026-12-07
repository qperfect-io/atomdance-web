# Exporting images

There are two ways to get an image of the displayed frame:

- **SVG** (`scene.exportSvg`): vector output, synchronous, with no GPU.
  It works on a bare `Scene`, in Node too. Use it for figures you edit
  in Inkscape or include in LaTeX.
- **Pixels** (`viewer.renderToBuffer`): drawn by the GPU exactly as the
  canvas draws it, asynchronous, resolves to a `Uint8Array` of RGBA
  pixels you turn into a PNG.

| | `exportSvg` | `renderToBuffer` |
|---|---|---|
| Needs | a `Scene` | a `Viewer` (GPU) |
| Schematic view | yes | yes |
| Camera image (CCD mode) | no, always schematic | yes |
| HUD (clock, progress, minimap, Gantt strip) | no | yes |
| View | the scene camera | the viewer's view, panned or zoomed |

## SVG

```js
// 1024 × 768 pixels; the background defaults to the scene's.
const svg = scene.exportSvg(1024, 768, { background: "#ffffff" });

// Trigger a download.
const blob = new Blob([svg], { type: "image/svg+xml" });
Object.assign(document.createElement("a"), {
  href:     URL.createObjectURL(blob),
  download: "scene.svg",
}).click();
```

The SVG keeps the draw order of layers, traps and atoms, and every
style. Text is SVG `<text>`: it names the font family set with
`setFont`, and otherwise the SVG viewer's default font draws it, not the
bundled Inter.

## PNG (offscreen RGBA readback)

`viewer.renderToBuffer(width, height, { background })` returns a
promise that resolves to a `Uint8Array` of tightly packed RGBA8 pixels,
`width * height * 4` bytes, top row first. A 2D canvas encodes them as
PNG:

```js
const w = 1280, h = 720;
const bytes = await viewer.renderToBuffer(w, h, { background: "#101018" });

// Fast path: draw through a 2D canvas and let the browser encode.
const off = new OffscreenCanvas(w, h);
const ctx = off.getContext("2d");
const img = new ImageData(new Uint8ClampedArray(bytes), w, h);
ctx.putImageData(img, 0, 0);
const blob = await off.convertToBlob({ type: "image/png" });

const url = URL.createObjectURL(blob);
Object.assign(document.createElement("a"), { href: url, download: "scene.png" }).click();
URL.revokeObjectURL(url);
```

`renderToBuffer` draws into its own offscreen texture, at any size,
and reads it back from the GPU. The on-screen canvas cannot be read
reliably: its contents are gone once the browser has shown them.

## Annotations

For figures you usually want axes and a scale bar. They are scene
objects you add before exporting:

```js
// A horizontal axis along the bottom, a tick every unit.
scene.addAxis(-5, -2, { kind: "horizontal", width: 10, spacing: 1, color: "white", labelDecimals: 1 });

// A 10 µm scale bar in the top-right corner.
scene.addScaleBar(3, 2.5, 10, { color: "white", labelOffset: 0.5 });
```

Both return handles: `setSpacing(axis, s)`, `setLength(bar, l)`,
`setColor(…)` and `remove(…)` edit them later.

## Full-size rendering

Both exports take their own width and height, so a 4K image can come
from a small preview canvas:

```js
// Hi-res print export, independent of the preview canvas size.
const pixels = await viewer.renderToBuffer(3840, 2160, { background: "#000000" });
```

The zoom is the visible height in world units, so the image shows the
same height of the scene as the canvas; a different aspect ratio shows
more or less of it at the sides.
