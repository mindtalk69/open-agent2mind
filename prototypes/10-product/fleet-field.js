// THROWAWAY PROTOTYPE. Shared hero visual for the product page and the app's first screen.
// The orchestrator sits at the centre with Hermes and JEV beside it; worker agents ride a
// slowly turning ring. Work packets go out to agents, results come back through a reviewer.
// Colours come from the dashboard tokens, so light and dark both follow tokens.css.
"use strict";

window.FleetField = function FleetField(canvas, opts = {}) {
  const ctx = canvas.getContext("2d");
  const host = canvas.parentElement;
  const reduce = matchMedia("(prefers-reduced-motion: reduce)");
  const workers = opts.workers || ["codex", "agy", "pi", "opencode", "codebuddy", "kilocode",
    "muse", "goose", "kimi", "qwen", "cline", "copilot", "aider", "dsh", "omp"];
  const reviewers = new Set(opts.reviewers || ["codebuddy", "kilocode"]);
  let W = 0, H = 0, dpr = 1, cx = 0, cy = 0, R = 0, rot = 0;
  let col = {}, mode = "idle", running = false, last = 0, packets = [], dust = [];
  const trail = document.createElement("canvas"), tctx = trail.getContext("2d");
  const anchor = opts.anchor || (() => [0.5, 0.5]);

  const css = n => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
  function theme() {
    col = {
      text: css("--text-secondary"), strong: css("--text-primary"), line: css("--edge-result"),
      out: css("--orchestrator"), back: css("--selection"), ok: css("--success"), err: css("--error"),
      hermes: css("--glow-hermes"), jev: css("--glow-jev"), surface: css("--surface"),
      font: css("--font-sans") || "system-ui", mono: css("--font-mono") || "monospace",
      dark: document.documentElement.dataset.theme !== "light",
    };
  }
  function resize() {
    dpr = Math.min(devicePixelRatio || 1, 2);
    W = host.clientWidth; H = host.clientHeight;
    canvas.width = W * dpr; canvas.height = H * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const [ax, ay] = anchor(W, H);
    cx = W * ax; cy = H * ay;
    R = Math.min(W * 0.42, H * 0.40, 340);
    trail.width = W * dpr; trail.height = H * dpr; tctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    dust = Array.from({ length: Math.min(750, Math.round(W * H / 1700)) }, () => ({
      x: Math.random() * W, y: Math.random() * H, v: 0.35 + Math.random() * 0.8, h: Math.random() < 0.7,
    }));
  }
  const agentPos = i => {
    const a = rot + (i / workers.length) * Math.PI * 2 - Math.PI / 2;
    const r = R * (i % 2 ? 0.86 : 1);           // two staggered rings read as depth, not a clock face
    return [cx + Math.cos(a) * r, cy + Math.sin(a) * r * 0.82];
  };
  const coord = [[-0.26, -0.2, "Hermes", "hermes"], [0.26, -0.2, "JEV", "jev"]];
  const coordPos = c => [cx + c[0] * R, cy + c[1] * R];

  function spawn() {
    const i = Math.floor(Math.random() * workers.length);
    const name = workers[i];
    if (reviewers.has(name)) return;
    // dispatch out, result to a reviewer, accepted result back to the orchestrator
    const rev = workers.findIndex(w => reviewers.has(w) && Math.random() < 0.6) ;
    packets.push({ legs: [["c", i, "out"], [i, rev < 0 ? "c" : rev, "back"], ...(rev < 0 ? [] : [[rev, "c", "ok"]])], leg: 0, t: 0, v: 0.0035 + Math.random() * 0.003 });
  }
  const at = k => (k === "c" ? [cx, cy] : agentPos(k));

  function frame(t, dt) {
    const k = dt / 16.67;
    const speed = mode === "connecting" ? 2.2 : mode === "ok" ? 3 : mode === "error" ? 0.15 : 1;
    rot += 0.00035 * k * (mode === "error" ? 0 : speed);
    ctx.clearRect(0, 0, W, H);

    // Flowing background: particles in a drifting field on their own layer, which fades each
    // frame instead of clearing, so every particle leaves a streak. Connecting draws the flow in
    // toward the orchestrator, error turns the centre red and stills it.
    tctx.globalCompositeOperation = "destination-out";
    tctx.fillStyle = "rgba(0,0,0,0.1)"; tctx.fillRect(0, 0, W, H);
    tctx.globalCompositeOperation = col.dark ? "lighter" : "source-over";
    const fs = mode === "error" ? 0.35 : mode === "idle" ? 1 : 1.4;
    for (const p of dust) {
      const a = Math.sin(p.x * 0.0017 + t * 0.00007) * 1.7 + Math.cos(p.y * 0.0022 - t * 0.00005) * 1.7;
      let vx = Math.cos(a) * p.v, vy = Math.sin(a) * p.v;
      const dx = cx - p.x, dy = cy - p.y, d = Math.hypot(dx, dy) || 1;
      if (mode === "connecting" || mode === "ok") { const pull = mode === "ok" ? 1.4 : 0.7; vx += dx / d * pull; vy += dy / d * pull; }
      p.x += vx * k * fs; p.y += vy * k * fs;
      if (p.x < 0 || p.x > W || p.y < 0 || p.y > H || d < 12) { p.x = Math.random() * W; p.y = Math.random() * H; }
      const hot = mode === "error" && d < R * 0.9;
      tctx.globalAlpha = hot ? 0.35 : col.dark ? 0.13 : 0.11;
      tctx.fillStyle = hot ? col.err : p.h ? col.back : col.out;
      tctx.fillRect(p.x, p.y, 1.3, 1.3);
    }
    ctx.globalAlpha = 1; ctx.drawImage(trail, 0, 0, W, H);

    // spokes
    ctx.globalAlpha = 1; ctx.lineWidth = 1; ctx.strokeStyle = mode === "error" ? col.err : col.line;
    ctx.globalAlpha = mode === "error" ? 0.3 : 0.55;
    ctx.beginPath();
    workers.forEach((_, i) => { const [x, y] = agentPos(i); ctx.moveTo(cx, cy); ctx.lineTo(x, y); });
    ctx.stroke();

    // packets
    if (mode !== "error" && Math.random() < 0.03 * speed * k) spawn();
    ctx.globalCompositeOperation = col.dark ? "lighter" : "source-over";
    packets = packets.filter(p => {
      const [from, to, kind] = p.legs[p.leg];
      p.t += p.v * k * speed;
      if (p.t >= 1) { p.leg++; p.t = 0; if (p.leg >= p.legs.length) return false; return true; }
      const [x1, y1] = at(from), [x2, y2] = at(to);
      const e = p.t < 0.5 ? 2 * p.t * p.t : 1 - Math.pow(-2 * p.t + 2, 2) / 2;
      const x = x1 + (x2 - x1) * e, y = y1 + (y2 - y1) * e;
      const c = mode === "error" ? col.err : kind === "out" ? col.out : kind === "ok" ? col.ok : col.back;
      // a short comet tail along the edge, then a glow and a bright core
      const tb = Math.max(0, e - 0.12), tx = x1 + (x2 - x1) * tb, ty = y1 + (y2 - y1) * tb;
      const tg = ctx.createLinearGradient(tx, ty, x, y);
      tg.addColorStop(0, "transparent"); tg.addColorStop(1, c);
      ctx.globalAlpha = 0.55; ctx.strokeStyle = tg; ctx.lineWidth = 1.5;
      ctx.beginPath(); ctx.moveTo(tx, ty); ctx.lineTo(x, y); ctx.stroke();
      const g = ctx.createRadialGradient(x, y, 0, x, y, 10);
      g.addColorStop(0, c); g.addColorStop(1, "transparent");
      ctx.globalAlpha = 0.45; ctx.fillStyle = g; ctx.fillRect(x - 10, y - 10, 20, 20);
      ctx.globalAlpha = 0.9; ctx.fillStyle = c; ctx.beginPath(); ctx.arc(x, y, 2, 0, 7); ctx.fill();
      return true;
    });
    ctx.globalCompositeOperation = "source-over"; ctx.globalAlpha = 1;

    // agents
    ctx.textAlign = "center"; ctx.textBaseline = "top";
    workers.forEach((name, i) => {
      const [x, y] = agentPos(i);
      ctx.fillStyle = col.surface; ctx.strokeStyle = reviewers.has(name) ? col.back : col.line;
      ctx.lineWidth = 1.5; ctx.beginPath(); ctx.arc(x, y, 5, 0, 7); ctx.fill(); ctx.stroke();
      ctx.font = `12px ${col.mono}`; ctx.fillStyle = col.text; ctx.fillText(name, x, y + 10);
    });
    // coordinators
    coord.forEach(c => {
      const [x, y] = coordPos(c);
      const g = ctx.createRadialGradient(x, y, 0, x, y, 26);
      g.addColorStop(0, col[c[3]]); g.addColorStop(1, "transparent");
      ctx.fillStyle = g; ctx.fillRect(x - 26, y - 26, 52, 52);
      ctx.font = `12px ${col.font}`; ctx.fillStyle = col.strong; ctx.fillText(c[2], x, y + 8);
    });
    // orchestrator
    const pulse = mode === "ok" ? 1 + Math.sin(t * 0.008) * 0.15 : 1;
    const og = ctx.createRadialGradient(cx, cy, 0, cx, cy, 48 * pulse);
    og.addColorStop(0, mode === "error" ? col.err : mode === "ok" ? col.ok : col.out); og.addColorStop(1, "transparent");
    ctx.globalAlpha = 0.55; ctx.fillStyle = og; ctx.fillRect(cx - 60, cy - 60, 120, 120); ctx.globalAlpha = 1;
    ctx.fillStyle = col.surface; ctx.strokeStyle = mode === "error" ? col.err : col.out; ctx.lineWidth = 2;
    ctx.beginPath(); ctx.arc(cx, cy, 9, 0, 7); ctx.fill(); ctx.stroke();
    ctx.font = `600 13px ${col.font}`; ctx.fillStyle = col.strong; ctx.fillText("Orchestrator", cx, cy + 16);
  }

  function loop(t) {
    if (!running) return;
    frame(t, Math.min(50, t - (last || t))); last = t;
    requestAnimationFrame(loop);
  }
  function still() { // reduced motion: one settled frame with packets mid-flight
    packets = [];
    for (let i = 0; i < 24; i++) { spawn(); }
    packets.forEach(p => { p.t = Math.random(); });
    tctx.clearRect(0, 0, W, H);
    for (let i = 0; i < 60; i++) frame(0, 16.67);
  }
  function start() {
    running = false;
    if (reduce.matches || document.hidden) { still(); return; }
    running = true; last = 0; requestAnimationFrame(loop);
  }

  theme(); resize(); start();
  addEventListener("resize", () => { resize(); if (!running) still(); });
  document.addEventListener("visibilitychange", start);
  reduce.addEventListener("change", start);
  new MutationObserver(() => { theme(); tctx.clearRect(0, 0, W, H); if (!running) still(); })
    .observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });

  return { setMode(m) { mode = m; if (!running) still(); } };
};
