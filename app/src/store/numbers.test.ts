import { expect, it } from "vitest";

import { formatNumber, formatSpeed, parseNumber } from "./numbers";

it("zeigt Werte dezimal, hexadezimal und binär", () => {
  expect(formatNumber(10, 8, "dec")).toBe("10");
  expect(formatNumber(10, 12, "hex")).toBe("0x00A");
  expect(formatNumber(10, 6, "bin")).toBe("001010");
  expect(formatNumber("18446744073709551615", 64, "hex")).toBe("0xFFFFFFFFFFFFFFFF");
});

it("liest Eingaben und lehnt zu große ab", () => {
  expect(parseNumber("0xff", 8, "dec")).toBe(255);
  expect(parseNumber("101", 3, "bin")).toBe(5);
  expect(parseNumber("256", 8, "dec")).toBeNull();
  expect(parseNumber("zwei", 8, "dec")).toBeNull();
  expect(parseNumber("18446744073709551615", 64, "dec")).toBe("18446744073709551615");
});

it("nennt große Geschwindigkeiten in Millionen", () => {
  expect(formatSpeed(101_300_000)).toBe("101 Mio. Takte pro Sekunde");
  expect(formatSpeed(2_500_000)).toBe("2,5 Mio. Takte pro Sekunde");
  expect(formatSpeed(950)).toBe("950 Takte pro Sekunde");
});
