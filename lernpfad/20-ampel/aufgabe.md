# Die Ampel

Eine Ampel hat vier **Zustände**, die reihum kommen:

| zustand | rot | gelb | gruen |
|---|---|---|---|
| 0 | 1 | 0 | 0 |
| 1 | 1 | 1 | 0 |
| 2 | 0 | 0 | 1 |
| 3 | 0 | 1 | 0 |

So etwas heißt **Zustandsautomat**: Ein Register merkt sich, wo man ist. Davon hängen die Ausgänge ab und auch, was als Nächstes kommt. Aufzüge, Waschmaschinen und Prozessoren arbeiten genauso.

Ein Register mit zwei Stellen zählt von selbst 0, 1, 2, 3 und fängt dann wieder bei 0 an. Vergleichen kannst du mit `==`:

```
gruen = zustand == 2
```

**Deine Aufgabe:** Die Ampel geht einen Zustand weiter, wenn `weiter` 1 ist, und zeigt die richtigen Lichter.
