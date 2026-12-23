use "mini16.isa"

; Der Prozessor malt selbst oder gibt der Grafikkarte den Auftrag.
; r5 zählt die Bilder, r7 merkt sich, wer malt: 0 Prozessor, 1 Grafikkarte, 2 Apfelmännchen

BILD     = 0x8000
GPU      = 0xFF00
STOPPUHR = 0xFF03
KNOEPFE  = 0xFF10
MILLIS   = 0xFF11
MUSTER   = 0            ; Anfang der beiden Programme in shader.asm
APFEL    = 32
GANZ     = 1100         ; Schrittweite, bei der das ganze Männchen zu sehen ist

        li r7, 2
haupt:  li r1, KNOEPFE
        ld r1, r1, 0
        bz r1, los
        li r2, 1
        shr r7, r1, r2          ; Knopf 1, 2, 4 wird 0, 1, 2
los:    addi r5, r5, 1
        li r4, STOPPUHR
        li r1, 1
        st r1, r4, 0
        bz r7, selbst

; ------------------------------------------------ Grafikkarte beauftragen
        li r2, GPU
        addi r1, r7, -1
        bz r1, muster
        li r1, APFEL
        st r1, r2, 0
        li r3, schritt          ; jedes Bild etwas näher heran
        ld r1, r3, 0
        st r1, r2, 1
        li r4, 5
        shr r4, r1, r4
        sub r1, r1, r4
        addi r1, r1, -1
        li r4, 12
        lt r4, r1, r4
        bz r4, merken
        li r1, GANZ
merken: st r1, r3, 0
        jmp starten
muster: li r1, MUSTER
        st r1, r2, 0
        st r5, r2, 1
starten:
        st r0, r2, 2
warten: ld r1, r2, 2            ; hier könnte der Prozessor etwas anderes tun
        bnz r1, warten
        jmp fertig

; ------------------------------------------------ alles selbst malen
selbst: li r1, BILD
        mov r3, r0
        li r6, 5
zeile:  mov r2, r0
punkt:  add r4, r2, r5          ; Farbe = ((x + t) xor y) mal 32
        xor r4, r4, r3
        shl r4, r4, r6
        st r4, r1, 0
        addi r1, r1, 1
        addi r2, r2, 1
        li r4, 192
        sub r4, r2, r4
        bnz r4, punkt
        addi r3, r3, 1
        li r4, 128
        sub r4, r3, r4
        bnz r4, zeile

fertig: li r4, STOPPUHR
        st r0, r4, 0
pause:  li r1, MILLIS           ; höchstens 25 Bilder je Sekunde
        ld r1, r1, 0
        li r3, zuletzt
        ld r2, r3, 0
        sub r2, r1, r2
        li r4, 40
        lt r4, r2, r4
        bnz r4, pause
        st r1, r3, 0
        jmp haupt

schritt: .word GANZ
zuletzt: .word 0
