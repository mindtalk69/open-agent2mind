export type FleetMode = "idle" | "connecting" | "error" | "ok";

export interface FleetFieldOptions {
  anchor?: (width: number, height: number) => readonly [number, number];
  workers?: string[];
  reviewers?: string[];
}

export interface FleetField {
  setMode(mode: FleetMode): void;
  destroy(): void;
}

export function createFleetField(canvas: HTMLCanvasElement, options?: FleetFieldOptions): FleetField;
