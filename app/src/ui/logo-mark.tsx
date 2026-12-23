/** Ein Und-Gatter mit zwei Eingängen, einer davon unter Strom. */
export function LogoMark({ size = 26 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 26 26" fill="none" strokeWidth={2} aria-hidden>
      <path d="M1 9h6" className="stroke-board-on" />
      <path d="M1 17h6M19 13h6" className="stroke-board-off" />
      <path d="M7 4h5a9 9 0 0 1 0 18H7z" className="stroke-board-print" />
    </svg>
  );
}
