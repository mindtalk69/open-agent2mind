import * as React from "react";
import { createFleetField, type FleetMode } from "./fleetField.js";

export function FleetCanvas({ mode }: { mode: FleetMode }) {
  const canvasRef = React.useRef<HTMLCanvasElement>(null);
  const fieldRef = React.useRef<ReturnType<typeof createFleetField> | null>(null);

  React.useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return undefined;

    const field = createFleetField(canvas, { anchor: () => [0.5, 0.43] });
    fieldRef.current = field;
    field.setMode(mode);

    return () => {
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
