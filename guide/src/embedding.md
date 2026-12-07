# Embedding players in a page

`embed.js` turns a saved document into a small looping player inside any
HTML page. The Python and Julia docs use it to play every lesson next to
its code. Nothing has to be written in JavaScript: you save a scene from any
language, and the page marks where it plays.

```html
<div class="atomdance-embed" data-src="lessons/first_move.adm.json"></div>
<script src="assets/atomdance/embed.js"></script>
```

`embed.js` ships in the npm package next to the WASM build. Copy these three
files into one directory of your site:

- `embed.js`
- `atomdance_web.js`
- `atomdance_web_bg.wasm`

`embed.js` is a plain script, not a module, so any static site generator can
include it: MkDocs (`extra_javascript`), Documenter.jl (`assets`), mdBook
(`additional-js`) or a hand-written `<script>` tag.

## Attributes

| Attribute | Meaning |
|-----------|---------|
| `data-src` | The document to play, `.adm` or `.adm.json`. Relative to `embed.js`, so the same markup works on every page of a site. |
| `data-height` | Canvas height in CSS pixels. Default 320. |
| `data-speed` | Playback rate. Default 1. |
| `data-interactive` | Let the mouse pan and zoom the view. Off by default, so scrolling the page never zooms the player. |
| `data-padding` | Margin around the content when the view is fitted, in world units. Default 1. |
| `data-camera` | Set to `scene` to keep the document's own camera and its camera moves. By default the player fits the view to the canvas and refits when the canvas resizes, since a saved zoom suits the window it was made in, not the page. |

## Behaviour

- The WASM module loads once, when the first player comes within 200 px of
  the viewport. Pages with players far down do not pay for them up front.
- A player loops, with a short hold on the last frame. It pauses while it is
  off-screen and resumes when it comes back.
- The bar under the canvas plays, pauses and scrubs. A scene with no timeline
  shows as a still with no bar.
- With `prefers-reduced-motion` set, players wait for a click instead of
  starting on their own.
- Without WebGPU or WebGL2 the player shows a short message in place of the
  canvas.

## Making the documents

Any wrapper can write them. In Python:

```python
scene.append(seq)               # the timeline the player will loop
scene.save("first_move.adm.json")
```

and in Julia:

```julia
append!(scene, seq)
save_scene(scene, "first_move.adm.json")
```

By default the player ignores the saved camera and fits the view to the
canvas, so you do not need to frame the scene before saving. Pick
`data-height` to match the scene's shape. If the camera matters, for example
a scene with camera moves or one whose atoms travel outside the first frame,
frame it in the script and use `data-camera="scene"`.
