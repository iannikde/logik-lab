/** Bietet eine Datei zum Speichern an. */
export function download(fileName: string, data: Uint8Array): boolean {
  const url = URL.createObjectURL(new Blob([data as Uint8Array<ArrayBuffer>]));
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  link.click();
  // Sofort freigeben würde den Download in manchen Browsern abbrechen.
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
  return true;
}
