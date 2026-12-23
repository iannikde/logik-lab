# Vier Kerne auf einmal

Eine Grafikkarte ist nicht schneller getaktet als ein Prozessor. Sie hat nur viel mehr Kerne, die **alle dasselbe** tun, jeder mit anderen Zahlen. Das nennt man **SIMD**: ein Befehl, viele Daten.

Die Eingänge `a` und `b` tragen je vier Zahlen nebeneinander. Kern `i` bekommt davon die acht Leitungen ab Stelle `i * 8`:

```
a[i * 8 .. i * 8 + 7]
```

**Deine Aufgabe:** Setze mit `for` vier Kerne ein, die gleichzeitig rechnen. Ihre Summen kommen nebeneinander nach `summen`, Kern 0 ganz rechts.

Im Beispiel „Grafikkarte“ siehst du, wie ein Prozessor solchen Kernen Arbeit gibt, während er selbst etwas anderes macht.
