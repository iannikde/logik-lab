import type { Device } from "./types";

type ScreenDevice = Extract<Device, { kind: "screen" | "textScreen" }>;

export function screenCells(device: ScreenDevice): number {
  return device.kind === "screen" ? device.width * device.height : device.columns * device.rows;
}
