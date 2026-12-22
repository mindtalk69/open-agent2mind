import assert from "node:assert/strict";
import test from "node:test";
import { createFleetField } from "../tauri/ui/src/fleet/fleetField.js";

function createHarness({ reducedMotion = false } = {}) {
  const listeners = new Map();
  const mediaListeners = new Set();
  const observers = [];
  const frames = new Map();
  let nextFrame = 1;

  const gradient = { addColorStop() {} };
  const fills = [];
  let currentFont = "";
  const context = new Proxy(
    {
      canvas: null,
      save() {},
      restore() {},
      setTransform() {},
      clearRect() {},
      fillRect() {},
      drawImage() {},
      beginPath() {},
      moveTo() {},
      lineTo() {},
      stroke() {},
      fill() {},
      arc() {},
      fillText(text, x, y) { fills.push({ text: String(text), x, y, font: currentFont }); },
      createRadialGradient() { return gradient; },
    },
    {
      set(target, key, value) {
        target[key] = value;
        if (key === "font") currentFont = String(value);
        return true;
      },
    },
  );

  const makeCanvas = () => {
    const value = { width: 0, height: 0, clientWidth: 800, clientHeight: 600, getContext: () => context };
    context.canvas = value;
    return value;
  };
  const root = {};
  const media = {
    matches: reducedMotion,
    addEventListener(type, listener) { if (type === "change") mediaListeners.add(listener); },
    removeEventListener(type, listener) { if (type === "change") mediaListeners.delete(listener); },
  };
  class Observer {
    constructor(callback) {
      this.callback = callback;
      this.disconnected = false;
      observers.push(this);
    }
    observe() {}
    disconnect() { this.disconnected = true; }
  }
  const windowRef = {
    devicePixelRatio: 3,
    ResizeObserver: Observer,
    MutationObserver: Observer,
    matchMedia: () => media,
    getComputedStyle: () => ({ getPropertyValue: (name) => name }),
    requestAnimationFrame(callback) {
      const id = nextFrame++;
      frames.set(id, callback);
      return id;
    },
    cancelAnimationFrame(id) { frames.delete(id); },
  };
  const documentRef = {
    defaultView: windowRef,
    documentElement: root,
    hidden: false,
    createElement: () => makeCanvas(),
    addEventListener(type, listener) { listeners.set(type, listener); },
    removeEventListener(type, listener) {
      if (listeners.get(type) === listener) listeners.delete(type);
    },
  };
  const canvas = makeCanvas();
  canvas.ownerDocument = documentRef;
  canvas.parentElement = { clientWidth: 800, clientHeight: 600 };

  return { canvas, frames, listeners, mediaListeners, observers, fills };
}

test("reduced motion draws without scheduling animation frames", () => {
  const harness = createHarness({ reducedMotion: true });
  const field = createFleetField(harness.canvas);

  assert.equal(harness.frames.size, 0);
  field.setMode("connecting");
  assert.equal(harness.frames.size, 0);
  field.destroy();
});

const WORKER_NAMES = [
  "codex",
  "agy",
  "pi",
  "opencode",
  "codebuddy",
  "kilocode",
  "muse",
  "goose",
  "kimi",
  "qwen",
  "cline",
  "copilot",
  "aider",
  "dsh",
  "omp",
];

// Every worker label is drawn with textAlign center and textBaseline top,
// so (x, y) is the label's top-center and its node sits 9px above it.
function assertLabelsInside(fills, area) {
  assert.ok(fills.length > 0, "expected labels to be drawn");
  for (const fill of fills) {
    const half = 32;
    assert.ok(fill.x - half >= area.x, `${fill.text} label clears the left edge`);
    assert.ok(fill.x + half <= area.x + area.width, `${fill.text} label clears the right edge`);
    assert.ok(fill.y >= area.y, `${fill.text} label clears the top edge`);
    assert.ok(fill.y + 14 <= area.y + area.height, `${fill.text} label clears the bottom edge`);
    if (WORKER_NAMES.includes(fill.text)) {
      assert.ok(fill.y - 9 - 6 >= area.y, `${fill.text} node clears the top edge`);
      assert.ok(fill.y - 9 + 6 <= area.y + area.height, `${fill.text} node clears the bottom edge`);
    }
  }
}

test("bounds keeps every node and label inside the reserved area", () => {
  const harness = createHarness({ reducedMotion: true });
  const area = { x: 0, y: 120, width: 800, height: 360 };
  const field = createFleetField(harness.canvas, {
    anchor: () => [0.5, 0.5],
    bounds: () => ({ ...area }),
  });

  assert.equal(harness.frames.size, 0);
  const drawn = harness.fills.map((fill) => fill.text);
  for (const name of [...WORKER_NAMES, "Hermes", "JEV", "Orchestrator"]) {
    assert.ok(drawn.includes(name), `expected ${name} to be drawn`);
  }
  assertLabelsInside(harness.fills, area);
  field.destroy();
});

test("bounds fits a small stacked panel without touching the reserved edges", () => {
  const harness = createHarness({ reducedMotion: true });
  harness.canvas.parentElement = { clientWidth: 372, clientHeight: 420 };
  const area = { x: 0, y: 88, width: 372, height: 200 };
  const field = createFleetField(harness.canvas, {
    anchor: () => [0.5, 0.5],
    bounds: () => ({ ...area }),
  });

  assertLabelsInside(harness.fills, area);
  field.destroy();
});

test("refresh re-reads bounds without scheduling animation frames", () => {
  const harness = createHarness({ reducedMotion: true });
  let top = 120;
  const field = createFleetField(harness.canvas, {
    anchor: () => [0.5, 0.5],
    bounds: () => ({ x: 0, y: top, width: 800, height: 360 }),
  });
  const first = harness.fills.length;

  top = 100;
  field.refresh();

  assert.ok(harness.fills.length > first, "refresh should redraw with the new bounds");
  assertLabelsInside(harness.fills.slice(first), { x: 0, y: 100, width: 800, height: 360 });
  assert.equal(harness.frames.size, 0);
  field.destroy();
});

test("destroy cancels animation and removes listeners and observers", () => {
  const harness = createHarness();
  const field = createFleetField(harness.canvas);

  assert.equal(harness.frames.size, 1);
  assert.equal(harness.listeners.size, 1);
  assert.equal(harness.mediaListeners.size, 1);

  field.destroy();
  field.destroy();

  assert.equal(harness.frames.size, 0);
  assert.equal(harness.listeners.size, 0);
  assert.equal(harness.mediaListeners.size, 0);
  assert.equal(harness.observers.length, 2);
  assert.ok(harness.observers.every((observer) => observer.disconnected));
});

test('without a 2d context the field still accepts every call', () => {
  const field = createFleetField({ getContext: () => null });
  field.setMode('ok');
  field.refresh();
  field.destroy();
});
