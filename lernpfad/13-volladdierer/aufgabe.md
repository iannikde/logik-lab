# Mit Übertrag

Beim schriftlichen Rechnen kommt ab der zweiten Stelle noch etwas dazu: der Übertrag von rechts. Ein **Volladdierer** zählt deshalb drei Stellen zusammen.

Er besteht aus zwei Halbaddierern. Einen Chip mit mehreren Ausgängen setzt du ein, indem du ihm einen Namen gibst. Seine Ausgänge erreichst du mit einem Punkt:

```
erst = Halbaddierer(a, b)
```

Danach sind `erst.summe` und `erst.uebertrag` normale Leitungen.

**Deine Aufgabe:** Zähle erst `a` und `b` zusammen und dann den Übertrag `rein` dazu. `raus` ist 1, wenn einer der beiden Halbaddierer einen Übertrag hatte.
