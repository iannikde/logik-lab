/** 16 Farben wie bei frühen Heimcomputern, für Text und für Bilder mit 4 Bit je Punkt. */
const PALETTE = [
  0x000000, 0x2438a8, 0x1c8c3c, 0x1c8c94, 0xa82a2a, 0x90309c, 0xa8641c, 0xb8c0bc, 0x5c6660, 0x6488ff, 0x6ce48c, 0x74e8f0, 0xff7868,
  0xf088f8, 0xffe060, 0xffffff,
];

const scale = (value: number, bits: number) => Math.round((value * 255) / ((1 << bits) - 1));

/** Rechnet einen Speicherwert in eine Farbe um. Die Breite des Speichers bestimmt die Farbtiefe. */
export function colorOf(value: number, width: number): number {
  if (width === 1) return value ? 0xffffff : 0;
  if (width <= 4) return PALETTE[value & 15] ?? 0;
  if (width <= 8) return (scale(value >> 5, 3) << 16) | (scale((value >> 2) & 7, 3) << 8) | scale(value & 3, 2);
  if (width <= 16) return (scale(value >> 11, 5) << 16) | (scale((value >> 5) & 63, 6) << 8) | scale(value & 31, 5);
  return value & 0xffffff;
}

export function paintPixels(canvas: HTMLCanvasElement, cells: Uint32Array, width: number, height: number, depth: number) {
  const context = canvas.getContext("2d");
  if (!context) return;
  const image = context.createImageData(width, height);
  const pixels = new Uint32Array(image.data.buffer);
  for (let i = 0; i < pixels.length; i++) {
    const color = colorOf(cells[i] ?? 0, depth);
    // Im Speicher liegt Rot zuerst, als Zahl gelesen steht es deshalb hinten.
    pixels[i] = 0xff000000 | ((color & 0xff) << 16) | (color & 0xff00) | (color >> 16);
  }
  context.putImageData(image, 0, 0);
}

/** Fast quadratisch wie bei frühen Heimcomputern, damit 40 mal 25 Zeichen ein breites Bild ergeben. */
export const CELL = { width: 12, height: 17 };
const SHARP = 2;

const css = (color: number) => `#${color.toString(16).padStart(6, "0")}`;

/** Zeichnet nur Zeichen, die sich geändert haben. */
export function paintText(canvas: HTMLCanvasElement, cells: Uint32Array, before: Uint32Array | null, columns: number) {
  const context = canvas.getContext("2d");
  if (!context) return;
  context.setTransform(SHARP, 0, 0, SHARP, 0, 0);
  context.font = `17.5px "Atkinson Hyperlegible Mono Variable", monospace`;
  context.textBaseline = "middle";
  context.textAlign = "center";
  cells.forEach((cell, index) => {
    if (before && before[index] === cell) return;
    const x = (index % columns) * CELL.width;
    const y = Math.floor(index / columns) * CELL.height;
    context.fillStyle = css(PALETTE[(cell >> 12) & 15] ?? 0);
    context.fillRect(x, y, CELL.width, CELL.height);
    const code = cell & 255;
    if (code <= 32) return;
    const ink = (cell >> 8) & 15;
    context.fillStyle = css(PALETTE[ink === 0 ? 15 : ink] ?? 0);
    if (code === 219) context.fillRect(x, y, CELL.width, CELL.height);
    else context.fillText(String.fromCharCode(code), x + CELL.width / 2, y + CELL.height / 2 + 1);
  });
}

export const textCanvasSize = (columns: number, rows: number) => ({
  width: columns * CELL.width * SHARP,
  height: rows * CELL.height * SHARP,
});
