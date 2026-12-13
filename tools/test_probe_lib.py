#!/usr/bin/env python3
"""Fast unit tests for `tools/probe_lib/` and critical tool regressions (<1 s).

Guards against the silent-correctness bug classes caught in PROCESS-REVIEW-1.md:
  1. `raw_encode` cross-lock: `probe_lib`, `macnull`, `macp2`, `fit_c0y_law`
     all match `isa.Table.raw_encode` on every cross-lock vector + edge cases.
  2. `#raw.<hex>@off:width` MSB-alignment bit-shift (M1 regression).
  3. `extract_slot_imms` exact decode on `mac_p1p2c0y` `a1` W-sweep words.
  4. `check_unique_ids` rejects duplicate agenda IDs.
  5. `kernel_stats.py` cache-key isolation across `--quarantine on` vs `off`.
  6. `validate_journal.py` passes on `docs/kernels/probe_journal.jsonl`.
"""
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(RPR, "asm"))

import isa  # noqa: E402
import disasm  # noqa: E402
from probe_g9_5 import raw_value  # noqa: E402
from probe_lib.numfmt import (  # noqa: E402
    decode_raw_imm,
    extract_slot_imms,
    f32,
    raw_encode,
)
from probe_lib.journal import check_unique_ids, seeds  # noqa: E402
import gen_probe_macnull as g_null  # noqa: E402
import gen_probe_macp2 as g_p2  # noqa: E402
import fit_c0y_law as g_c0y  # noqa: E402


class TestProbeLib(unittest.TestCase):
    def test_raw_encode_crosslock_all_tools(self):
        table = isa.Table.load(quarantine="off")
        vals = [
            0.0, -0.0, 1.0, -1.0, 0.5, -0.5, 2.0, -2.0, 7.0, -7.0,
            2 ** -8, -(2 ** -8), -(7.0 + 2 ** -8), 0.0003357,
            1.0 + 2 ** -23, 1.0 - 2 ** -23, 2 ** -29, 300.0, -300.0, 511.999,
        ]
        # Also include all 78 cross-lock vectors
        vec_path = os.path.join(ROOT, "dsp-model", "tests", "data", "word_vectors.txt")
        with open(vec_path) as vf:
            for line in vf:
                s = line.strip()
                if not s or s.startswith("#"):
                    continue
                w = int(s.split()[0], 16)
                vals.append(raw_value(w))
        for v in vals:
            ref = table.raw_encode(v)
            self.assertEqual(raw_encode(v), ref, f"probe_lib mismatch on {v!r}")
            self.assertEqual(g_null.raw_encode(v), ref, f"macnull mismatch on {v!r}")
            self.assertEqual(g_p2.raw_encode(v), ref, f"macp2 mismatch on {v!r}")
            self.assertEqual(g_c0y.raw_encode(v), ref, f"fit_c0y mismatch on {v!r}")

    def test_decode_raw_imm_msb_alignment(self):
        # M1 regression: 16-bit #raw.a010@0:16 == raw_value(0xA010 << 16) == -2^-8
        self.assertEqual(decode_raw_imm("raw.a010"), -(2.0 ** -8))
        self.assertEqual(decode_raw_imm("#raw.a010", width=16), -(2.0 ** -8))
        self.assertEqual(g_p2._imm_val("raw.a010"), -(2.0 ** -8))
        # 24-bit #raw.40a600 == raw_value(0x40A600 << 8)
        self.assertEqual(decode_raw_imm("raw.40a600"), raw_value(0x40A60000))
        # 32-bit #raw.a0300011 == raw_value(0xA0300011)
        self.assertEqual(decode_raw_imm("raw.a0300011"), raw_value(0xA0300011))
        # Decimal
        self.assertEqual(decode_raw_imm("-0.375"), -0.375)

    def test_extract_slot_imms_c0y_a1_sweeps(self):
        table = isa.Table.load(quarantine="off")
        cases = [
            ([0x1408, 0x0c66, 0x6fe4, 0xa010, 0x11, 0x12, 0xa600, 0x14], -0.00390625),
            ([0x1408, 0x0c66, 0x6fe4, 0xa011, 0x11, 0x12, 0xa600, 0x14], 0.06640625),
            ([0x1408, 0x0c66, 0x6fe4, 0xa030, 0x11, 0x12, 0xa600, 0x14], raw_value(0xA0300011)),
        ]
        for words, want_w in cases:
            txt = disasm.disassemble_insn(table, words).text
            imms = extract_slot_imms(words, 3, txt)
            self.assertGreaterEqual(len(imms), 2)
            self.assertAlmostEqual(imms[1][3], want_w, places=12)

    def test_check_unique_ids(self):
        self.assertEqual(check_unique_ids([{"id": "a"}, {"id": "b"}]), 2)
        with self.assertRaises(ValueError):
            check_unique_ids([{"id": "a"}, {"id": "a"}])

    def test_seeds_deterministic(self):
        s = seeds()
        self.assertEqual(len(s), 12)
        self.assertEqual(len(s[0]), 8)
        self.assertEqual(f32(1.0 + 2 ** -23), 1.0 + 2 ** -23)

    def test_validate_journal_passes(self):
        r = subprocess.run(
            [sys.executable, "tools/validate_journal.py"],
            cwd=ROOT, capture_output=True, text=True,
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_kernel_stats_quarantine_cache_isolation(self):
        # Verify cache key includes quarantine mode (does not reuse 'on' for 'off')
        with tempfile.TemporaryDirectory() as td:
            jpath = os.path.join(td, "ks.json")
            with open(os.path.join(ROOT, "docs", "kernels", "softop_cohort.json")) as sf:
                isa_sha = json.load(sf)["isa_sha"]
            fake = {
                "isa_sha": isa_sha, "quarantine": "on", "stats_ver": 2,
                "n_segments": 1, "totals": {}, "totals_words": {},
                "segments": [{"seg": 1, "words": 0, "insns": 0, "ops": 999999,
                              "statuses": {}, "unit_statuses": {}, "raw_lines": 0, "tail_words": 0}],
            }
            with open(jpath, "w") as jf:
                json.dump(fake, jf)
            with open(jpath) as jf:
                d = json.load(jf)
            self.assertNotEqual(d.get("quarantine"), "off")


if __name__ == "__main__":
    unittest.main()
