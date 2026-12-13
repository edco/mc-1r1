"""Unified journal, agenda, and campaign-seed helpers (`tools/probe_lib/journal.py`)."""
import collections
import glob
import json
import os
import random

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
JOURNAL_PATH = os.path.join(ROOT, "docs", "kernels", "probe_journal.jsonl")

VALUES = [k / 8 for k in range(-7, 8) if k] + [1.5, -1.5]
NSEED = 12


def seeds():
    """Canonical 12-seed register preload table (bit-identical to probe_campaign.seeds)."""
    rnd = random.Random(20261208)
    return [[rnd.choice(VALUES) for _ in range(8)] for _ in range(NSEED)]


def load_journal(path=JOURNAL_PATH, status="done", policy="first"):
    """Load journal rows keyed by `id`.

    `policy="first"` keeps the earliest row (matches journal_to_vectors /
    joint_bridge); `policy="last"` keeps the latest row.
    """
    rows = {}
    if not os.path.exists(path):
        return rows
    with open(path) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                rec = json.loads(line)
            except json.JSONDecodeError:
                continue
            if status is not None and rec.get("status") != status:
                continue
            rid = rec.get("id")
            if not rid:
                continue
            if policy == "first" and rid in rows:
                continue
            rows[rid] = rec
    return rows


def load_agendas(patterns):
    """Load one or more agenda JSON files/globs into `{id: entry}`."""
    out = {}
    for pat in patterns:
        for path in sorted(glob.glob(pat)):
            d = json.load(open(path))
            probes = d if isinstance(d, list) else list(d.values())
            for p in probes:
                out[p["id"]] = p
    return out


def check_unique_ids(entries, context="agenda"):
    """Assert every entry in `entries` has a unique `id`. Raises ValueError on duplicates."""
    counts = collections.Counter(e["id"] for e in entries)
    dups = sorted((k, v) for k, v in counts.items() if v > 1)
    if dups:
        sample = ", ".join(f"{k} (x{v})" for k, v in dups[:5])
        raise ValueError(f"{context}: {len(dups)} duplicate probe ID(s): {sample}")
    return len(entries)


def make_entry(eid, variant, stage, words, D, regs,
               read_off=0x10, read_words=8, seed=0, pred=None, **extra):
    """Canonical agenda entry builder for `run_agenda_bench.py`."""
    ent = {
        "id": eid,
        "variant": variant,
        "stage": stage,
        "seed": seed,
        "words": list(words),
        "read_off": read_off,
        "read_words": read_words,
        "D": D,
        "regs": list(regs),
    }
    if pred is not None:
        ent["pred"] = pred
    ent.update(extra)
    return ent
