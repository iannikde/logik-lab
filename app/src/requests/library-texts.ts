/**
 * Beispiele und Lernpfad liegen als normale Projekte im Repository und kommen als ein einziges Paket in die App.
 * Eigene Datei, damit die Oberfläche schon steht, während dieses Paket lädt.
 */
export const exampleTexts = import.meta.glob<string>("../../../beispiele/**/*.{chip,asm,isa,json,md}", {
  query: "?raw",
  import: "default",
  eager: true,
});

export const lessonTexts = import.meta.glob<string>("../../../lernpfad/**/*.{chip,asm,isa,json,md}", {
  query: "?raw",
  import: "default",
  eager: true,
});
