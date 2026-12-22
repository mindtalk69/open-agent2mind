import * as React from "react";
import { createFleetField, type FleetMode } from "./fleetField.js";

export function FleetCanvas({ mode }: { mode: FleetMode }) {
  const canvasRef = React.useRef<HTMLCanvasElement>(null);
  const fieldRef = React.useRef<ReturnType<typeof createFleetField> | null>(null);

  React.useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return undefined;
    const section = canvas.parentElement;

    // Reserve the brand above and the pitch below: the fleet lays out in
    // the free space between them while the flowing background still
    // covers the whole panel. Measured live so macOS insets, stacked
    // layout and font-driven pitch wraps all stay clear.
    const readBounds = () => {
      const hostWidth = section?.clientWidth || canvas.clientWidth || 1;
      const hostHeight = section?.clientHeight || canvas.clientHeight || 1;
      const full = { x: 0, y: 0, width: hostWidth, height: hostHeight };
      if (!section) return full;
      const brand = section.querySelector(".launcher-brand");
      const pitch = section.querySelector(".launcher-pitch");
      if (!brand || !pitch) return full;
      const hostRect = section.getBoundingClientRect();
      const brandRect = brand.getBoundingClientRect();
      const pitchRect = pitch.getBoundingClientRect();
      const top = brandRect.bottom - hostRect.top;
      const bottom = pitchRect.top - hostRect.top;
      if (!Number.isFinite(top) || !Number.isFinite(bottom) || bottom <= top) return full;
      return {
        x: 0,
        y: Math.max(0, top),
        width: hostWidth,
        height: Math.max(1, Math.min(bottom, hostHeight) - Math.max(0, top)),
      };
    };

    const field = createFleetField(canvas, {
      anchor: () => [0.5, 0.5],
      bounds: () => readBounds(),
    });
    fieldRef.current = field;
    field.setMode(mode);

    // The field already observes the section size; brand and pitch can
    // still move without it (font load, pitch wrap), so re-reserve then.
    const watched = [section?.querySelector(".launcher-brand"), section?.querySelector(".launcher-pitch")].filter(
      (element): element is Element => !!element,
    );
    const observers: ResizeObserver[] = [];
    for (const element of watched) {
      const observer = new ResizeObserver(() => field.refresh());
      observer.observe(element);
      observers.push(observer);
    }

    return () => {
      for (const observer of observers) observer.disconnect();
      field.destroy();
      fieldRef.current = null;
    };
  }, []);

  React.useEffect(() => {
    fieldRef.current?.setMode(mode);
  }, [mode]);

  return (
    <canvas
      ref={canvasRef}
      className="fleet-canvas"
      role="img"
      aria-label="An orchestrator dispatches work to a fleet of coding agents, routes results through reviewers, and accepts completed work."
    />
  );
}
