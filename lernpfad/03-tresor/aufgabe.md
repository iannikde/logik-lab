# Nur beide zusammen

Ein Tresor geht nur auf, wenn der **Schlüssel** steckt **und** die **Zahl** stimmt. Eines allein reicht nicht.

Dafür gibt es das Und-Gatter. Man schreibt es mit `&`:

```
y = a & b
```

Alle Möglichkeiten stehen in einer **Wahrheitstabelle**:

| a | b | a & b |
|---|---|---|
| 0 | 0 | 0 |
| 0 | 1 | 0 |
| 1 | 0 | 0 |
| 1 | 1 | 1 |

**Deine Aufgabe:** Verbinde beide Eingänge so, dass `offen` nur dann 1 ist, wenn beide 1 sind.
