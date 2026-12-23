# Eine Zelle, die sich etwas merkt

Bisher hing jeder Ausgang nur davon ab, was **gerade** anliegt. Jetzt kommt die Zeit dazu.

Ein **Register** behält seinen Wert, bis der nächste **Takt** kommt. Der Takt ist wie der Schlag einer Trommel: Bei jedem Schlag übernehmen alle Register gleichzeitig ihren neuen Wert.

```
reg r[8]
r <- neu when an
```

Der Pfeil `<-` heißt: ab dem nächsten Takt. `when` heißt: nur, wenn diese Leitung 1 ist. Sonst bleibt der alte Wert.

**Deine Aufgabe:** Die Zelle soll sich `wert` merken, wenn `speichern` an ist, und ihn bei `inhalt` zeigen.

Zum Ausprobieren: Stelle die Eingänge ein und drücke **Ein Takt**.
