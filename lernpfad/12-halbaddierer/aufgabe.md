# Eins und eins

Computer rechnen nur mit 0 und 1. Trotzdem können sie jede Zahl darstellen, weil jede Stelle doppelt so viel wert ist wie die rechts daneben:

| Dezimal | Binär |
|---|---|
| 0 | 00 |
| 1 | 01 |
| 2 | 10 |
| 3 | 11 |

Zählst du zwei einzelne Stellen zusammen, kommt höchstens 2 heraus, also `10`. Es gibt deshalb zwei Ausgänge: die `summe` für die rechte Stelle und den `uebertrag` für die nächste.

| a | b | uebertrag | summe |
|---|---|---|---|
| 0 | 0 | 0 | 0 |
| 0 | 1 | 0 | 1 |
| 1 | 0 | 0 | 1 |
| 1 | 1 | 1 | 0 |

**Deine Aufgabe:** Welche zwei Gatter stecken in den letzten beiden Spalten?
