# Entweder-oder aus NAND

Jetzt das Treppenlicht, aber nur aus NAND. Es geht mit **vier** Stück.

So kommst du darauf: „Entweder a oder b“ heißt „mindestens einer, aber nicht beide“. „Nicht beide“ ist ein einziges NAND:

```
nichtBeide = nand(a, b)
```

Mit `Und` und `Oder` aus den letzten Aufgaben kannst du den Rest zusammensetzen. Dafür brauchst du weitere Importe:

```
import "und"
import "oder"
```

**Deine Aufgabe:** Baue das Entweder-oder. Wenn es klappt, versuche es noch einmal mit nur vier `nand`.
