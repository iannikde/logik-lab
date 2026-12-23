# Das Rechenwerk

Das Herz jedes Prozessors ist das **Rechenwerk**. Es bekommt zwei Zahlen und einen Code, der sagt, was damit geschehen soll:

| op | Ergebnis |
|---|---|
| 0 | a + b |
| 1 | a - b |
| 2 | a & b |
| 3 | a \| b |

Ab hier darfst du `+` und `-` direkt schreiben. Wie ein Addierer von innen aussieht, weißt du ja jetzt.

Zwischen mehreren Möglichkeiten wählst du mit `match`:

```
y = match op {
  0 => a + b
  else => 0
}
```

Dazu kommt ein zweiter Ausgang `null`. Er ist 1, wenn das Ergebnis 0 ist. Damit kann ein Prozessor später entscheiden, ob zwei Zahlen gleich sind.

**Deine Aufgabe:** Ergänze die fehlenden Rechenarten und den Ausgang `null`.
