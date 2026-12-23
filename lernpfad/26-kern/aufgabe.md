# Ein Rechenkern

Grafik und künstliche Intelligenz brauchen beide vor allem eines: malnehmen und aufsummieren. Aus vielen Paaren entsteht eine Zahl:

```
summe = a0 * b0 + a1 * b1 + a2 * b2 + …
```

Das heißt **Skalarprodukt**. Ein Rechenkern schafft ein Paar je Takt und merkt sich die Zwischensumme.

Damit nichts verloren geht, wird vor dem Malnehmen verbreitert. Zwei Zahlen mit 8 Bit ergeben höchstens 16 Bit:

```
produkt = extend(a, 16) * extend(b, 16)
```

**Deine Aufgabe:** Ist `an` 1, zählt der Kern das Produkt zur Summe dazu. Ist `neu` 1, fängt er mit diesem Produkt von vorn an.
