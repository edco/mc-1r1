# Kernel Catalogue (G9.1) — pass 1–3, 2026-12-08

Machine-readable data: `kernels/programs.json` (301 program fingerprints,
Ghidra label `KPROG_001..301`), `kernels/registry.json` (91 MFX types,
families, candidate kernels). Method + evidence:
[KERNELS-SURVEY-1.md](KERNELS-SURVEY-1.md). Status tags: **VERIFIED** =
decoder/cross-check reproduced; **HYPOTHESIS** = fingerprint match, probe
pending (G8.3).

## Program inventory (VERIFIED)

- Unit: every vendor program is **838 halfwords** (1,676 B), NOP-padded
  (`0x807FFFFF`) to bound; stored **halfword-swapped** per 32-bit cell.
- Band: `0x6109_0000..0x6138_64B8` in `sdram1`; 301 decoder-validated
  images; loader contract + DSP window map: SURVEY-1 §9.
- Structural split (fingerprints):

| class | programs |
| :-- | :-: |
| no delay · params | 122 |
| delay-bank · params | 115 |
| no delay · no-params | 63 |
| delay-bank · no-params | 1 |

## Loader contract (VERIFIED, SURVEY-1 §9.1–9.3)

- `ProgListPkt{mode==1, chan, n, aAstEnt[16]{adrs,size,?,data}}` via
  `WriteDramIOProgAllImpl 0x0112_EA48` / `WriteDspProgAllImpl 0x0112_EAA2`.
- Address law `tab[chan≤6] + off` (`GetDspProgAdrs`); program windows
  `0x4148_0000 + n·0x100_0000` (7th `0x4126_0000`), table
  `g_adDspWinBaseTab @ idm1 0x0113_8184`.
- Boot: `KernelIpcBootFireSvc 0x6101_C0DC` — 4 group objects, param block
  0x2C00, RAM window 0x400; param dispatch `KernelParamGateDispatch`
  (modes 0–8, descriptor type 0x14).

## MFX type registry × kernel families

Source: `mc707-toolbox/docs/ZENCORE-PARAMETERS.md` (91 types, slot counts).
Candidate law (**HYPOTHESIS**): program touches the delay bank iff the
family needs one, and its `[cNNN]` parameter-cell count matches the type
slot count. Slot binding is a G8.3 probe (load one type, read the
ProgListPkt). Families: chain=23, delay=11, dist=9, dyn=7, eq=5, filter=8, looper=2, misc=2, mod=13, phaser=7, pitch=2, ringmod=1, thru=1.

| type | MFX | slots | family | candidate kernels (`KPROG#`, param cells) |
| :-: | :-- | :-: | :-- | :-- |
| 0 | Thru | 0 | thru | KPROG_001 (0p,0d) · KPROG_002 (0p,0d) · KPROG_003 (0p,0d) · KPROG_004 (0p,0d) · KPROG_014 (0p,0d) |
| 1 | Equalizer | 11 | eq | KPROG_070 (11p,0d) · KPROG_041 (10p,0d) · KPROG_043 (10p,0d) · KPROG_071 (10p,0d) · KPROG_124 (12p,0d) |
| 2 | Spectrum | 10 | eq | KPROG_041 (10p,0d) · KPROG_043 (10p,0d) · KPROG_071 (10p,0d) · KPROG_234 (10p,0d) · KPROG_278 (10p,0d) |
| 3 | Isolator | 10 | eq | KPROG_041 (10p,0d) · KPROG_043 (10p,0d) · KPROG_071 (10p,0d) · KPROG_234 (10p,0d) · KPROG_278 (10p,0d) |
| 4 | Low Boost | 6 | eq | KPROG_228 (6p,0d) · KPROG_231 (6p,0d) · KPROG_232 (6p,0d) · KPROG_233 (6p,0d) · KPROG_036 (5p,0d) |
| 5 | Super Filter | 13 | filter | KPROG_129 (13p,0d) · KPROG_124 (12p,0d) · KPROG_130 (14p,0d) · KPROG_131 (14p,0d) · KPROG_177 (14p,0d) |
| 6 | Step Filter | 25 | filter | KPROG_066 (26p,0d) · KPROG_142 (22p,0d) · KPROG_112 (30p,0d) · KPROG_141 (20p,0d) · KPROG_180 (20p,0d) |
| 7 | Enhancer | 5 | misc | KPROG_036 (5p,0d) · KPROG_037 (5p,0d) · KPROG_050 (5p,0d) · KPROG_158 (5p,0d) · KPROG_159 (5p,0d) |
| 8 | Auto Wah | 13 | filter | KPROG_129 (13p,0d) · KPROG_124 (12p,0d) · KPROG_130 (14p,0d) · KPROG_131 (14p,0d) · KPROG_177 (14p,0d) |
| 9 | Humanizer | 15 | filter | KPROG_119 (15p,0d) · KPROG_120 (15p,0d) · KPROG_121 (15p,0d) · KPROG_122 (15p,0d) · KPROG_123 (15p,0d) |
| 10 | Speaker Simulator | 5 | filter | KPROG_036 (5p,0d) · KPROG_037 (5p,0d) · KPROG_050 (5p,0d) · KPROG_158 (5p,0d) · KPROG_159 (5p,0d) |
| 11 | Phaser 1 | 13 | phaser | KPROG_046 (13p,14d) · KPROG_076 (13p,7d) · KPROG_079 (13p,5d) · KPROG_081 (13p,5d) · KPROG_194 (13p,12d) |
| 12 | Phaser 2 | 5 | phaser | KPROG_025 (5p,13d) · KPROG_030 (5p,2d) · KPROG_038 (5p,2d) · KPROG_039 (5p,2d) · KPROG_040 (5p,2d) |
| 13 | Phaser 3 | 5 | phaser | KPROG_025 (5p,13d) · KPROG_030 (5p,2d) · KPROG_038 (5p,2d) · KPROG_039 (5p,2d) · KPROG_040 (5p,2d) |
| 14 | Step Phaser | 16 | phaser | KPROG_027 (16p,24d) · KPROG_028 (16p,25d) · KPROG_078 (16p,6d) · KPROG_148 (16p,16d) · KPROG_026 (15p,24d) |
| 15 | Multi Stage Phaser | 10 | phaser | KPROG_077 (10p,7d) · KPROG_103 (10p,9d) · KPROG_222 (10p,12d) · KPROG_223 (10p,12d) · KPROG_224 (10p,14d) |
| 16 | Infinite Phaser | 8 | phaser | KPROG_031 (8p,2d) · KPROG_241 (8p,2d) · KPROG_032 (7p,4d) · KPROG_035 (9p,5d) · KPROG_051 (7p,3d) |
| 17 | Ring Modulator | 7 | ringmod | KPROG_032 (7p,4d) · KPROG_051 (7p,3d) · KPROG_102 (7p,3d) · KPROG_242 (7p,2d) · KPROG_243 (7p,3d) |
| 18 | Tremolo | 8 | mod | KPROG_031 (8p,2d) · KPROG_241 (8p,2d) · KPROG_032 (7p,4d) · KPROG_035 (9p,5d) · KPROG_051 (7p,3d) |
| 19 | Auto Pan | 8 | mod | KPROG_031 (8p,2d) · KPROG_241 (8p,2d) · KPROG_032 (7p,4d) · KPROG_035 (9p,5d) · KPROG_051 (7p,3d) |
| 20 | Slicer | 25 | mod | KPROG_114 (26p,36d) · KPROG_115 (26p,36d) · KPROG_116 (26p,36d) · KPROG_117 (23p,28d) · KPROG_118 (23p,33d) |
| 21 | Rotary | 11 | mod | KPROG_163 (11p,4d) · KPROG_193 (11p,12d) · KPROG_226 (11p,20d) · KPROG_240 (11p,4d) · KPROG_246 (11p,2d) |
| 22 | VK Rotary | 20 | mod | KPROG_033 (20p,10d) · KPROG_147 (21p,17d) · KPROG_150 (21p,17d) · KPROG_152 (19p,9d) · KPROG_034 (18p,10d) |
| 23 | Chorus | 12 | mod | KPROG_056 (12p,2d) · KPROG_059 (12p,1d) · KPROG_075 (12p,10d) · KPROG_195 (12p,12d) · KPROG_247 (12p,2d) |
| 24 | Flanger | 13 | mod | KPROG_046 (13p,14d) · KPROG_076 (13p,7d) · KPROG_079 (13p,5d) · KPROG_081 (13p,5d) · KPROG_194 (13p,12d) |
| 25 | Step Flanger | 16 | mod | KPROG_027 (16p,24d) · KPROG_028 (16p,25d) · KPROG_078 (16p,6d) · KPROG_148 (16p,16d) · KPROG_026 (15p,24d) |
| 26 | Hexa-Chorus | 10 | mod | KPROG_077 (10p,7d) · KPROG_103 (10p,9d) · KPROG_222 (10p,12d) · KPROG_223 (10p,12d) · KPROG_224 (10p,14d) |
| 27 | Tremolo Chorus | 12 | mod | KPROG_056 (12p,2d) · KPROG_059 (12p,1d) · KPROG_075 (12p,10d) · KPROG_195 (12p,12d) · KPROG_247 (12p,2d) |
| 28 | Space-D | 10 | mod | KPROG_077 (10p,7d) · KPROG_103 (10p,9d) · KPROG_222 (10p,12d) · KPROG_223 (10p,12d) · KPROG_224 (10p,14d) |
| 29 | Overdrive | 8 | dist | KPROG_019 (8p,0d) · KPROG_020 (8p,0d) · KPROG_021 (8p,0d) · KPROG_072 (8p,0d) · KPROG_094 (8p,0d) |
| 30 | Distortion | 8 | dist | KPROG_019 (8p,0d) · KPROG_020 (8p,0d) · KPROG_021 (8p,0d) · KPROG_072 (8p,0d) · KPROG_094 (8p,0d) |
| 31 | T-Scream | 3 | dist | KPROG_061 (3p,0d) · KPROG_062 (3p,0d) · KPROG_132 (3p,0d) · KPROG_134 (3p,0d) · KPROG_136 (3p,0d) |
| 32 | Guitar Amp Simulator | 17 | dist | KPROG_178 (17p,0d) · KPROG_181 (17p,0d) · KPROG_179 (16p,0d) · KPROG_119 (15p,0d) · KPROG_120 (15p,0d) |
| 33 | Compressor | 7 | dyn | KPROG_019 (8p,0d) · KPROG_020 (8p,0d) · KPROG_021 (8p,0d) · KPROG_072 (8p,0d) · KPROG_094 (8p,0d) |
| 34 | Limiter | 7 | dyn | KPROG_019 (8p,0d) · KPROG_020 (8p,0d) · KPROG_021 (8p,0d) · KPROG_072 (8p,0d) · KPROG_094 (8p,0d) |
| 35 | Sustainer | 7 | dyn | KPROG_019 (8p,0d) · KPROG_020 (8p,0d) · KPROG_021 (8p,0d) · KPROG_072 (8p,0d) · KPROG_094 (8p,0d) |
| 36 | Gate | 7 | dyn | KPROG_019 (8p,0d) · KPROG_020 (8p,0d) · KPROG_021 (8p,0d) · KPROG_072 (8p,0d) · KPROG_094 (8p,0d) |
| 37 | Delay | 15 | delay | KPROG_026 (15p,24d) · KPROG_048 (15p,14d) · KPROG_080 (15p,5d) · KPROG_138 (15p,6d) · KPROG_146 (15p,17d) |
| 38 | Modulation Delay | 18 | delay | KPROG_034 (18p,10d) · KPROG_058 (18p,1d) · KPROG_029 (17p,28d) · KPROG_082 (17p,8d) · KPROG_149 (17p,10d) |
| 39 | 3Tap Pan Delay | 18 | delay | KPROG_034 (18p,10d) · KPROG_058 (18p,1d) · KPROG_029 (17p,28d) · KPROG_082 (17p,8d) · KPROG_149 (17p,10d) |
| 40 | 4Tap Pan Delay | 22 | delay | KPROG_117 (23p,28d) · KPROG_118 (23p,33d) · KPROG_147 (21p,17d) · KPROG_150 (21p,17d) · KPROG_033 (20p,10d) |
| 41 | Multi Tap Delay | 26 | delay | KPROG_114 (26p,36d) · KPROG_115 (26p,36d) · KPROG_116 (26p,36d) · KPROG_260 (27p,22d) · KPROG_117 (23p,28d) |
| 42 | Reverse Delay | 27 | delay | KPROG_260 (27p,22d) · KPROG_114 (26p,36d) · KPROG_115 (26p,36d) · KPROG_116 (26p,36d) · KPROG_277 (29p,76d) |
| 43 | Time Ctrl Delay | 10 | delay | KPROG_077 (10p,7d) · KPROG_103 (10p,9d) · KPROG_222 (10p,12d) · KPROG_223 (10p,12d) · KPROG_224 (10p,14d) |
| 44 | Tape Echo | 14 | delay | KPROG_044 (14p,14d) · KPROG_045 (14p,14d) · KPROG_047 (14p,14d) · KPROG_057 (14p,1d) · KPROG_245 (14p,2d) |
| 45 | LOFI Compress | 8 | dyn | KPROG_019 (8p,0d) · KPROG_020 (8p,0d) · KPROG_021 (8p,0d) · KPROG_072 (8p,0d) · KPROG_094 (8p,0d) |
| 46 | Bit Crusher | 6 | misc | KPROG_228 (6p,0d) · KPROG_231 (6p,0d) · KPROG_232 (6p,0d) · KPROG_233 (6p,0d) · KPROG_036 (5p,0d) |
| 47 | Pitch Shifter | 10 | pitch | KPROG_077 (10p,7d) · KPROG_103 (10p,9d) · KPROG_222 (10p,12d) · KPROG_223 (10p,12d) · KPROG_224 (10p,14d) |
| 48 | 2Voice Pitch Shifter | 20 | pitch | KPROG_033 (20p,10d) · KPROG_147 (21p,17d) · KPROG_150 (21p,17d) · KPROG_152 (19p,9d) · KPROG_034 (18p,10d) |
| 49 | Overdrive → Chorus | 9 | chain | KPROG_035 (9p,5d) · KPROG_073 (9p,4d) · KPROG_074 (9p,4d) · KPROG_083 (9p,2d) · KPROG_086 (9p,2d) |
| 50 | Overdrive → Flanger | 10 | chain | KPROG_077 (10p,7d) · KPROG_103 (10p,9d) · KPROG_222 (10p,12d) · KPROG_223 (10p,12d) · KPROG_224 (10p,14d) |
| 51 | Overdrive → Delay | 9 | chain | KPROG_035 (9p,5d) · KPROG_073 (9p,4d) · KPROG_074 (9p,4d) · KPROG_083 (9p,2d) · KPROG_086 (9p,2d) |
| 52 | Distortion → Chorus | 9 | chain | KPROG_035 (9p,5d) · KPROG_073 (9p,4d) · KPROG_074 (9p,4d) · KPROG_083 (9p,2d) · KPROG_086 (9p,2d) |
| 53 | Distortion → Flanger | 10 | chain | KPROG_077 (10p,7d) · KPROG_103 (10p,9d) · KPROG_222 (10p,12d) · KPROG_223 (10p,12d) · KPROG_224 (10p,14d) |
| 54 | Distortion → Delay | 9 | chain | KPROG_035 (9p,5d) · KPROG_073 (9p,4d) · KPROG_074 (9p,4d) · KPROG_083 (9p,2d) · KPROG_086 (9p,2d) |
| 55 | OD/DS → TouchWah | 16 | chain | KPROG_027 (16p,24d) · KPROG_028 (16p,25d) · KPROG_078 (16p,6d) · KPROG_148 (16p,16d) · KPROG_026 (15p,24d) |
| 56 | OD/DS → AutoWah | 18 | chain | KPROG_034 (18p,10d) · KPROG_058 (18p,1d) · KPROG_029 (17p,28d) · KPROG_082 (17p,8d) · KPROG_149 (17p,10d) |
| 57 | GtAmpSim → Chorus | 16 | chain | KPROG_027 (16p,24d) · KPROG_028 (16p,25d) · KPROG_078 (16p,6d) · KPROG_148 (16p,16d) · KPROG_026 (15p,24d) |
| 58 | GtAmpSim → Flanger | 17 | chain | KPROG_029 (17p,28d) · KPROG_082 (17p,8d) · KPROG_149 (17p,10d) · KPROG_153 (17p,9d) · KPROG_027 (16p,24d) |
| 59 | GtAmpSim → Phaser | 17 | chain | KPROG_029 (17p,28d) · KPROG_082 (17p,8d) · KPROG_149 (17p,10d) · KPROG_153 (17p,9d) · KPROG_027 (16p,24d) |
| 60 | GtAmpSim → Delay | 16 | chain | KPROG_027 (16p,24d) · KPROG_028 (16p,25d) · KPROG_078 (16p,6d) · KPROG_148 (16p,16d) · KPROG_026 (15p,24d) |
| 61 | EPAmpSim → Tremolo | 14 | chain | KPROG_044 (14p,14d) · KPROG_045 (14p,14d) · KPROG_047 (14p,14d) · KPROG_057 (14p,1d) · KPROG_245 (14p,2d) |
| 62 | EPAmpSim → Chorus | 15 | chain | KPROG_026 (15p,24d) · KPROG_048 (15p,14d) · KPROG_080 (15p,5d) · KPROG_138 (15p,6d) · KPROG_146 (15p,17d) |
| 63 | EPAmpSim → Flanger | 16 | chain | KPROG_027 (16p,24d) · KPROG_028 (16p,25d) · KPROG_078 (16p,6d) · KPROG_148 (16p,16d) · KPROG_026 (15p,24d) |
| 64 | EPAmpSim → Phaser | 16 | chain | KPROG_027 (16p,24d) · KPROG_028 (16p,25d) · KPROG_078 (16p,6d) · KPROG_148 (16p,16d) · KPROG_026 (15p,24d) |
| 65 | EPAmpSim → Delay | 16 | chain | KPROG_027 (16p,24d) · KPROG_028 (16p,25d) · KPROG_078 (16p,6d) · KPROG_148 (16p,16d) · KPROG_026 (15p,24d) |
| 66 | Enhancer → Chorus | 9 | chain | KPROG_035 (9p,5d) · KPROG_073 (9p,4d) · KPROG_074 (9p,4d) · KPROG_083 (9p,2d) · KPROG_086 (9p,2d) |
| 67 | Enhancer → Flanger | 10 | chain | KPROG_077 (10p,7d) · KPROG_103 (10p,9d) · KPROG_222 (10p,12d) · KPROG_223 (10p,12d) · KPROG_224 (10p,14d) |
| 68 | Enhancer → Delay | 9 | chain | KPROG_035 (9p,5d) · KPROG_073 (9p,4d) · KPROG_074 (9p,4d) · KPROG_083 (9p,2d) · KPROG_086 (9p,2d) |
| 69 | Chorus → Delay | 13 | chain | KPROG_046 (13p,14d) · KPROG_076 (13p,7d) · KPROG_079 (13p,5d) · KPROG_081 (13p,5d) · KPROG_194 (13p,12d) |
| 70 | Flanger → Delay | 14 | chain | KPROG_044 (14p,14d) · KPROG_045 (14p,14d) · KPROG_047 (14p,14d) · KPROG_057 (14p,1d) · KPROG_245 (14p,2d) |
| 71 | Chorus → Flanger | 14 | chain | KPROG_044 (14p,14d) · KPROG_045 (14p,14d) · KPROG_047 (14p,14d) · KPROG_057 (14p,1d) · KPROG_245 (14p,2d) |
| 72 | CE-1 | 4 | mod | KPROG_024 (4p,11d) · KPROG_084 (4p,2d) · KPROG_090 (4p,3d) · KPROG_091 (4p,5d) · KPROG_092 (4p,5d) |
| 73 | SBF-325 | 11 | filter | KPROG_070 (11p,0d) · KPROG_041 (10p,0d) · KPROG_043 (10p,0d) · KPROG_071 (10p,0d) · KPROG_124 (12p,0d) |
| 74 | SDD-320 | 4 | delay | KPROG_024 (4p,11d) · KPROG_084 (4p,2d) · KPROG_090 (4p,3d) · KPROG_091 (4p,5d) · KPROG_092 (4p,5d) |
| 75 | 2Tap Pan Delay | 13 | delay | KPROG_046 (13p,14d) · KPROG_076 (13p,7d) · KPROG_079 (13p,5d) · KPROG_081 (13p,5d) · KPROG_194 (13p,12d) |
| 76 | Transient | 5 | dyn | KPROG_036 (5p,0d) · KPROG_037 (5p,0d) · KPROG_050 (5p,0d) · KPROG_158 (5p,0d) · KPROG_159 (5p,0d) |
| 77 | Mid-Side EQ | 30 | eq | KPROG_112 (30p,0d) · KPROG_111 (31p,0d) · KPROG_113 (32p,0d) · KPROG_011 (33p,0d) · KPROG_066 (26p,0d) |
| 78 | Mid-Side Compressor | 15 | dyn | KPROG_119 (15p,0d) · KPROG_120 (15p,0d) · KPROG_121 (15p,0d) · KPROG_122 (15p,0d) · KPROG_123 (15p,0d) |
| 79 | Tone Fattener | 3 | filter | KPROG_061 (3p,0d) · KPROG_062 (3p,0d) · KPROG_132 (3p,0d) · KPROG_134 (3p,0d) · KPROG_136 (3p,0d) |
| 80 | Mid-Side Delay | 23 | delay | KPROG_117 (23p,28d) · KPROG_118 (23p,33d) · KPROG_147 (21p,17d) · KPROG_150 (21p,17d) · KPROG_033 (20p,10d) |
| 81 | RD EPAmpSim | 13 | dist | KPROG_129 (13p,0d) · KPROG_124 (12p,0d) · KPROG_130 (14p,0d) · KPROG_131 (14p,0d) · KPROG_177 (14p,0d) |
| 82 | DJFX Looper | 4 | looper | KPROG_024 (4p,11d) · KPROG_084 (4p,2d) · KPROG_090 (4p,3d) · KPROG_091 (4p,5d) · KPROG_092 (4p,5d) |
| 83 | BPM Looper | 8 | looper | KPROG_031 (8p,2d) · KPROG_241 (8p,2d) · KPROG_032 (7p,4d) · KPROG_035 (9p,5d) · KPROG_051 (7p,3d) |
| 84 | Saturator | 18 | dist | KPROG_178 (17p,0d) · KPROG_181 (17p,0d) · KPROG_141 (20p,0d) · KPROG_179 (16p,0d) · KPROG_180 (20p,0d) |
| 85 | Warm Saturator | 22 | dist | KPROG_142 (22p,0d) · KPROG_141 (20p,0d) · KPROG_180 (20p,0d) · KPROG_066 (26p,0d) · KPROG_178 (17p,0d) |
| 86 | Fuzz | 3 | dist | KPROG_061 (3p,0d) · KPROG_062 (3p,0d) · KPROG_132 (3p,0d) · KPROG_134 (3p,0d) · KPROG_136 (3p,0d) |
| 87 | JUNO-106 Chorus | 4 | mod | KPROG_024 (4p,11d) · KPROG_084 (4p,2d) · KPROG_090 (4p,3d) · KPROG_091 (4p,5d) · KPROG_092 (4p,5d) |
| 88 | Multi Mode Filter | 6 | filter | KPROG_228 (6p,0d) · KPROG_231 (6p,0d) · KPROG_232 (6p,0d) · KPROG_233 (6p,0d) · KPROG_036 (5p,0d) |
| 89 | HMS Distortion | 2 | dist | KPROG_060 (2p,0d) · KPROG_063 (2p,0d) · KPROG_064 (2p,0d) · KPROG_135 (2p,0d) · KPROG_168 (2p,0d) |
| 90 | Phaser 100 | 11 | phaser | KPROG_163 (11p,4d) · KPROG_193 (11p,12d) · KPROG_226 (11p,20d) · KPROG_240 (11p,4d) · KPROG_246 (11p,2d) |

## Open items

1. Slot binding probe (G8.3): assign one type per family, trace
   ProgListPkt chan/adrs → slot number → KPROG; converts candidates to
   VERIFIED rows.
2. Voice-kernel classes (ZENOCore voice DSP: OSC/filter/AMP/envelope per
   the voice strings zone `0x612C_xxxx`) are in the 185 no-delay programs;
   voice-side mapping rides the same probe law.
3. Reverb buses (`Rev Delay Feedback` strings) sit in the delay class;
   MFX-type 37 family rows are candidates for shared reverb kernels.

## Wave A tone-engine census (2026-12-08, G9.3 step-1 pass)

Full-catalog decode with the ISA oracle (all 301 images through
`roland-plugout-reveng/asm/disasm.py`), classified by bank-window
semantics (Vol. II ch.6 §7.1: 0=ring, 1=mailbox `22NN`, 2=delay `4NNN`,
3=IOMD `6NNN`, 4=MXM `8NNN`, 5=ARM/LUT `ANNN`, 6=params `CNNN`,
7=hw counters `ENNN`). Data: `kernels/wavea_sig.json` (per-program
signatures); listings: `kernels/listings/K001.lst, K007.lst, K014.lst,
K114.lst, K146.lst`. Status tags as above.

Classification (VERIFIED — machine counts over the decode):

| class | programs | reading |
| :-- | :-: | :-- |
| NOP pad (1 instr) | 37 | loader fill slots (NOP law, SURVEY-1 §9.1) |
| delay + phase | 98 | modulated-delay FX cores (waves C/D) — e.g. K114: allpass resonators (poles `0.998047/−0.998047`, `0.996094`), 7 taps `40B4+`, `1/√2` M/S junction, clamped-phase LFO over mailbox `2040–2043` (listing) |
| phase + params (no delay) | 83 | **oscillators / tone** (wave A, K14) — incl. EQ-family K041/K043 (10p) with `ph_clamp`×18 band limiters |
| params only, no phase | 36 | filters (K15), envelopes (K16), relays |
| delay, no phase | 18 | fixed-delay/EQ types |
| hw-counter, 0 params | 7 | system routing (K001–004 thru family, listing K001: counter-gated copies, mod-511 ring) |
| mailbox (`22NN`) | 2 | **K009/K010 = mod matrix** (sole users; 43/51 param rows, K18) |
| MXM (`8NNN`) | 1 | **K007 = master/MXM stage** (sole writer; DECOMPILED, K19/K20) |
| note-zone readers (`A030–A06F`) | 5 | K007, K014 + **K146/K147/K187 = strike-resonator drums** (K21; K146: `ph_add` pitch `16.0157`, strike `ph_clamp`, resonator poles, tap `4034`) |
| other | 19 | misc |

Tone-synthesis law (VERIFIED): **zero `ldb5*`/`ldidx` LUT transfers in the
whole catalog** — the engine is table-free piecewise-polynomial synthesis:
phase unit (`ph_add/ph_wrap/ph_mod2`), geometry (`ph_tri` = triangle,
`ph_clamp` = saturation/PW/SuperSAW stack), sine by `ymacd` Horner chains
(SDK sample constants 1/6, 1/2, 1 = Taylor sine). Envelopes are software
ramps (`cmp/setflags/cond` + `addxy`), not the ENV block (no `ldb5`, no
ENV-window API users). This retires Open item 2's open question: the
voice-kernel pool is the 83+36 no-delay set, role-bound by stubs
`tasks-gap/kernels/K14_osc.md … K21_vamod.md` (candidates HYPOTHESIS,
slot binding = the same G8.3 probe).

## Per-kernel notes (wave A, pass 2, 2026-12-08)

Decompile-to-note pass over 35 kernel listings: **`kernels/NOTES-waveA.md`**
(unit law, RAW number format, per-kernel algorithms + constants; listings
under `kernels/listings/`). Headline results: K098 = 8-channel LFO bank
(VERIFIED); K264–266 = PWL-parabola modulator shapers publishing to
mailbox `2044–2047` (VERIFIED); K111–113 = stereo 4-stage biquad cascade
(SVF anchor, VERIFIED); K019/020/021/179–181 reclassified as lossy
resonator cascades = reverb/chorus comb (resonator constant family
`0.998047/0.996094/0.99997`); K094–097 = chorus allpass networks
(envelope hypothesis RETRACTED); K060–064/106–109 = shared
log2/exp/atanh math services (atanh series coefficients 2/3, 2/5, 2/7
VERIFIED); tone amp-envelope = open question (no ramp kernel; binding =
G8.3 probe).

## Port harness (G9.3 step-2 foundation, 2026-12-08)

`dsp-model/` = host-tested crate: a bit-exact Rust model of the DSP
arithmetic (RAW format, quant grid, and 14 unit ops) validated against
**28,000 golden vectors** generated through the vendor's blessed
single-instruction harness (`test_core.one_instruction` = full chain
sample on a one-instruction program; device-verified core). Regenerate:
`python3 tools/gen_golden.py dsp-model/golden 2000` (needs
`roland-plugout-reveng/examples/from_scratch/emu`). Wired into `make test`.

Laws pinned by golden probing (VERIFIED, beyond the doc texts):

- Registers re-quantize after **every** instruction (`dspcore.c:83`):
  state words are canonical smallest-exponent encodings; the golden
  comparison compares canonical words, model pass-throughs round-trip.
- **MAC operand mapping** (probe, not doc text): `mac_p1 D,X,Y,W` =
  rD = rX·Y + W; `mac_p1p2 D,X,Y,Z,C,W` = rD = rX·Y + rZ·C + W.
  MAC is exact-integer in the core (`mac_exact`) and applies **no**
  mod-512 (results ≥512 kept unquantized) — the A unit's
  copysign(fmod(|v|,512)) is A-unit-only.
- **B-unit op pairs share a slot; bit 3 of the Y field selects the
  second op** (listed as `-rY` in program listings): ph_add/ph_sub,
  ph_abs/ph_clamp, ph_wrap/ph_tri, ph_mod2/ph_neg. `ph_tri(y) =
  1−2|wrap(−y−1.5)|` confirmed coefficient-for-coefficient.
- A-unit overflow band covered by dedicated near-full-scale vectors
  (mod-512 law); B/MAC vectors use |v|-bounded bands because their
  large results are not RAW-encodable.

Model scope v1: registers only (flags/pending = next increment),
single-instruction semantics; whole-program (multi-slot class)
goldens = step-2 exit item.

### Program-level port harness (2026-12-08)

Whole vendor programs now port and validate the same way. Method:
`tools/gen_prog_kernel.py` transcribes a program mechanically
(`dspcomp.decode_program` → a Rust op table, `dsp-model/kernels/kNNN.rs`);
`dsp-model/src/program.rs` is a program interpreter that mirrors the C core
unit-for-unit (`a_op`/`mac`/`mac_exact`/`quant_ref`/`exec_insn` incl. cond
skip, intra-instruction parallel staging, per-instruction re-quantization,
flags-pending); `tools/gen_prog_golden.py` produces the golden through the
vendor core (`dspref.Machine`, flat-memory full-program simulator) —
read-only addrs seeded on the RAW grid, audio i\*, state s\*, outputs o\*,
flags and hidden h4–7 recorded in the CSV (t = −1 seed row). Goldens in
`dsp-model/golden/`, replayed bit-exact by `dsp-model/tests/program.rs`
(`make test`).

Ported (bit-exact, 64 samples, in `make test`): **K111/K113** (stereo
4-stage biquad cascade = SVF anchor), **K094/K092** (chorus allpass
relay; K092 exercises HID + XFLAG dynamic flags + conditional skips),
**K114** (modulated-delay core: 32 phase pairs), **K063** (math
service: SFU), **K090** (resonator: phase pairs + HID + skips),
**K019** (lossy resonator cascade). Interpreter scope: A (incl.
newton), MAC, B (`b_op` full: SFU, phase pairs, bit ops, shifts,
min/max, divseed), HID, XFLAG (Res → rv/rz → flag_bits), skip conds.
Catalog portability (VERIFIED count, `dsp-model/kernels/portability.json`):
**102/301** programs run on the rig; 199 are blocked — 139 undecodable
at insn 0 (the header walk enters data/garbage: image-structure
suspects), 45 undecodable at a deeper insn inside decodable code
(genuine ISA-class hits, e.g. K098 insn 13), 7 tap (XTAP), 6 jump
(K_J), 2 MAC `op1<2` (generator-only gap). The **asm table is listing-only**: the core decodes classes it
lacks (K063/K090/K092 run); `dspcomp.decode_program` (the core
decoder) is the portability oracle. **K098** (LFO bank) stays blocked
by one undecodable RAW instruction (class 0x45c).

Laws pinned at program level (VERIFIED against the core):

- **grid32 boundary** (`dspcore.h:504`): exact-MAC path requires every
  factor on the 2⁻³² grid **and |v| < 2²⁰**; overflow-band values
  (|v| ≥ 512, kept unquantized) take the core's double path — a model
  that widens the grid range diverges by 1 ULP on large products.
- **A-unit mod-512 is IEEE `fmod`**: for |v| ≥ 2⁶¹, v/512 is already an
  integer in f64, so `fmod(|v|,512) = 0`; an i128-floor model must
  special-case that band (the cast saturates above 2⁶¹).
- **program stream split**: instruction length = header & 0x1F; stop at a
  length-0 header (data tail) **and at the catalog-window end** — the
  last instruction may chain past the window sharing words with the
  neighbouring program (K111/K112 verified); executing past the window
  reads those words (the core does, on flat memory). Window-end binding =
  G8.3 probe.
- Program goldens must **record every seed** (read-only addrs, flags,
  hidden h4–7) in the CSV: divergence localizes only against an identical
  initial state.
