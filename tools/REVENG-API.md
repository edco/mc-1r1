# `roland-plugout-reveng/asm` Quick API Cheat-Sheet

Checked in per `fix-one-opcode-retro.md` takeaway #4 to end per-session API discovery churn.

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
- **`disasm.disassemble_insn(table, words)`** -> `DecodedInsn(status, text, free, slots, reason)`
- **`disasm.program(words, table, name)`** -> `(listing_text, report_dict)`
  - `report_dict["statuses"]`: list of per-instruction floor statuses
  - `report_dict["unit_statuses"]`: dict of per-decoded-unit statuses (word-level view)
- **`disasm.assembles_to(table, text, words, free, pin=None, slots=None)`** -> `bool`
- **`asm.Assembler(table, allow_inferred=True, multiset=False).assemble(src)`** -> `Result(ok, words, errors, rejected)`
- **`layout`**: `prefix_length(layout_str)`, `letters_for(layout_str, body_len)`, `array_positions(layout_str, body_len)`
- **`codec.decode(form, words)`** -> `(variant, fields)` or `(None, None)`

## Number Format & Immediate Convention (Non-Negotiable)
- Device RAW word: `sign (bit 31) | scale e (bits 30..29) | mantissa m (bits 28..0)`, value = `(-1)^sign * m * 2^(4e - 32)`.
- Use `tools/probe_lib/numfmt.py` (`raw_encode`, `raw_value`, `decode_raw_imm`, `extract_slot_imms`) — **never** hand-roll `raw_encode` or parse `#raw.<hex>` without MSB-aligning `<< (32 - width)`.
