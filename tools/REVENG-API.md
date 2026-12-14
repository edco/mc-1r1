# `roland-plugout-reveng/asm` Quick API Cheat-Sheet

Quick reference to end per-session API discovery churn.

## Paths (from `mc-1r1/tools/*.py`)
```python
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR  = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, os.path.join(RPR, "asm"))
```

## Core Entry Points
- **`isa.Table.load(path=DEFAULT, quarantine="on"|"off")`**:
  - Ground-truth consumers (goldens, soft-op cohort, gap register, probe generators) **MUST** use `quarantine="off"`.
  - `table.classes[cls_int]` -> `ClassDef(layout, status, status_by_length, pattern, ...)`
  - `table.mnemonics[name]` -> `Variant(mnemonic, form, status, when, fields, shows, coef_bits, quarantined, evidence)`
  - `table.forms_by_name["mac"|"alu_a"|"alu_b"|"transfer"]` -> `Form`
  - `table.raw_encode(v)` / `table.raw_decode(w)` -> canonical 32-bit MC-101 RAW format word (cross-locked with Rust `DspWord`).
- **`disasm.disassemble_insn(table, words, synthesize=False)`** -> `DecodedInsn(status, text, free, slots, reason)`
- **`disasm.program(words, table, name, synthesize=False)`** -> `(listing_text, report_dict)`
  - `synthesize=True` falls back to `isa.synthesized_class_def(cls)` for any valid hardware ROM class absent from `isa.json`.
  - `report_dict["statuses"]`: list of per-instruction floor statuses
  - `report_dict["unit_statuses"]`: dict of per-decoded-unit statuses (word-level view)
- **`disasm.assembles_to(table, text, words, free, pin=None, slots=None)`** -> `bool`
- **`asm.Assembler(table, allow_inferred=True, multiset=False, synthesize=True, synthesize_only=False).assemble(src)`** -> `Result(ok, words, errors, rejected)`
  - `synthesize=True` (default): falls back to the silicon-verified hardware ROM when no `isa.json` class holds the requested units (including unseen classes like `0x4e6 MATTTTTT`, `0x726 TTTTTTTT`).
  - `synthesize_only=True`: bypasses `isa.json["classes"]` and always emits canonical hardware ROM headers directly.
- **Closed-form class-ROM synthesizer (`isa.py`, verified 168/168 on silicon):**
  - `isa.class_allowed(units)` -> `bool` (`(#M+#A)<=2 or (#M+#A==3 and #C>=1)`)
  - `isa.synthesize_class(units)` -> canonical `cls` int or `None`
  - `isa.synthesize_layout(cls)` -> canonical unit prefix (`M/A/B/C/T`) or `None` (masks bit 5)
  - `isa.synthesize_header(units, total_length)` -> 16-bit header word or `None`
  - `isa.synthesized_class_def(cls)` -> synthesized `ClassDef` or `None`
- **`layout`**: `prefix_length(layout_str)`, `letters_for(table, cls, body_len, class_def=None)`, `array_positions(letters, prefix)`
- **`codec.decode(form, words)`** -> `(variant, fields)` or `(None, None)`

## Number Format & Immediate Convention (Non-Negotiable)
- Device RAW word: `sign (bit 31) | scale e (bits 30..29) | mantissa m (bits 28..0)`, value = `(-1)^sign * m * 2^(4e - 32)`.
- Use `tools/probe_lib/numfmt.py` (`raw_encode`, `raw_value`, `decode_raw_imm`, `extract_slot_imms`) — **never** hand-roll `raw_encode` or parse `#raw.<hex>` without MSB-aligning `<< (32 - width)`.
