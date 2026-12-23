# Viele Zellen

Ein **Speicher** ist eine lange Reihe von Registern. Jede Zelle hat eine Nummer, ihre **Adresse**.

```
mem zellen[16][8]
```

Das sind 16 Zellen mit je 8 Bit. Mit eckigen Klammern liest du eine Zelle, mit `<-` schreibst du hinein:

```
y = zellen[adresse]
zellen[adresse] <- wert when schreiben
```

**Deine Aufgabe:** Zeige immer den Inhalt der Zelle `adresse`. Ist `schreiben` 1, kommt `wert` ab dem nächsten Takt hinein.

Im Reiter **Speicher** siehst du alle Zellen auf einmal.
