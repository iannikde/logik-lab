use "shader.isa"

; Programme für die Grafikkarte. Jeder Kern rechnet einen Bildpunkt.

; -------------------------------------------------- Muster
muster: holx r1
        holy r2
        holt r3
        add r1, r1, r3
        xor r1, r1, r2
        shl r1, r1, 5
        pixel r1

; -------------------------------------------------- Apfelmännchen
; Wiederhole z = z * z + c und zähle, wie lange z klein bleibt.
        .org 32
EINS = 65536
TIEFE = 60

apfel:  holt r3                 ; Schrittweite je Bildpunkt
        holx r1
        addi r1, r1, -96
        shl r1, r1, 16
        mul r1, r1, r3
        addi r1, r1, -48745     ; Mitte bei -0,7438
        holy r2
        addi r2, r2, -64
        shl r2, r2, 16
        mul r2, r2, r3
        addi r2, r2, 8640       ; und 0,1318
        li r4, 0                ; z ist r4 und r5
        li r5, 0
        li r6, 0                ; r6 zählt
        li r0, 1                ; r0 ist 1, solange dieser Kern noch rechnet
runde:  mul r3, r4, r4
        mul r7, r5, r5
        mul r5, r4, r5
        add r5, r5, r5
        add r5, r5, r2
        sub r4, r3, r7
        add r4, r4, r1
        add r3, r3, r7          ; Abstand im Quadrat
        lti r3, r3, 4 * EINS - 1
        and r0, r0, r3
        add r6, r6, r0
        lti r7, r6, TIEFE
        and r7, r7, r0
        jany r7, runde          ; alle warten auf den langsamsten Kern
        lti r7, r6, TIEFE       ; innen schwarz
        li r3, 0
        sub r3, r3, r7
        shl r4, r6, 11          ; Farbe aus der Anzahl mischen
        shl r5, r6, 6
        xor r4, r4, r5
        xor r4, r4, r6
        addi r4, r4, 8
        and r4, r4, r3
        pixel r4
