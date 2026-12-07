# Zones, AODs, gates and groups

These are first-class objects of the scene, as in the Python and Julia
wrappers. Each is named by a handle (`{ kind: "zone", id }` and so on)
and edited with the same verb methods as entities.

## Zones

A zone is a region of the trap array, drawn as a translucent backdrop
with a border and an optional name. It usually holds a grid of traps.

```js
// An 11 × 3 grid of traps over the rectangle (-5, -1) to (5, 1).
const storage = scene.addZoneGrid([-5, -1], [5, 1], 11, 3, { name: "Storage", color: "#5aa8ff" });
scene.zoneTrapCount(storage);   // 33
scene.cols(storage);            // 11

// A zone around traps that already exist.
const traps = scene.createTrapArray([[0, 3], [1, 3], [2, 3]]);
const block = scene.addZoneFromTraps(traps, { name: "Block" });
```

A zone's role says what it is for: `"storage"`, `"entangling"`,
`"readout"` or `"loading"`.

```js
scene.setRole(storage, "storage");
scene.role(storage);            // "storage"
scene.setName(block, "Spare");
scene.setColor(block, "#ffcc44");
scene.atomsInside(storage);     // the atoms in the zone at the cursor
```

## AODs

An AOD is a spot array defined by its **tones**: an anchor plus a
list of x offsets and a list of y offsets. A spot is drawn at every
crossing, styled like a tweezer. It owns no traps: moving it means
shifting its tones.

```js
// 4 × 3 spots: x tones at -3, -1, 1, 3 and y tones at -2, 0, 2.
const aod = scene.addAod([-3, -1, 1, 3], [-2, 0, 2], { color: "#8acbff" });
scene.setStyle(aod, { radius: 0.28 });
scene.setToneLines(aod);        // draw a line along each tone
```

In a sequence, sweeps are **relative**: each takes one shift per tone
and a duration. Atoms bound to a tone crossing ride along.

```js
const seq = new Sequence();
// Bind atoms to the crossings they sit on. Indices are 0-based:
// (0, 0) is the spot at (-3, -2).
seq.bindTone(atomA, aod, 0, 0);
seq.bindTone(atomB, aod, 3, 2);
// Or let every spot grab the atom under it:
// seq.aodPickup(aod);

// Spread the columns apart: one shift per x tone.
seq.sweepX(aod, [-1, -0.5, 0.5, 1], 1.0);
// Move diagonally: both axes at once, one straight move.
seq.sweep(aod, [2, 2, 2, 2], [1, 1, 1], 1.0, { curve: "minJerk" });
seq.aodRelease(aod);
```

`seq.turnOn(aod, xTones, yTones, { duration })` and
`seq.turnOff(aod, { duration })` switch the AOD on (with new tones) and
off; a duration fades the spots. At the scene's cursor the same
operations are `turnOnAt`, `turnOffAt` and `visibleAt`, and
`setTones`, `setEnabled`, `setVisible` and `setColor` edit the
authored AOD.

## Gates

A gate is a gate *type*, for example CZ. Firing it outlines groups of
atoms or traps with dashed rings for its duration: one member gets a
circle, two a stadium around both, more a circle around all of them.
One fire can act on many groups at once. The outlines follow the
members as they move, so a gate on atoms carried by an AOD stays on
them.

```js
const cz = scene.addGate("CZ", { color: "#b07cff" });
// Two CZ gates at once, on (a, b) and on (c, d), lighting the entangling zone.
seq.fireGate(cz, [[a, b], [c, d]], { duration: 0.2, zone: entangling });
// A single-atom gate, at the scene's cursor.
const rz = scene.addGate("Rz", { color: "#ffcc44" });
scene.fireGate(rz, [[a]], { duration: 0.1 });
```

How a fire animates is set for every gate, or per gate:

```js
scene.setGateAnimation("grow");                     // every gate: "none", "grow", "bounce", "pulse", "ripple"
scene.setAnimation(cz, "pulse", { amplitude: 0.4 }); // this gate only
```

## Groups

A group is a set of atoms, tweezers or other groups that move
together. A group move carries every member, and nested groups ride
along too. The first member is the **anchor**: group moves are measured
from it.

```js
const row = scene.createGroup([tw1, tw2, tw3]);
scene.addMember(row, tw4);
scene.setAnchor(row, tw2);
scene.anchorPosition(row);                // where the anchor is, [x, y, z]
```

Groups act at the scene's cursor, like the other scene operations on
the timeline:

```js
scene.pickup(row);                        // each tweezer grabs the atom under it
scene.moveIn(row, 0, 2, { duration: 1 }); // the whole row moves up by 2
scene.seek(scene.timelineDuration);       // put the cursor after the move
scene.turnOff(row, { duration: 0.2 });    // then every tweezer fades out
```

Sequence instructions take atoms and tweezers, not groups: to move a
group inside a sequence, move its tweezers, or `bind` atoms to one
tweezer and move that.

## Axes, scale bars, grids and waypoints

```js
scene.addAxis(-6, -2, { kind: "horizontal", width: 18, spacing: 2 });
scene.addScaleBar(9, 2.5, 5);              // 5 units long, labelled in µm
scene.addGrid(0, 0, 8, 8, 1);              // 8 × 8 cells of 1 unit
scene.addWaypoint(3, 3, { label: "B", shape: "star" });
```
