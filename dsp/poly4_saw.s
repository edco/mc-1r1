; MC-1R1 Clean-Room 4-Voice Polyphonic Sawtooth Synth for BMC DSP4 (44.1 kHz)
;
; Assemble with:
;   python3 external/roland-plugout-reveng/asm/asm.py mc-1r1/dsp/poly4_saw.s
;
; Memory contract:
;   DPC4 (0x4112_4000, ISA A000..A007):
;     A000 / A001 = Voice 0 phase_step (2*f/44100), gain (0.0..0.25)
;     A002 / A003 = Voice 1 phase_step, gain
;     A004 / A005 = Voice 2 phase_step, gain
;     A006 / A007 = Voice 3 phase_step, gain
;   DT40 (0x4180_0000, ISA 0000..0007):
;     0000..0007  = Per-voice phase accumulators in [-1.0, +1.0) (ring delay +1)
;   IOMD0 (0x4113_C080 / 0x4113_C084, ISA 6020 / 6021):
;     6020 / 6021 = Stereo DAC L/R output

f7 r7, r0
mov r0, #0@0:32
mov r5, #0@0:32
mov r6, #1@0:32

; --- Voice 0 ---
ld r1, [0001]@0
ld r3, [a000]@0
ld r4, [a001]@0
addxy r1, r3, r1
addxy r2, r1, #-1@0:32
max r2, r2, r5
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #2@0:32
subxy r1, r2, r1
st r1, [0000]@0
mul r2, r1, r4
addxy r0, r2, r0

; --- Voice 1 ---
ld r1, [0003]@0
ld r3, [a002]@0
ld r4, [a003]@0
addxy r1, r3, r1
addxy r2, r1, #-1@0:32
max r2, r2, r5
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #2@0:32
subxy r1, r2, r1
st r1, [0002]@0
mul r2, r1, r4
addxy r0, r2, r0

; --- Voice 2 ---
ld r1, [0005]@0
ld r3, [a004]@0
ld r4, [a005]@0
addxy r1, r3, r1
addxy r2, r1, #-1@0:32
max r2, r2, r5
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #2@0:32
subxy r1, r2, r1
st r1, [0004]@0
mul r2, r1, r4
addxy r0, r2, r0

; --- Voice 3 ---
ld r1, [0007]@0
ld r3, [a006]@0
ld r4, [a007]@0
addxy r1, r3, r1
addxy r2, r1, #-1@0:32
max r2, r2, r5
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #256@0:32
min r2, r2, r6
mul r2, r2, #2@0:32
subxy r1, r2, r1
st r1, [0006]@0
mul r2, r1, r4
addxy r0, r2, r0

; Stereo DAC L/R output (IOMD0[6020..6021])
st r0, [6020]@0
st r0, [6021]@0
cond 0, 15, 8
.class 0x0000
raw 0x0001
