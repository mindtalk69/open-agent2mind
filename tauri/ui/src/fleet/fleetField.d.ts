export type FleetMode = "idle" | "connecting" | "error" | "ok";

export interface FleetArea {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface FleetFieldOptions {
  anchor?: (width: number, height: number) => readonly [number, number];
  bounds?: (width: number, height: number) => FleetArea | null | undefined;
  workers?: string[];
  reviewers?: string[];
}

export interface FleetField {
  setMode(mode: FleetMode): void;
  refresh(): void;
  destroy(): void;
}

export function createFleetField(canvas: HTMLCanvasElement, options?: FleetFieldOptions): FleetField;
