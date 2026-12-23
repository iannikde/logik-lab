import type { Num } from "../requests/types";

export type Base = "dec" | "hex" | "bin";

/** Zeigt einen Wert in der gewählten Schreibweise. */
export function formatNumber(value: Num, width: number, base: Base): string {
  if (width === 1 || base === "dec") return String(value);
  const number = BigInt(value);
  return base === "hex"
    ? `0x${number
        .toString(16)
        .toUpperCase()
        .padStart(Math.ceil(width / 4), "0")}`
    : number.toString(2).padStart(width, "0");
}

/** Liest eine Eingabe. `null`, wenn sie keine Zahl ist oder nicht auf die Leitung passt. */
export function parseNumber(text: string, width: number, base: Base): Num | null {
  const clean = text.trim().replaceAll("_", "");
  const isPlain = /^\d+$/.test(clean);
  const literal = base === "bin" && /^[01]+$/.test(clean) ? `0b${clean}` : clean;
  if (!isPlain && !/^0x[0-9a-f]+$/i.test(literal) && !/^0b[01]+$/i.test(literal)) return null;
  const value = BigInt(literal);
  if (value >= 1n << BigInt(width)) return null;
  return value <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(value) : value.toString();
}

/** 1 234 567 mit schmalen Abständen, wie im Deutschen üblich. */
export const groupDigits = (value: number) => value.toLocaleString("de-DE").replaceAll(".", "\u202f");

/** „101 Mio. Takte pro Sekunde“ */
export function formatSpeed(perSecond: number): string {
  if (perSecond >= 1_000_000) {
    const millions = perSecond / 1_000_000;
    return `${millions.toLocaleString("de-DE", { maximumFractionDigits: millions < 10 ? 1 : 0 })} Mio. Takte pro Sekunde`;
  }
  return `${groupDigits(Math.round(perSecond))} Takte pro Sekunde`;
}
