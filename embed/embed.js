// Small looping AtomDance players for documentation pages.
//
// Put this file next to atomdance_web.js and atomdance_web_bg.wasm, load it
// with a plain script tag, and mark up each player:
//
//   <div class="atomdance-embed" data-src="lesson.adm"></div>
//   <script src="assets/atomdance/embed.js"></script>
//
// Attributes on the div:
//   data-src          a saved document (.adm or .adm.json), relative to this
//                     script, so the same markup works on every page
//   data-height       canvas height in CSS pixels (default 320)
//   data-speed        playback rate (default 1)
//   data-interactive  let the mouse pan and zoom the view
//   data-padding      margin around the content in world units (default 1)
//   data-camera       "scene" to keep the document's camera and its moves;
//                     by default the view is fitted to the canvas, since a
//                     saved zoom suits the window it was made in, not the page
//
// Each player keeps its space from the start and shows a spinner until it is
// ready. The WASM module loads once, when the first player scrolls near the
// viewport. Players loop, pause while off-screen, and wait for a click
// instead of autoplaying when the reader prefers reduced motion.
// It is a classic script, not a module, so every docs generator can include it.
(() => {
  const base = document.currentScript.src;
  let wasm;
  const load = () =>
    (wasm ??= import(new URL("./atomdance_web.js", base)).then(async (m) => {
      await m.default({ module_or_path: new URL("./atomdance_web_bg.wasm", base) });
      return m;
    }));
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

  const css = `
.atomdance-embed { position: relative; margin: 1em 0; border-radius: 6px; overflow: hidden; background: #101018;
  font: 12px/1 system-ui, sans-serif; color: #ccc; }
.atomdance-embed canvas { display: block; width: 100%; }
.atomdance-embed .ad-bar { display: flex; gap: 8px; align-items: center; padding: 6px 8px; background: #0008; }
.atomdance-embed button { all: unset; cursor: pointer; display: flex; color: inherit; }
.atomdance-embed svg { width: 16px; height: 16px; fill: currentColor; }
.atomdance-embed button:focus-visible { outline: 2px solid #7aa8ff; }
.atomdance-embed input { flex: 1; accent-color: #7aa8ff; }
.atomdance-embed .ad-time { font-variant-numeric: tabular-nums; min-width: 9ch; text-align: right; }
.atomdance-embed .ad-msg { padding: 2em 1em; text-align: center; }
.atomdance-embed [hidden] { display: none; }
.atomdance-embed .ad-load { position: absolute; inset: 0 0 auto; display: grid; place-items: center; }
.atomdance-embed .ad-load::after { content: ""; width: 28px; height: 28px; border-radius: 50%;
  border: 3px solid #fff3; border-top-color: #7aa8ff; animation: ad-spin 0.8s linear infinite; }
@keyframes ad-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .atomdance-embed .ad-load::after { animation-duration: 3s; } }`;
  document.head.append(Object.assign(document.createElement("style"), { textContent: css }));

  // Lays out the player (canvas, bar and spinner) before anything loads, so
  // the page does not shift when it starts.
  function build(el) {
    const canvas = document.createElement("canvas");
    canvas.style.height = `${el.dataset.height ?? 320}px`;
    const bar = document.createElement("div");
    bar.className = "ad-bar";
    bar.innerHTML =
      '<button type="button" aria-label="Play"><svg viewBox="0 0 16 16"><path/></svg></button>' +
      '<input type="range" min="0" step="any" value="0" aria-label="Time">' +
      '<span class="ad-time"></span>';
    const spinner = document.createElement("div");
    spinner.className = "ad-load";
    spinner.role = "status";
    spinner.ariaLabel = "Loading animation";
    spinner.style.height = canvas.style.height;
    el.replaceChildren(canvas, bar, spinner);
    return { canvas, bar, spinner };
  }

  async function mount(el, { canvas, bar, spinner }) {
    const [btn, range, label] = bar.children;
    const icon = btn.querySelector("path");

    let viewer, scene;
    try {
      const m = await load();
      const res = await fetch(new URL(el.dataset.src, base));
      if (!res.ok) throw new Error(`${el.dataset.src}: HTTP ${res.status}`);
      scene = m.Document.fromBytes(new Uint8Array(await res.arrayBuffer())).toScene();
      viewer = await m.Viewer.create(canvas, scene, {
        autoResize: true,
        input: "interactive" in el.dataset,
      });
    } catch (e) {
      el.replaceChildren(Object.assign(document.createElement("div"), {
        className: "ad-msg",
        textContent: `Could not play this animation (${e.message ?? e}). It needs WebGPU or WebGL2.`,
      }));
      return;
    }
    spinner.remove();
    viewer.setSpeed(Number(el.dataset.speed ?? 1));
    if (el.dataset.camera !== "scene") {
      // Refit whenever the canvas changes size; the frame after lets the
      // viewer resize its drawing buffer first.
      const pad = Number(el.dataset.padding ?? 1);
      new ResizeObserver(() => requestAnimationFrame(() => viewer.fit(pad))).observe(canvas);
    }

    const dur = scene.timelineDuration;
    range.max = dur;
    if (dur === 0) bar.hidden = true; // a still scene needs no controls
    let wanted = !still; // the reader's intent, kept across scrolling away
    let restart;
    const show = (t) => {
      range.value = t;
      label.textContent = `${t.toFixed(1)} / ${dur.toFixed(1)}`;
      icon.setAttribute("d", viewer.isPlaying ? "M3 2h4v12H3zM9 2h4v12H9z" : "M4 2l10 6-10 6z");
      btn.setAttribute("aria-label", viewer.isPlaying ? "Pause" : "Play");
    };
    viewer.on("frame", (t) => {
      show(t);
      // Loop with a short hold on the last frame.
      if (!viewer.isPlaying && wanted && t >= dur) restart = setTimeout(() => viewer.resume(), 1200);
    });
    btn.onclick = () => {
      clearTimeout(restart);
      wanted = !viewer.isPlaying;
      wanted ? viewer.resume() : viewer.pause();
      show(scene.cursor);
    };
    range.oninput = () => {
      clearTimeout(restart);
      wanted = false;
      viewer.seek(Number(range.value));
      show(Number(range.value));
    };
    show(0);

    new IntersectionObserver(([e]) => {
      clearTimeout(restart);
      if (e.isIntersecting && wanted && dur > 0) viewer.resume();
      else viewer.pause();
      show(scene.cursor);
    }).observe(el);
  }

  const start = () => {
    const ui = new Map();
    const near = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        near.unobserve(e.target);
        mount(e.target, ui.get(e.target));
      }
    }, { rootMargin: "200px" });
    document.querySelectorAll(".atomdance-embed[data-src]").forEach((el) => {
      ui.set(el, build(el));
      near.observe(el);
    });
  };
  document.readyState === "loading" ? addEventListener("DOMContentLoaded", start) : start();
})();
