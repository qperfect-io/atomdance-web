# API reference

The full method-by-method reference is generated with
[TypeDoc](https://typedoc.org/) from the TypeScript declarations
emitted by `wasm-pack`.

From the repo root:

```bash
wasm-pack build --target web --release
npm ci
npm run docs                # writes ./docs
npx serve docs              # opens the site on http://localhost:3000
```

The CI pipeline builds and deploys both this mdBook guide and the
TypeDoc site on every tagged release; the landing page redirects to
the guide, with the API reference at `/api`.

## Classes

| Class       | Purpose                                                                 |
|-------------|-------------------------------------------------------------------------|
| `Scene`     | The model: entities, objects, camera, theme, timeline and cursor. No canvas. |
| `Viewer`    | Draws a scene into a canvas; playback clock, input, events, PNG readback. |
| `Sequence`  | A list of instructions compiled into the timeline by `scene.append`.     |
| `Timeline`  | A schedule built segment by segment, appended with `scene.appendTimeline`. |
| `Document`  | Base frame + timeline + metadata, saved as `.adm` / `.adm.json`.         |
| `Frame`     | One still moment of a scene, for undo and comparison.                   |
| `GanttView` | A Gantt chart as HTML elements next to the canvas.                      |

`moveDuration(distance, profile)` is a free function.

The `Js*` classes of earlier releases (`JsScene`, `JsSequence`,
`JsDocument`, `JsSnapshot`, `JsZone`, `JsGanttView`) still work but are
deprecated: each logs a console warning when first constructed, and they
will be removed in the next release. The migration table in the
[changelog](https://github.com/qperfect-io/atomdance-web/blob/main/CHANGELOG.md)
maps every old name to its replacement.

## Plain types

Handles (`Atom`, `Trap`, `Shape`, `Aod`, `Zone`, `Gate`, `Group`,
`Role`, `Waypoint`, `Axis`, `ScaleBar`, `Grid`), `Color`, `Point`,
`Profile` and the option objects are declared as TypeScript types.

Enumerations are strings:

| Type            | Values                                                               |
|-----------------|----------------------------------------------------------------------|
| `TrapKind`      | `"static"`, `"dynamic"`                                              |
| `Easing`        | `"linear"`, `"cubicInOut"`, `"cubicIn"`, `"cubicOut"`, `"step"`      |
| `Layer`         | `"background"`, `"default"`, `"foreground"`, `"overlay"`             |
| `Anchor`        | `"center"`, `"topLeft"`, `"topRight"`, `"bottomLeft"`, `"bottomRight"` |
| `MarkerShape`   | `"circle"`, `"square"`, `"diamond"`, `"cross"`, `"ring"`, `"star"`, … |
| `Curve`         | `"constantJerk"`, `"linear"`, `"minJerk"`, `"smooth7"`, `"staPolynomial"` |
| `ZoneRole`      | `"storage"`, `"entangling"`, `"readout"`, `"loading"`                |
| `HudCorner`     | `"topLeft"`, `"topRight"`, `"bottomLeft"`, `"bottomRight"`           |
| `GateAnimation` | `"none"`, `"grow"`, `"bounce"`, `"pulse"`, `"ripple"`                |
| `EventCategory` | `"marker"`, `"measurement"`, `"custom"`                              |
| `ThemeName`     | `"dark"`, `"light"`, `"tight_dark"`, `"tight_light"`, `"ccd_fluorescence"`, … |

Names are matched ignoring case, `_` and `-`, so `"topLeft"`,
`"TopLeft"` and `"top_left"` are the same. Values read back from the
scene (for example a resolved style's `shape`) may use the capitalised
form; they are accepted as input unchanged.
