# Serialisation and documents

`Frame`, `Sequence` and `Document` each read and write JSON and
postcard:

| Class      | JSON                                  | postcard                                     |
|------------|---------------------------------------|----------------------------------------------|
| `Frame`    | `.toJson()` / `Frame.fromJson(s)`     | `.toPostcard()` / `Frame.fromPostcard(u8)`   |
| `Sequence` | `.toJson()` / `Sequence.fromJson(s)`  | `.toPostcard()` / `Sequence.fromPostcard(u8)`|
| `Document` | `.toJson()` / `Document.fromJson(s)`  | `.toPostcard()` / `Document.fromPostcard(u8)`|

`toJson()` writes compact JSON for a frame or a sequence and indented
JSON for a document; `toJson({ pretty })` picks either.

JSON suits diff-friendly archival (`.adm.json` files); postcard is the
compact binary format of `.adm` files. Files written by the Python or
Julia wrappers load unchanged in the browser, and the other way round.

## Frames

A frame is one still moment of a scene: its entities, objects, styles,
camera and theme, with no timeline. Take one, keep it, and restore it
later:

```js
const frame = scene.snapshot();

// Change the scene…
scene.setColor(atom, "#ff0000");
scene.remove(someTrap);

// …then roll back. Handles taken before the snapshot stay valid.
scene.restore(frame);
```

Frames, like every class of the package, are released by the garbage
collector; `frame.free()` releases one at once.

## Documents

A **document** saves and shares a complete animation. It bundles:

- The scene's **base frame**: the authored starting state, with the
  camera, theme, HUD, Gantt chart and path previews. Parameters set
  with `scene.setCcd` are not saved; a `ccd_*` theme is.
- The compiled **timeline**: the animation that plays on top of it.
- Metadata: `title`, `author`, `lengthUnit`, `createdAt`, `appVersion`,
  and a `formatVersion`.

A document holds one animation: the timeline you built into the scene
with `scene.append(seq)` (or `viewer.play(seq)`). Build the scene,
append a sequence, then capture everything with `scene.toDocument()`.

```js
import { Document } from "@qperfect/atomdance";

scene.append(seq);

const doc = scene.toDocument();
doc.title = "Atom gather demo";
doc.author = "Jane Doe";
doc.lengthUnit = "µm";
doc.createdAt = new Date().toISOString();
doc.appVersion = "my-webapp 1.0";

download("demo.adm",      doc.toPostcard(), "application/octet-stream");
download("demo.adm.json", doc.toJson(),     "application/json");
```

Loading restores the base frame *and* the timeline.
`Document.fromBytes` reads either format, telling them apart by the
content:

```js
const doc = Document.fromBytes(new Uint8Array(await file.arrayBuffer()));
console.log(doc.title, doc.author, doc.formatVersion);

doc.loadInto(scene);        // replace this scene's contents and timeline
viewer.seek(0);             // a viewer showing the scene redraws at t = 0
const copy = doc.toScene(); // or a new scene
```

`doc.frame()` returns the base frame if you only want the starting
state without the animation.

### Download helper

```js
function download(name, data, mime) {
  const blob = new Blob([data], { type: mime });
  const url  = URL.createObjectURL(blob);
  const a    = Object.assign(document.createElement("a"), { href: url, download: name });
  a.click();
  URL.revokeObjectURL(url);
}
```

### Load from a file input or a URL

```html
<input type="file" id="load" accept=".adm,.json">
```

```js
document.getElementById("load").addEventListener("change", async (e) => {
  const file = e.target.files[0];
  if (!file) return;
  Document.fromBytes(new Uint8Array(await file.arrayBuffer())).loadInto(scene);
  viewer.seek(0);
});

// The same from a server.
const res = await fetch("protocol.adm.json");
Document.fromBytes(new Uint8Array(await res.arrayBuffer())).loadInto(scene);
```

To play a saved document in a page without writing any JavaScript, see
[Embedding players in a page](./embedding.md).

## Format compatibility

A document records the `formatVersion` it was written with. Loading
throws for a file whose version is newer than the library supports, so
a newer library reads older files but not the other way round. JSON and
postcard hold the same structure in two encodings.
