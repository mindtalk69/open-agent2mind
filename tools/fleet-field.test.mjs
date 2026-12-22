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
      fillText() {},
      createRadialGradient() { return gradient; },
    },
    { set(target, key, value) { target[key] = value; return true; } },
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

  return { canvas, frames, listeners, mediaListeners, observers };
}

test("reduced motion draws without scheduling animation frames", () => {
  const harness = createHarness({ reducedMotion: true });
  const field = createFleetField(harness.canvas);

  assert.equal(harness.frames.size, 0);
  field.setMode("connecting");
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
