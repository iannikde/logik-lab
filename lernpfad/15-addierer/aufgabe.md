# Beliebig viele Stellen

Vier gleiche Zeilen gehen noch. Bei 32 Stellen wird es lästig. Dafür gibt es die Wiederholung:

```
for i in 0..7 {
  y[i] = a[i] & b[i]
}
```

Das baut acht Gatter, eines für jedes `i`. Es ist **keine** Schleife, die nacheinander läuft: Alle Gatter sind gleichzeitig da.

Und mit `<N = 8>` hinter dem Namen bekommt der Chip eine einstellbare Größe. `Addierer<16>` hat dann 16 Stellen.

**Deine Aufgabe:** Baue einen Addierer mit `N` Stellen. Für die Überträge ist schon ein Bus `u` mit einer Leitung mehr da: `u[i]` geht in Stelle `i` hinein, `u[i + 1]` kommt heraus.
