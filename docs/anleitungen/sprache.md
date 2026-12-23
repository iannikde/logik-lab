Eine Schaltung besteht aus Chips. Jeder Chip hat Eingänge, Ausgänge und dazwischen Zeilen, die sie verbinden.

```
chip Und {
  in a, b
  out y

  y = a & b
}
```

# Leitungen

| Schreibweise | Bedeutung |
|---|---|
| `in a, b[8]` | Eingänge, `b` ist 8 Leitungen breit |
| `out y` | Ausgang |
| `wire w[4]` | Leitung im Inneren mit fester Breite |
| `w = a & b` | verbindet dauerhaft, die Reihenfolge der Zeilen ist egal |
| `b[0]` | eine einzelne Leitung, 0 ist ganz rechts |
| `b[0..3]` | die Leitungen 0 bis 3 |
| `a ++ b` | legt Leitungen nebeneinander, `a` links |

# Rechnen

| Schreibweise | Bedeutung |
|---|---|
| `~a` | Nicht |
| `a & b` | Und |
| `a \| b` | Oder |
| `a ^ b` | Entweder-oder |
| `nand(a, b)`, `nor(a, b)` | Und und Oder, danach Nicht |
| `a + b`, `a - b`, `a * b` | rechnen, was nicht hineinpasst fällt links weg |
| `a == b`, `a != b`, `a < b` | vergleichen |
| `a << 1`, `a >> 1` | schieben |
| `s ? a : b` | wenn `s` 1 ist, dann `a`, sonst `b` |
| `any(b)`, `all(b)`, `parity(b)` | irgendein Bit, alle Bits, ungerade Zahl von Bits |
| `extend(b, 16)` | macht breiter, links mit Nullen |

Zahlen schreibst du als `12`, `0xFF` oder `0b1010`.

# Chips benutzen

Ein Chip aus einer anderen Datei wird mit `import` verfügbar. Danach zählen nur seine Eingänge und Ausgänge.

```
import "teile/addierer"

chip Rechner {
  in a[8], b[8]
  out y[8]

  plus = Addierer(a: a, b: b)
  y = plus.summe
}
```

`plus` ist der Name, unter dem der eingesetzte Chip hier läuft. Nach dem Punkt steht einer seiner Ausgänge. Hat ein Chip nur einen Ausgang, geht auch `y = Und(a, b)`.

# Merken

Ein Register behält seinen Wert bis zum nächsten Takt. Ein Speicher hat viele Zellen.

```
chip Zaehler {
  in an
  out wert[8]

  reg z[8] = 0
  z <- z + 1 when an
  wert = z
}
```

| Schreibweise | Bedeutung |
|---|---|
| `z <- z + 1` | neuer Wert ab dem nächsten Takt |
| `z <- 0 when stop` | nur, wenn `stop` 1 ist. Weiter unten stehende Zeilen gewinnen |
| `mem m[256][8]` | 256 Zellen mit je 8 Bit |
| `m[adresse]` | lesen |
| `m[adresse] <- wert when an` | schreiben |
| `mem rom[256][16] from "programm.asm"` | Speicher mit Startinhalt aus einer Datei |

# Auswählen und wiederholen

```
y = match wahl {
  0 => a + b
  1 => a - b
  2 | 3 => a & b
  else => 0
}

for i in 0..7 {
  y[i] = a[i] & b[i]
}
```

Mit `chip Addierer<N = 8>` bekommt ein Chip eine einstellbare Größe. Eingesetzt wird er dann als `Addierer<16>(a, b)`.

# Prüfen

Eine Wahrheitstabelle prüft den Chip bei jeder Änderung. Links stehen die Eingänge, rechts die erwarteten Ausgänge. `x` heißt: egal. Hat der Chip Register, ist jede Zeile ein Takt.

```
test Und {
  a b | y
  0 0 | 0
  0 1 | 0
  1 0 | 0
  1 1 | 1
}
```

# Geräte

Geräte gehören in den Hauptchip, der mit `main chip` beginnt.

| Gerät | Bedeutung |
|---|---|
| `s = Switch("Licht")` | Schalter, `s.on` ist sein Wert |
| `t = Button("Klingel")` | Taster, solange gedrückt |
| `Lamp(an, "Lampe")` | Lampe |
| `Display(wert, "Punkte")` | Zahlenanzeige |
| `Screen(64, 48, source: bild)` | Bildschirm, jede Speicherzelle ist ein Punkt |
| `TextScreen(40, 25, source: ram, start: 0xF000)` | Bildschirm aus Zeichen |
| `k = Keyboard()` | `k.code` letzte Taste, `k.count` zählt die Tasten, `k.down` gedrückt |
| `m = Mouse()` | `m.x`, `m.y`, `m.down` |
| `u = Clock()` | `u.ms`, `u.seconds` |

Die Breite des Bildspeichers bestimmt die Farben: 1 Bit schwarz-weiß, 4 Bit 16 Farben, 8 Bit 256 Farben, 16 und 24 Bit wie auf dem Handy.
