# Dein erstes Programm

Dein Prozessor läuft, jetzt fehlt ein Programm. Es steckt in einem Chip, der zu jeder Adresse den passenden Befehl liefert:

```
befehl = match adresse {
  0 => 0x15
  1 => 0x31
  else => 0x00
}
```

Das heißt: LADE 5, MINUS 1, danach HALT.

**Deine Aufgabe:** Schreibe einen Countdown. Der Akku soll bei 3 anfangen und bis 0 herunterzählen, dann ist Schluss. Benutze einen Sprung zurück, damit es eine **Schleife** wird. Dein Programm darf höchstens fünf Befehle lang sein.

| Befehl | Wirkung |
|---|---|
| 0x0n | HALT |
| 0x1n | LADE n |
| 0x2n | PLUS n |
| 0x3n | MINUS n |
| 0x4n | SPRINGE nach n |
| 0x5n | WENN NULL springe nach n |

Solche Zahlen heißen **Maschinensprache**. Im Beispiel „Mini16-Computer“ schreibst du stattdessen Wörter, und ein Assembler übersetzt sie.
