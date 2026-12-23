# Vier Stellen

Mehrere Leitungen nebeneinander heißen **Bus**. `a[4]` ist ein Bus aus vier Leitungen und kann die Zahlen 0 bis 15 tragen. Einzelne Leitungen holst du mit einer Nummer heraus. `a[0]` ist die rechte Stelle, `a[3]` die linke.

```
s0 = Volladdierer(a[0], b[0], 0)
summe[0] = s0.summe
```

Der Übertrag wandert von rechts nach links durch die Kette: Was bei `s0` herauskommt, geht bei `s1` als `rein` hinein.

**Deine Aufgabe:** Setze vier Volladdierer hintereinander. Der letzte Übertrag geht nach `raus`.

Unter dem Schaltplan kannst du Zahlen eintippen und zwischen dezimal und binär wechseln.
