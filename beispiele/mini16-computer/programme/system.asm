use "mini16.isa"

; Das Betriebssystem des Mini16.
;
; Register: r0 ist immer 0, r1 bis r5 darf jedes Unterprogramm überschreiben,
; r6 merkt sich, wohin es zurückgeht, r7 zeigt auf den Stapel.

BILD    = 0xF000        ; hier beginnt der Bildschirm
BREITE  = 40
ENDE    = BILD + 1000   ; 40 mal 25 Zeichen
TASTE   = 0xFFF0
ANZAHL  = 0xFFF1
MILLIS  = 0xFFF2
ZUFALL  = 0xFFF3
SEKUNDE = 0xFFF4
GRUEN   = 0x0A00        ; Farben stehen in den oberen Bits eines Zeichens
GELB    = 0x0E00
ROT     = 0x0C00
KOERPER = 0x8000        ; Platz für die Schlange

start:  li r7, 0xEFFF
        call r6, leeren
        li r1, GRUEN
        call r6, farbig
        li r1, begruessung
        call r6, schreibe
        call r6, normal
        li r1, tipp
        call r6, schreibe

; -------------------------------------------------- Befehle entgegennehmen

shell:  li r1, GELB
        call r6, farbig
        li r1, bereit
        call r6, schreibe
        call r6, normal
        call r6, eingabe
        li r1, puffer
        ld r1, r1, 0
        bz r1, shell            ; leere Zeile

        li r2, befehle          ; Liste aller Befehle durchgehen
suche:  ld r3, r2, 0
        bz r3, unbekannt
        li r1, puffer
gleich: ld r4, r3, 0
        ld r5, r1, 0
        bz r4, namensende
        sub r4, r4, r5
        bnz r4, weiter
        addi r3, r3, 1
        addi r1, r1, 1
        jmp gleich
namensende:
        bz r5, gefunden         ; danach darf nur Schluss oder ein Leerzeichen kommen
        addi r5, r5, -32
        bz r5, gefunden
weiter: addi r2, r2, 2
        jmp suche
gefunden:
        ld r2, r2, 1            ; r1 zeigt jetzt auf die Angaben hinter dem Namen
        li r6, shell
        jr r2

unbekannt:
        li r1, ratlos
        call r6, schreibe
        jmp shell

befehle:
        .word t_hilfe, hilfe
        .word t_rechne, rechne
        .word t_zeit, zeit
        .word t_farben, farben
        .word t_zahlen, zahlen
        .word t_schlange, schlange
        .word t_leer, leeren
        .word 0

; -------------------------------------------------- Programme

hilfe:  li r1, hilfetext
        jmp schreibe            ; schreibe kehrt gleich zur Shell zurück

zeit:   addi r7, r7, -1
        st r6, r7, 0
        li r1, zeittext
        call r6, schreibe
        li r1, SEKUNDE
        ld r1, r1, 0
        call r6, zahl
        li r1, zeitende
        call r6, schreibe
        jmp zurueck

; rechne 12 + 30
rechne: addi r7, r7, -3
        st r6, r7, 0
        call r6, lieszahl
        st r2, r7, 1            ; erste Zahl
        call r6, luecke
        st r3, r7, 2            ; Rechenzeichen
        addi r1, r1, 1
        call r6, lieszahl       ; zweite Zahl in r2
        ld r1, r7, 1
        ld r3, r7, 2
        li r4, '+'
        sub r4, r3, r4
        bz r4, plus
        li r4, '-'
        sub r4, r3, r4
        bz r4, minus
        li r4, '*'
        sub r4, r3, r4
        bz r4, mal
        li r4, '/'
        sub r4, r3, r4
        bz r4, geteilt
        li r1, rechenhilfe
        jmp rechentext
plus:   add r1, r1, r2
        jmp ergebnis
minus:  sub r1, r1, r2
        jmp ergebnis
mal:    mov r3, r0              ; malnehmen: verdoppeln und addieren
mal1:   bz r2, mal3
        li r4, 1
        and r5, r2, r4
        bz r5, mal2
        add r3, r3, r1
mal2:   add r1, r1, r1
        shr r2, r2, r4
        jmp mal1
mal3:   mov r1, r3
        jmp ergebnis
geteilt:
        bz r2, nullfehler       ; teilen: zählen, wie oft es hineinpasst
        mov r3, r0
teil1:  lt r4, r1, r2
        bnz r4, teil2
        sub r1, r1, r2
        addi r3, r3, 1
        jmp teil1
teil2:  mov r1, r3
        jmp ergebnis
nullfehler:
        li r1, nulltext
rechentext:
        call r6, schreibe
        ld r6, r7, 0
        addi r7, r7, 3
        jr r6
ergebnis:
        call r6, zahl
        li r1, 10
        call r6, zeichen
        ld r6, r7, 0
        addi r7, r7, 3
        jr r6

; Zeigt alle 16 Farben.
farben: addi r7, r7, -2
        st r6, r7, 0
        st r0, r7, 1
farbe1: ld r1, r7, 1
        li r2, 12
        shl r1, r1, r2          ; als Hintergrund
        call r6, farbig
        li r1, balken
        call r6, schreibe
        ld r1, r7, 1
        addi r1, r1, 1
        st r1, r7, 1
        li r2, 16
        sub r2, r1, r2
        bnz r2, farbe1
        call r6, normal
        li r1, 10
        call r6, zeichen
        ld r6, r7, 0
        addi r7, r7, 2
        jr r6

; Zählt, so schnell es geht.
zahlen: addi r7, r7, -2
        st r6, r7, 0
        st r0, r7, 1
zahlen1:
        ld r1, r7, 1
        call r6, zahl
        li r1, 32
        call r6, zeichen
        ld r1, r7, 1
        addi r1, r1, 1
        st r1, r7, 1
        li r2, 1000
        sub r2, r1, r2
        bnz r2, zahlen1
        li r1, 10
        call r6, zeichen
        ld r6, r7, 0
        addi r7, r7, 2
        jr r6

; -------------------------------------------------- Spiel: Schlange

; Stapel: 0 Rückweg, 1 Kopf im Ring, 2 Schwanz im Ring, 3 Stelle, 4 Richtung, 5 Punkte, 6 Zeit
schlange:
        addi r7, r7, -7
        st r6, r7, 0
        call r6, leeren
        call r6, rahmen
        st r0, r7, 1
        st r0, r7, 2
        st r0, r7, 5
        li r1, 1
        st r1, r7, 4
        li r1, BILD + 12 * BREITE + 10
        st r1, r7, 3
        li r2, KOERPER
        st r1, r2, 0
        li r2, GRUEN + 'O'
        st r2, r1, 0
        call r6, futter

runde:  li r1, MILLIS
        ld r1, r1, 0
        st r1, r7, 6
warte:  li r4, ANZAHL           ; gab es eine Taste?
        ld r2, r4, 0
        li r5, gesehen
        ld r3, r5, 0
        sub r3, r2, r3
        bz r3, uhrzeit
        st r2, r5, 0
        li r4, TASTE
        ld r1, r4, 0
        li r2, 17               ; Pfeiltasten: 17 links, 18 hoch, 19 rechts, 20 runter
        sub r1, r1, r2
        li r2, 4
        lt r2, r1, r2
        bz r2, uhrzeit
        li r2, richtungen
        add r2, r2, r1
        ld r2, r2, 0
        ld r3, r7, 4
        add r3, r3, r2          ; umdrehen geht nicht
        bz r3, uhrzeit
        st r2, r7, 4
uhrzeit:
        li r1, MILLIS
        ld r1, r1, 0
        ld r2, r7, 6
        sub r1, r1, r2
        li r2, 110
        lt r2, r1, r2
        bnz r2, warte

        ld r1, r7, 3            ; ein Feld weiter
        ld r2, r7, 4
        add r1, r1, r2
        st r1, r7, 3
        ld r3, r1, 0
        li r4, ROT + '*'
        sub r4, r3, r4
        bz r4, fressen
        bnz r3, verloren

        ld r2, r7, 2            ; Schwanz nachziehen
        li r3, KOERPER
        add r3, r3, r2
        ld r3, r3, 0
        st r0, r3, 0
        addi r2, r2, 1
        li r4, 1023
        and r2, r2, r4
        st r2, r7, 2
        jmp kopf
fressen:
        ld r2, r7, 5
        addi r2, r2, 1
        st r2, r7, 5
        call r6, futter
kopf:   ld r1, r7, 3
        li r2, GRUEN + 'O'
        st r2, r1, 0
        ld r2, r7, 1
        addi r2, r2, 1
        li r4, 1023
        and r2, r2, r4
        st r2, r7, 1
        li r3, KOERPER
        add r3, r3, r2
        st r1, r3, 0
        jmp runde

verloren:
        li r1, BILD + 11 * BREITE
        li r2, anfang
        st r1, r2, 0
        addi r1, r1, 12
        li r2, stelle
        st r1, r2, 0
        li r1, verlorentext
        call r6, schreibe
        ld r1, r7, 5
        call r6, zahl
        call r6, taste
        ld r6, r7, 0
        addi r7, r7, 7
        jmp leeren

richtungen: .word -1, -BREITE, 1, BREITE

; Legt Futter auf ein zufälliges leeres Feld.
futter: li r1, ZUFALL
        ld r1, r1, 0
        li r2, 1023
        and r1, r1, r2
        li r2, 1000
        lt r2, r1, r2
        bz r2, futter
        li r2, BILD
        add r1, r1, r2
        ld r2, r1, 0
        bnz r2, futter
        li r2, ROT + '*'
        st r2, r1, 0
        jr r6

rahmen: li r1, BILD
        li r2, BILD + 24 * BREITE
        li r3, GELB + '#'
        li r4, BREITE
rahmen1:
        st r3, r1, 0
        st r3, r2, 0
        addi r1, r1, 1
        addi r2, r2, 1
        addi r4, r4, -1
        bnz r4, rahmen1
        li r1, BILD
        li r4, 25
rahmen2:
        st r3, r1, 0
        li r2, BREITE - 1
        add r2, r1, r2
        st r3, r2, 0
        addi r1, r2, 1
        addi r4, r4, -1
        bnz r4, rahmen2
        jr r6

; -------------------------------------------------- Bildschirm

; Löscht alles und beginnt oben links.
leeren: li r1, BILD
        li r2, anfang
        st r1, r2, 0
        li r2, stelle
        st r1, r2, 0
        li r2, ENDE
leeren1:
        st r0, r1, 0
        addi r1, r1, 1
        sub r3, r1, r2
        bnz r3, leeren1
        jr r6

normal: mov r1, r0
farbig: li r2, farbwert
        st r1, r2, 0
        jr r6

; Schreibt das Zeichen in r1. 10 beginnt eine neue Zeile.
zeichen:
        li r4, stelle
        ld r2, r4, 0
        li r3, 10
        sub r3, r1, r3
        bz r3, neuezeile
        li r5, farbwert
        ld r5, r5, 0
        or r1, r1, r5
        st r1, r2, 0
        addi r2, r2, 1
        jmp rand
neuezeile:
        li r4, anfang
        ld r2, r4, 0
        li r3, BREITE
        add r2, r2, r3
rand:   li r4, anfang
        ld r3, r4, 0
        li r5, BREITE
        add r3, r3, r5
        sub r5, r2, r3
        bnz r5, z_fertig        ; noch in derselben Zeile
        li r5, ENDE
        sub r5, r3, r5
        bnz r5, z_merken
        li r2, BILD             ; unten angekommen: alles eine Zeile hoch
        li r3, ENDE - BREITE
hoch:   li r4, BREITE
        add r4, r2, r4
        ld r4, r4, 0
        st r4, r2, 0
        addi r2, r2, 1
        sub r4, r2, r3
        bnz r4, hoch
        li r5, ENDE
unten:  st r0, r2, 0
        addi r2, r2, 1
        sub r4, r2, r5
        bnz r4, unten
        li r3, ENDE - BREITE
        mov r2, r3
z_merken:
        li r4, anfang
        st r3, r4, 0
z_fertig:
        li r4, stelle
        st r2, r4, 0
        jr r6

; Schreibt den Text ab r1. Eine 0 beendet ihn.
schreibe:
        addi r7, r7, -2
        st r6, r7, 0
s_eins: st r1, r7, 1
        ld r1, r1, 0
        bz r1, s_ende
        call r6, zeichen
        ld r1, r7, 1
        addi r1, r1, 1
        jmp s_eins
s_ende: ld r6, r7, 0
        addi r7, r7, 2
        jr r6

; Schreibt r1 als Zahl.
zahl:   addi r7, r7, -4
        st r6, r7, 0
        st r1, r7, 1
        li r2, stellenwerte
        st r2, r7, 2
        st r0, r7, 3            ; wurde schon eine Ziffer gezeigt?
zahl1:  ld r2, r7, 2
        ld r2, r2, 0
        bz r2, zahl4
        ld r1, r7, 1
        mov r3, r0
zahl2:  lt r4, r1, r2
        bnz r4, zahl3
        sub r1, r1, r2
        addi r3, r3, 1
        jmp zahl2
zahl3:  st r1, r7, 1
        ld r4, r7, 3
        or r4, r4, r3
        st r4, r7, 3
        bz r4, zahl5            ; Nullen am Anfang weglassen
        li r1, '0'
        add r1, r1, r3
        call r6, zeichen
zahl5:  ld r2, r7, 2
        addi r2, r2, 1
        st r2, r7, 2
        jmp zahl1
zahl4:  ld r1, r7, 1
        li r2, '0'
        add r1, r1, r2
        call r6, zeichen
        ld r6, r7, 0
        addi r7, r7, 4
        jr r6

stellenwerte: .word 10000, 1000, 100, 10, 0

zurueck:
        ld r6, r7, 0
        addi r7, r7, 1
        jr r6

; -------------------------------------------------- Tastatur

; Wartet auf eine Taste und liefert sie in r1. Solange blinkt die Schreibmarke.
taste:  li r4, ANZAHL
        ld r2, r4, 0
        li r5, gesehen
        ld r3, r5, 0
        sub r3, r2, r3
        bnz r3, taste2
        li r3, MILLIS
        ld r3, r3, 0
        li r2, 512
        and r3, r3, r2
        li r2, stelle
        ld r2, r2, 0
        bz r3, taste1
        li r3, 0x7000 + ' '
taste1: st r3, r2, 0
        jmp taste
taste2: st r2, r5, 0
        li r2, stelle
        ld r2, r2, 0
        st r0, r2, 0
        li r4, TASTE
        ld r1, r4, 0
        jr r6

; Liest eine Zeile in den Puffer.
eingabe:
        addi r7, r7, -2
        st r6, r7, 0
        li r1, puffer
        st r1, r7, 1
ein1:   call r6, taste
        li r2, 10
        sub r2, r1, r2
        bz r2, ein3
        li r2, 8
        sub r2, r1, r2
        bz r2, ein2
        li r2, 32
        lt r2, r1, r2
        bnz r2, ein1            ; Steuerzeichen
        ld r2, r7, 1
        li r3, puffer + 36
        sub r3, r2, r3
        bz r3, ein1             ; voll
        st r1, r2, 0
        addi r2, r2, 1
        st r2, r7, 1
        call r6, zeichen
        jmp ein1
ein2:   ld r2, r7, 1            ; Zeichen löschen
        li r3, puffer
        sub r3, r2, r3
        bz r3, ein1
        addi r2, r2, -1
        st r2, r7, 1
        li r4, stelle
        ld r2, r4, 0
        addi r2, r2, -1
        st r2, r4, 0
        jmp ein1
ein3:   ld r2, r7, 1
        st r0, r2, 0
        li r1, 10
        call r6, zeichen
        ld r6, r7, 0
        addi r7, r7, 2
        jr r6

; Überspringt Leerzeichen ab r1. r3 ist das nächste Zeichen.
luecke: ld r3, r1, 0
        li r4, 32
        sub r4, r3, r4
        bnz r4, luecke1
        addi r1, r1, 1
        jmp luecke
luecke1:
        jr r6

; Liest ab r1 eine Zahl nach r2.
lieszahl:
        ld r3, r1, 0
        li r4, 32
        sub r4, r3, r4
        bnz r4, lies1
        addi r1, r1, 1
        jmp lieszahl
lies1:  mov r2, r0
lies2:  ld r3, r1, 0
        li r4, '0'
        sub r3, r3, r4
        li r4, 10
        lt r4, r3, r4
        bz r4, lies3
        add r4, r2, r2          ; mal 10 ist mal 8 plus mal 2
        add r2, r4, r4
        add r2, r2, r2
        add r2, r2, r4
        add r2, r2, r3
        addi r1, r1, 1
        jmp lies2
lies3:  jr r6

; -------------------------------------------------- Texte und Daten

begruessung:  .text "Mini16 - aus NAND-Gattern gebaut\n"
tipp:         .text "Schreibe hilfe und drücke Enter.\n\n"
bereit:       .text "> "
ratlos:       .text "Das kenne ich nicht. Versuche: hilfe\n"
hilfetext:    .text "hilfe        diese Liste\nrechne 6*7   + - * /\nzeit         Sekunden seit dem Start\nfarben       alle 16 Farben\nzahlen       zählt bis 999\nschlange     Spiel mit den Pfeiltasten\nleer         Bildschirm löschen\n"
zeittext:     .text "Läuft seit "
zeitende:     .text " Sekunden\n"
rechenhilfe:  .text "So geht es: rechne 12 + 30\n"
nulltext:     .text "Durch null teilen geht nicht.\n"
verlorentext: .text " Vorbei! Punkte: "
balken:       .text "  "
t_hilfe:      .text "hilfe"
t_rechne:     .text "rechne"
t_zeit:       .text "zeit"
t_farben:     .text "farben"
t_zahlen:     .text "zahlen"
t_schlange:   .text "schlange"
t_leer:       .text "leer"

stelle:   .word 0       ; wohin das nächste Zeichen kommt
anfang:   .word 0       ; Anfang der aktuellen Zeile
farbwert: .word 0
gesehen:  .word 0       ; so viele Tasten sind schon verarbeitet
puffer:   .space 40
