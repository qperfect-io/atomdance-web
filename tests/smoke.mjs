// Smoke test of the model API in Node: no canvas, no GPU.
// Run after `wasm-pack build --target web`: `node tests/smoke.mjs`.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  initSync, Scene, Sequence, Timeline, Document, Frame, moveDuration,
  JsSequence, JsDocument, JsSnapshot,
} from "../pkg/atomdance_web.js";

initSync({ module: readFileSync(new URL("../pkg/atomdance_web_bg.wasm", import.meta.url)) });

const close = (actual, expected, msg) =>
  expected.forEach((v, i) => assert.ok(Math.abs(actual[i] - v) < 1e-4, `${msg}: ${actual} vs ${expected}`));

function test(name, fn) {
  fn();
  console.log(`ok - ${name}`);
}

test("entities are read back through handles", () => {
  const scene = new Scene();
  const tw = scene.addTweezer(1, 2);
  const atom = scene.addAtom(tw);
  assert.equal(atom.kind, "atom");
  assert.equal(tw.kind, "trap");
  assert.equal(scene.trapKind(tw), "dynamic");
  close(scene.position(atom), [1, 2, 0], "atom sits on the tweezer");

  scene.setColor(atom, "#ff0000");
  close(scene.color(atom), [1, 0, 0, 1], "hex colour");
  scene.setColor(atom, 0x00ff00ff);
  close(scene.color(atom), [0, 1, 0, 1], "numeric colour");
  scene.setColor(atom, [0, 0, 1]);
  close(scene.color(atom), [0, 0, 1, 1], "array colour");

  scene.setStyle(atom, { radius: 0.4, label: "q0" });
  const style = scene.style(atom);
  assert.ok(Math.abs(style.radius - 0.4) < 1e-6);
  assert.equal(style.label.text, "q0");
  assert.equal(scene.atomCount, 1);
  assert.equal(scene.trapCount, 1);
  assert.deepEqual(scene.atoms(), [atom]);
});

test("moveTo lands on the target and a relative move composes", () => {
  const scene = new Scene();
  const tw = scene.addTweezer(0, 0);
  const seq = new Sequence(5);
  seq.teleport(tw, 3, 0);
  seq.moveTo(tw, 1, 2);
  seq.move(tw, 1, 0);
  scene.append(seq);
  scene.seek(scene.timelineDuration);
  close(scene.position(tw), [2, 2, 0], "moveTo then move");
  assert.ok(moveDuration(10, { curve: "linear", velocity: 5 }) - 2 < 1e-5);
});

test("stop keeps the state at the cursor, resetPlayback rewinds", () => {
  const scene = new Scene();
  const tw = scene.addTweezer(0, 0);
  const seq = new Sequence(5);
  seq.move(tw, 4, 0);
  scene.append(seq);
  scene.seek(scene.timelineDuration / 2);
  const mid = scene.position(tw);
  assert.ok(mid[0] > 0 && mid[0] < 4);
  scene.stop();
  assert.equal(scene.hasTimeline, false);
  close(scene.position(tw), mid, "stop keeps the cursor state");

  const more = new Sequence(5);
  more.move(tw, 0, 3);
  scene.append(more);
  scene.seek(scene.timelineDuration);
  close(scene.position(tw), [mid[0], 3, 0], "second move");
  scene.resetPlayback();
  assert.equal(scene.hasTimeline, false);
  close(scene.position(tw), mid, "resetPlayback rewinds to the base");
});

test("despawn hides a scene atom; a spawned atom lives between its spawn and despawn", () => {
  const scene = new Scene();
  const keep = scene.addAtom(0, 0);
  const seq = new Sequence();
  seq.wait(keep, 1);
  seq.despawn(keep);
  seq.barrier();
  const born = seq.spawnAtom(5, 5, { color: "#00ff00", label: "new" });
  assert.equal(born.spawned, true);
  seq.wait(born, 1);
  seq.despawn(born);
  scene.append(seq);

  scene.seek(0.5);
  assert.equal(scene.visible(keep), true);
  assert.equal(scene.atomCount, 1);

  scene.seek(1.5);
  assert.equal(scene.visible(keep), false, "scene atom hidden after despawn");
  assert.equal(scene.atomCount, 2, "spawned atom exists");
  const live = scene.atoms().find((a) => a.id !== keep.id);
  assert.equal(scene.style(live).label.text, "new");
  close(scene.color(live), [0, 1, 0, 1], "spawned atom keeps its style");
  assert.throws(() => scene.position(born), /spawned/);

  scene.seek(scene.timelineDuration + 1);
  assert.equal(scene.atomCount, 1, "spawned atom gone after its despawn");
  scene.seek(0);
  assert.equal(scene.visible(keep), true, "seeking back shows the scene atom");
});

test("next and previous instruction", () => {
  const scene = new Scene();
  const tw = scene.addTweezer(0, 0);
  const seq = new Sequence(5);
  seq.move(tw, 2, 0);
  seq.move(tw, 0, 2);
  scene.append(seq);
  const starts = scene.instructionStarts;
  assert.ok(starts.length >= 2);
  assert.equal(scene.nextInstruction(starts[0]), starts[1]);
  assert.equal(scene.prevInstruction(starts[1]), starts[0]);
  scene.seek(starts[0]);
  assert.equal(scene.nextInstruction(), starts[1], "defaults to the cursor");
  assert.equal(scene.nextInstruction(scene.timelineDuration), undefined);
});

test("a hand-built timeline segment plays", () => {
  const scene = new Scene();
  const atom = scene.addAtom(0, 0);
  const tl = new Timeline();
  tl.move(atom, 4, 0, { start: 0, duration: 2 });
  assert.throws(() => tl.move(atom, 1, 0, { start: 1, duration: 1 }), /overlap/i);
  assert.throws(() => tl.move(atom, 1, 0, { duration: 1 }), /start/);
  assert.equal(tl.totalDuration, 2);
  scene.appendTimeline(tl);
  scene.seek(2);
  close(scene.position(atom), [4, 0, 0], "timeline move");
});

test("a wrong-kind handle throws", () => {
  const scene = new Scene();
  const atom = scene.addAtom(0, 0);
  assert.throws(() => scene.setFill(atom, "#fff"), /expected a shape handle, got an atom handle/);
  assert.throws(() => scene.trapKind(atom), /expected a trap handle/);
  assert.throws(() => scene.setCornerRadius({ kind: "nope", id: 1 }, 1), /unknown handle kind/);
  assert.throws(() => scene.setColor(atom, "not a colour"), /colour/);
  assert.throws(() => scene.setStyle(atom, { radios: 1 }), /radios/);
  const seq = new Sequence();
  assert.throws(() => seq.moveTo(scene.addAod([0], [0]), 1, 1), /moveTo does not take an aod handle/);
});

test("Document and Frame JSON round-trip", () => {
  const scene = new Scene();
  const tw = scene.addTweezer(0, 0);
  scene.addAtom(tw);
  scene.addZoneGrid([0, 0], [4, 2], 3, 2, { name: "storage" });
  const seq = new Sequence();
  seq.move(tw, 2, 0);
  scene.append(seq);

  const doc = scene.toDocument();
  doc.title = "smoke";
  const back = Document.fromJson(doc.toJson());
  assert.equal(back.title, "smoke");
  const copy = back.toScene();
  assert.equal(copy.atomCount, scene.atomCount);
  assert.equal(copy.trapCount, scene.trapCount);
  assert.equal(copy.zoneCount, 1);
  assert.ok(Math.abs(copy.timelineDuration - scene.timelineDuration) < 1e-5);
  assert.deepEqual(Document.fromPostcard(doc.toPostcard()).toJson(), doc.toJson());
  // fromBytes reads either format from a file's bytes.
  assert.deepEqual(Document.fromBytes(doc.toPostcard()).toJson(), doc.toJson());
  assert.deepEqual(Document.fromBytes(new TextEncoder().encode(doc.toJson())).toJson(), doc.toJson());

  const frame = scene.snapshot();
  const restored = new Scene();
  restored.restore(Frame.fromJson(frame.toJson()));
  assert.equal(restored.atomCount, scene.atomCount);
  assert.equal(restored.trapCount, scene.trapCount);
});

// The deprecated Js* classes. JsScene, JsZone and JsGanttView need a canvas
// or a DOM and are not covered here.
const warnings = [];
const warn = console.warn;
console.warn = (msg) => warnings.push(String(msg));

test("legacy: JsSequence builds with the old names and round-trips through JSON", () => {
  const scene = new Scene();
  const tw = scene.addTweezer(0, 0);
  const atom = scene.addAtom(tw);
  const seq = new JsSequence(5);
  seq.pickup(tw.id, atom.id);
  seq.moveTweezer(tw.id, 4, 0, 5);
  seq.moveTweezerIn(tw.id, 0, 2, 1);
  seq.waitAll(0.5);
  seq.drop(tw.id);
  assert.ok(seq.length > 0);
  const json = seq.toJson();
  assert.equal(JsSequence.fromJson(json).toJson(), json);
  assert.equal(JsSequence.fromPostcard(seq.toPostcard()).toJson(), json);
});

test("legacy: JsDocument and JsSnapshot read a document from Scene", () => {
  const scene = new Scene();
  const tw = scene.addTweezer(1, 2);
  scene.addAtom(tw);
  const seq = new Sequence(5);
  seq.move(tw, 3, 0);
  scene.append(seq);
  const json = scene.toDocument().toJson();

  const doc = JsDocument.fromJson(json);
  assert.equal(JsDocument.fromJson(doc.toJson()).toJson(), doc.toJson());
  assert.equal(Document.fromJson(doc.toJson()).toScene().atomCount, 1);

  const frameJson = doc.frame().toJson();
  assert.equal(JsSnapshot.fromJson(frameJson).toJson(), frameJson);
  const restored = new Scene();
  restored.restore(Frame.fromJson(frameJson));
  assert.equal(restored.atomCount, 1);
});

test("legacy: each class warns once", () => {
  new JsSequence(1);
  JsDocument.fromJson(new Scene().toDocument().toJson());
  for (const cls of ["JsSequence", "JsDocument", "JsSnapshot"]) {
    const hits = warnings.filter((w) => w.includes(`${cls} is deprecated`));
    assert.equal(hits.length, 1, `${cls}: ${hits.length} warnings`);
  }
  assert.equal(warnings.length, 3);
});
console.warn = warn;

console.log("all smoke tests passed");
