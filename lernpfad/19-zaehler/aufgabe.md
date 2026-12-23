# Der Zähler

Ein Register darf sich selbst als Eingang nehmen. Dann entsteht etwas Neues: eine Schaltung, die von allein weiterläuft.

```
z <- z + 1
```

Das ist keine Gleichung. Es heißt: Der nächste Wert von `z` ist der jetzige plus eins.

Stehen mehrere Zeilen für dasselbe Register da, gewinnt die **unterste**, deren Bedingung stimmt.

**Deine Aufgabe:** Der Zähler zählt bei jedem Takt eins weiter, solange `an` 1 ist. Ist `zurueck` 1, springt er auf 0, egal was `an` sagt.

Starte danach die **Zeitlupe** und schau zu. Mit **Volldampf** zählt er viele Millionen Mal pro Sekunde.
