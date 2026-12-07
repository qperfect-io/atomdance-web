# Input and events

The `Viewer` pans and zooms the view on mouse input and raises events
through callbacks registered with `viewer.on(event, callback)`.

## Letting the viewer listen

Pass `input: true` to `Viewer.create` and the viewer listens to the
canvas's pointer and wheel events itself. `autoResize: true` keeps the
canvas's drawing buffer at its on-screen size in device pixels, through
layout changes, window resizes and moves between screens of different
pixel density, so the picture stays sharp and is never stretched. Size the
canvas with CSS: its drawing buffer follows its box, not the other way
round.

```js
const viewer = await Viewer.create(canvas, scene, { autoResize: true, input: true });
```

Both options are off by default. With either one on, the viewer stays
alive until `viewer.detach()` or `viewer.free()`, even if nothing on the
page refers to it. `input` also sets the canvas's `touch-action` to
`none`, so touch drags pan the view instead of the page.

Dragging with the primary button pans the view and the wheel zooms it. A
release close to its press is a click and raises `"entityClick"` or
`"backgroundClick"`.

The view belongs to the viewer. Until the first pan, zoom or `viewer.fit()`
the viewer looks through the scene camera, so camera moves on the timeline
show. After that it keeps its own view, which seeking and playback do not
move; `viewer.resetView()` returns to the scene camera.

```js
viewer.fit(1.5);      // frame what is on screen now, 1.5 units of margin
viewer.resetView();   // follow the scene camera again
```

## Events

Callbacks receive handles, the same `{ kind, id }` objects the scene
methods take:

```js
viewer.on("entityClick", (entity, distance) => {
  if (entity.kind === "atom" || entity.kind === "trap") scene.toggleSelect(entity);
  viewer.render();
});

viewer.on("backgroundClick", (x, y) => {
  scene.clearSelection();
  console.log("empty space at", x, y);   // world units
});

viewer.on("entityHover", (entity) => { /* show a tooltip */ });
viewer.on("hoverClear", () => { /* hide it */ });

// The user panned or zoomed (fit and resetView do not raise it).
viewer.on("viewChange", () => { autoFit = false; });

// After every frame drawn while playing, with the cursor.
viewer.on("frame", (t) => slider.value = t);
```

Registering an event again replaces its callback; `viewer.off(event)`
removes it. The scene and the viewer can be used freely inside a
callback.

`viewer.pick(px, py)` returns the entities under a canvas pixel, and
`viewer.screenToWorld(px, py)` the world point under it.

## Wiring listeners yourself

Without the options, forward events in canvas pixels, the size of the
canvas's drawing buffer, and call `viewer.resize` whenever that buffer
changes size, or the next frame is stretched:

```js
const px = (e) => [e.offsetX * devicePixelRatio, e.offsetY * devicePixelRatio];
canvas.addEventListener("mousedown", (e) => viewer.handleMouseDown(...px(e), e.button));
canvas.addEventListener("mouseup", (e) => viewer.handleMouseUp(...px(e), e.button));
canvas.addEventListener("mousemove", (e) => viewer.handleMouseMove(...px(e)));
canvas.addEventListener("wheel", (e) => {
  e.preventDefault();
  viewer.handleWheel(e.deltaY);
}, { passive: false });

window.addEventListener("resize", () => {
  canvas.width  = canvas.clientWidth  * devicePixelRatio;
  canvas.height = canvas.clientHeight * devicePixelRatio;
  viewer.resize(canvas.width, canvas.height);
});
```
