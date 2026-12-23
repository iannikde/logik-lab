const SPECIAL: Record<string, number> = {
  Backspace: 8,
  Tab: 9,
  Enter: 10,
  ArrowLeft: 17,
  ArrowUp: 18,
  ArrowRight: 19,
  ArrowDown: 20,
  Escape: 27,
};

/** Zeichencode einer Taste für das Bauteil Keyboard, oder `null` für Tasten wie Umschalt. */
export function keyCode(key: string): number | null {
  const special = SPECIAL[key];
  if (special !== undefined) return special;
  const code = [...key].length === 1 ? (key.codePointAt(0) ?? 0) : 0;
  return code >= 32 && code < 256 ? code : null;
}
