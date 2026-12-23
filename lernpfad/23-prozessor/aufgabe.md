# Dein Prozessor

Alles, was du brauchst, kennst du schon. Dieser Prozessor hat ein einziges Rechenregister, den `akku`. Jeder Befehl ist 8 Bit breit: Die linken vier sagen, **was** zu tun ist, die rechten vier, **womit**.

| Befehl | Name | Wirkung |
|---|---|---|
| 0x0n | HALT | bleibt stehen |
| 0x1n | LADE n | akku wird n |
| 0x2n | PLUS n | akku + n |
| 0x3n | MINUS n | akku - n |
| 0x4n | SPRINGE n | weiter bei Adresse n |
| 0x5n | WENN NULL n | springt nach n, wenn akku 0 ist |

Zerlege den Befehl zuerst in seine beiden Teile:

```
op = befehl[4..7]
n = befehl[0..3]
```

Um `n` zum Akku zu zählen, muss es 8 Bit breit werden: `extend(n, 8)`.

**Deine Aufgabe:** Ergänze den Akku und die Sprünge. Der `Befehlszaehler` aus der letzten Aufgabe ist schon eingebaut.
