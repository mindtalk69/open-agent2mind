const DEFAULT_WORKERS = [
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

const DEFAULT_REVIEWERS = ["codebuddy", "kilocode"];
const MODES = new Set(["idle", "connecting", "error", "ok"]);

export function createFleetField(canvas, options = {}) {
  const context = canvas.getContext("2d");
  if (!context) {
    return { setMode() {}, refresh() {}, destroy() {} };
  }

  const documentRef = canvas.ownerDocument || document;
  const windowRef = documentRef.defaultView || window;
  const root = documentRef.documentElement;
  const host = canvas.parentElement || canvas;
  const workers = options.workers?.length ? [...options.workers] : [...DEFAULT_WORKERS];
  const reviewers = new Set(options.reviewers?.length ? options.reviewers : DEFAULT_REVIEWERS);
  const anchor = options.anchor || (() => [0.5, 0.43]);
  const boundsOption = typeof options.bounds === "function" ? options.bounds : null;
  const motionQuery = windowRef.matchMedia("(prefers-reduced-motion: reduce)");
  const trail = documentRef.createElement("canvas");
  const trailContext = trail.getContext("2d");

  if (!trailContext) {
    return { setMode() {}, refresh() {}, destroy() {} };
  }

  let colors = {};
  let width = 1;
  let height = 1;
  let ratio = 1;
  let centerX = 0;
  let centerY = 0;
  let radius = 0;
  let rotation = 0;
  let mode = "idle";
  let particles = [];
  let fadeTick = 0;
  let packets = [];
  let frameId = null;
  let previousTime = 0;
  let destroyed = false;
  let spawnClock = 0;

  const css = (name) => windowRef.getComputedStyle(root).getPropertyValue(name).trim();

  function readTheme() {
    colors = {
      orchestrator: css("--orchestrator"),
      selection: css("--selection"),
      success: css("--success"),
      error: css("--error"),
      edge: css("--edge-result"),
      hermes: css("--glow-hermes"),
      jev: css("--glow-jev"),
      surface: css("--surface"),
      primary: css("--text-primary"),
      secondary: css("--text-secondary"),
      sans: css("--font-sans"),
      mono: css("--font-mono"),
    };
  }

  function clearTrails() {
    trailContext.save();
    trailContext.setTransform(1, 0, 0, 1, 0, 0);
    trailContext.clearRect(0, 0, trail.width, trail.height);
    trailContext.restore();
  }

  function seedParticles() {
    const count = Math.min(360, Math.max(90, Math.round((width * height) / 3000)));
    particles = Array.from({ length: count }, (_, index) => ({
      x: Math.random() * width,
      y: Math.random() * height,
      speed: 0.18 + Math.random() * 0.34,
      alternate: index % 4 === 0,
    }));
  }

  // The reserved area the fleet must stay inside, in CSS pixels relative
  // to the host's top-left. Without a `bounds` option the whole host is
  // used, exactly as before.
  function readArea() {
    const full = { x: 0, y: 0, width, height, restricted: false };
    if (!boundsOption) return full;
    let area;
    try {
      area = boundsOption(width, height);
    } catch {
      return full;
    }
    if (!area) return full;
    const x = Number(area.x);
    const y = Number(area.y);
    const areaWidth = Number(area.width);
    const areaHeight = Number(area.height);
    if (![x, y, areaWidth, areaHeight].every(Number.isFinite)) return full;
    const clampedX = Math.min(Math.max(0, x), width);
    const clampedY = Math.min(Math.max(0, y), height);
    const clampedWidth = Math.max(1, Math.min(areaWidth, width - clampedX));
    const clampedHeight = Math.max(1, Math.min(areaHeight, height - clampedY));
    if (clampedWidth < 64 || clampedHeight < 64) return full;
    return { x: clampedX, y: clampedY, width: clampedWidth, height: clampedHeight, restricted: true };
  }

  function resize() {
    ratio = Math.min(windowRef.devicePixelRatio || 1, 2);
    width = Math.max(1, host.clientWidth || canvas.clientWidth || 1);
    height = Math.max(1, host.clientHeight || canvas.clientHeight || 1);
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    trail.width = Math.round(width * ratio);
    trail.height = Math.round(height * ratio);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    trailContext.setTransform(ratio, 0, 0, ratio, 0, 0);
    const [anchorX, anchorY] = anchor(width, height);
    const area = readArea();
    centerX = area.x + area.width * anchorX;
    centerY = area.y + area.height * anchorY;
    if (area.restricted) {
      // Keep every node and label inside the reserved area: the ring is
      // squashed vertically (0.76), labels sit ~21px below their node, and
      // centered labels extend ~32px sideways.
      const halfWidth = Math.min(centerX - area.x, area.x + area.width - centerX);
      const halfHeight = Math.min(centerY - area.y, area.y + area.height - centerY);
      radius = Math.max(1, Math.min(width * 0.4, halfWidth - 32, (halfHeight - 28) / 0.76, 300));
    } else {
      radius = Math.max(84, Math.min(width * 0.4, height * 0.34, 300));
    }
    packets = [];
    seedParticles();
    clearTrails();
  }

  function workerPosition(index) {
    const angle = rotation + (index / workers.length) * Math.PI * 2 - Math.PI / 2;
    const ring = radius * (index % 2 ? 0.82 : 1);
    return [centerX + Math.cos(angle) * ring, centerY + Math.sin(angle) * ring * 0.76];
  }

  function pointFor(value) {
    return value === "center" ? [centerX, centerY] : workerPosition(value);
  }

  function spawnPacket() {
    const eligible = workers
      .map((name, index) => ({ name, index }))
      .filter(({ name }) => !reviewers.has(name));
    if (!eligible.length || packets.length >= 4) return;
    const worker = eligible[Math.floor(Math.random() * eligible.length)].index;
    const reviewerIndexes = workers
      .map((name, index) => (reviewers.has(name) ? index : -1))
      .filter((index) => index >= 0);
    const reviewer = reviewerIndexes[Math.floor(Math.random() * reviewerIndexes.length)];
    const legs = reviewerIndexes.length
      ? [["center", worker, "dispatch"], [worker, reviewer, "result"], [reviewer, "center", "accepted"]]
      : [["center", worker, "dispatch"], [worker, "center", "accepted"]];
    packets.push({ legs, leg: 0, progress: 0, speed: 0.0011 + Math.random() * 0.00035 });
  }

  function drawFlow(time, step) {
    trailContext.save();
    // Fade in larger, less frequent steps: with a small per-frame alpha, 8-bit
    // rounding never reaches zero and old trails pile up as dark scribbles.
    fadeTick = (fadeTick + 1) % 6;
    if (fadeTick === 0) {
      trailContext.globalCompositeOperation = "destination-out";
      trailContext.globalAlpha = mode === "error" ? 0.12 : 0.23;
      trailContext.fillStyle = colors.surface;
      trailContext.fillRect(0, 0, width, height);
      trailContext.globalCompositeOperation = "source-over";
    }

    const pace = mode === "error" ? 0.18 : mode === "idle" ? 0.7 : 1.05;
    for (const particle of particles) {
      const angle =
        Math.sin(particle.x * 0.006 + time * 0.00008) * 1.2 +
        Math.cos(particle.y * 0.005 - time * 0.00006) * 1.15;
      let velocityX = Math.cos(angle) * particle.speed;
      let velocityY = Math.sin(angle) * particle.speed;
      const deltaX = centerX - particle.x;
      const deltaY = centerY - particle.y;
      const distance = Math.hypot(deltaX, deltaY) || 1;
      if (mode === "connecting" || mode === "ok") {
        const pull = mode === "ok" ? 0.72 : 0.46;
        velocityX += (deltaX / distance) * pull;
        velocityY += (deltaY / distance) * pull;
      }
      particle.x += velocityX * step * pace;
      particle.y += velocityY * step * pace;
      if (
        particle.x < 0 ||
        particle.x > width ||
        particle.y < 0 ||
        particle.y > height ||
        ((mode === "connecting" || mode === "ok") && distance < 14)
      ) {
        particle.x = Math.random() * width;
        particle.y = Math.random() * height;
      }
      trailContext.globalAlpha = mode === "error" && distance < radius ? 0.65 : 0.45;
      trailContext.fillStyle =
        mode === "error" && distance < radius
          ? colors.error
          : particle.alternate
            ? colors.selection
            : colors.orchestrator;
      trailContext.fillRect(particle.x, particle.y, 2, 2);
    }
    trailContext.restore();
    context.drawImage(trail, 0, 0, width, height);
  }

  function drawPacket(packet, step, speedFactor) {
    const [from, to, kind] = packet.legs[packet.leg];
    packet.progress += packet.speed * step * speedFactor;
    if (packet.progress >= 1) {
      packet.leg += 1;
      packet.progress = 0;
      return packet.leg < packet.legs.length;
    }
    const [fromX, fromY] = pointFor(from);
    const [toX, toY] = pointFor(to);
    const progress = packet.progress;
    const eased = progress < 0.5 ? 2 * progress * progress : 1 - Math.pow(-2 * progress + 2, 2) / 2;
    const x = fromX + (toX - fromX) * eased;
    const y = fromY + (toY - fromY) * eased;
    const color = kind === "dispatch" ? colors.orchestrator : kind === "accepted" ? colors.success : colors.selection;

    context.save();
    context.strokeStyle = color;
    context.fillStyle = color;
    context.globalAlpha = 0.46;
    context.lineWidth = 1.5;
    context.beginPath();
    context.moveTo(fromX + (toX - fromX) * Math.max(0, eased - 0.1), fromY + (toY - fromY) * Math.max(0, eased - 0.1));
    context.lineTo(x, y);
    context.stroke();
    context.globalAlpha = 0.92;
    context.beginPath();
    context.arc(x, y, 2.2, 0, Math.PI * 2);
    context.fill();
    context.restore();
    return true;
  }

  function draw(time, elapsed, settled = false) {
    const step = Math.max(0.1, Math.min(3, elapsed / 16.67));
    const speedFactor = mode === "connecting" ? 1.45 : mode === "ok" ? 1.8 : mode === "error" ? 0.14 : 0.72;
    if (!settled) rotation += 0.00016 * step * (mode === "error" ? 0.08 : speedFactor);
    context.clearRect(0, 0, width, height);
    drawFlow(time, settled ? 0 : step);

    context.save();
    context.strokeStyle = mode === "error" ? colors.error : colors.edge;
    context.globalAlpha = mode === "error" ? 0.24 : 0.52;
    context.lineWidth = 1;
    context.beginPath();
    workers.forEach((_, index) => {
      const [x, y] = workerPosition(index);
      context.moveTo(centerX, centerY);
      context.lineTo(x, y);
    });
    context.stroke();
    context.restore();

    if (!settled && mode !== "error") {
      spawnClock += elapsed;
      const interval = mode === "idle" ? 2600 : mode === "connecting" ? 1500 : 1100;
      if (spawnClock >= interval) {
        spawnClock = 0;
        spawnPacket();
      }
    }
    packets = packets.filter((packet) => drawPacket(packet, settled ? 0 : step, speedFactor));

    context.textAlign = "center";
    context.textBaseline = "top";
    workers.forEach((name, index) => {
      const [x, y] = workerPosition(index);
      context.fillStyle = colors.surface;
      context.strokeStyle = reviewers.has(name) ? colors.selection : colors.edge;
      context.lineWidth = reviewers.has(name) ? 1.5 : 1;
      context.beginPath();
      context.arc(x, y, reviewers.has(name) ? 5 : 4, 0, Math.PI * 2);
      context.fill();
      context.stroke();
      context.font = `11px ${colors.mono}`;
      context.fillStyle = colors.secondary;
      context.fillText(name, x, y + 9);
    });

    const coordinators = [
      [-0.24, -0.19, "Hermes", colors.hermes],
      [0.24, -0.19, "JEV", colors.jev],
    ];
    for (const [offsetX, offsetY, label, color] of coordinators) {
      const x = centerX + offsetX * radius;
      const y = centerY + offsetY * radius;
      const glow = context.createRadialGradient(x, y, 0, x, y, 24);
      glow.addColorStop(0, color);
      glow.addColorStop(1, "transparent");
      context.fillStyle = glow;
      context.fillRect(x - 24, y - 24, 48, 48);
      context.font = `11px ${colors.sans}`;
      context.fillStyle = colors.primary;
      context.fillText(label, x, y + 7);
    }

    const centerColor = mode === "error" ? colors.error : mode === "ok" ? colors.success : colors.orchestrator;
    const glow = context.createRadialGradient(centerX, centerY, 0, centerX, centerY, 52);
    glow.addColorStop(0, centerColor);
    glow.addColorStop(1, "transparent");
    context.save();
    context.globalAlpha = mode === "error" ? 0.52 : 0.4;
    context.fillStyle = glow;
    context.fillRect(centerX - 58, centerY - 58, 116, 116);
    context.restore();
    context.fillStyle = colors.surface;
    context.strokeStyle = centerColor;
    context.lineWidth = 2;
    context.beginPath();
    context.arc(centerX, centerY, 9, 0, Math.PI * 2);
    context.fill();
    context.stroke();
    context.font = `600 12px ${colors.sans}`;
    context.fillStyle = colors.primary;
    context.fillText("Orchestrator", centerX, centerY + 16);
  }

  function drawStill() {
    if (destroyed) return;
    if (!packets.length && mode !== "error") {
      spawnPacket();
      if (packets[0]) packets[0].progress = 0.56;
    }
    draw(0, 0, true);
  }

  function stopAnimation() {
    if (frameId !== null) {
      windowRef.cancelAnimationFrame(frameId);
      frameId = null;
    }
    previousTime = 0;
  }

  function animate(time) {
    if (destroyed || documentRef.hidden || motionQuery.matches) {
      frameId = null;
      return;
    }
    const elapsed = previousTime ? Math.min(50, time - previousTime) : 16.67;
    previousTime = time;
    draw(time, elapsed);
    frameId = windowRef.requestAnimationFrame(animate);
  }

  function syncAnimation() {
    stopAnimation();
    if (destroyed || documentRef.hidden) return;
    if (motionQuery.matches) {
      drawStill();
      return;
    }
    frameId = windowRef.requestAnimationFrame(animate);
  }

  function handleResize() {
    resize();
    if (motionQuery.matches && !documentRef.hidden) drawStill();
  }

  function handleThemeChange() {
    readTheme();
    clearTrails();
    if (!documentRef.hidden) drawStill();
  }

  const resizeObserver = new windowRef.ResizeObserver(handleResize);
  const themeObserver = new windowRef.MutationObserver(handleThemeChange);
  const handleVisibility = () => syncAnimation();
  const handleMotion = () => syncAnimation();

  readTheme();
  resize();
  resizeObserver.observe(host);
  themeObserver.observe(root, { attributes: true, attributeFilter: ["data-theme"] });
  documentRef.addEventListener("visibilitychange", handleVisibility);
  motionQuery.addEventListener("change", handleMotion);
  syncAnimation();

  return {
    setMode(nextMode) {
      if (destroyed || !MODES.has(nextMode) || nextMode === mode) return;
      mode = nextMode;
      packets = [];
      spawnClock = 0;
      clearTrails();
      if (motionQuery.matches && !documentRef.hidden) drawStill();
    },
    refresh() {
      if (destroyed) return;
      handleResize();
    },
    destroy() {
      if (destroyed) return;
      destroyed = true;
      stopAnimation();
      documentRef.removeEventListener("visibilitychange", handleVisibility);
      motionQuery.removeEventListener("change", handleMotion);
      resizeObserver.disconnect();
      themeObserver.disconnect();
      packets = [];
      particles = [];
    },
  };
}
