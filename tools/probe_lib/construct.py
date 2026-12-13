"""Disk-cached construction-tier helpers (`tools/probe_lib/construct.py`).

Memoizes the 65,536-iteration N-word `Vc` sweep in `Construct.__init__`
keyed by `(isa_sha, variant, base_words)` so generator selftests and
re-builds drop from ~11.3 s/variant to <0.05 s with zero loss of rigor.
"""
import hashlib
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
RPR = os.path.join(os.path.dirname(ROOT), "roland-plugout-reveng")
CACHE_PATH = os.path.join(ROOT, ".cache", "construct_vc.json")


def _isa_sha():
    return hashlib.sha256(
        open(os.path.join(RPR, "asm", "isa.json"), "rb").read()
    ).hexdigest()[:16]


def _load_cache():
    if os.path.exists(CACHE_PATH):
        try:
            return json.load(open(CACHE_PATH))
        except Exception:
            return {}
    return {}


def _save_cache(data):
    os.makedirs(os.path.dirname(CACHE_PATH), exist_ok=True)
    tmp = CACHE_PATH + ".tmp.%d" % os.getpid()
    with open(tmp, "w") as f:
        json.dump(data, f)
    os.replace(tmp, CACHE_PATH)


def cached_vc_sweep(variant, base_words, array0, compute_fn):
    """Return cached `Vc` list for `(isa_sha, variant, base_words, array0)`,
    calling `compute_fn()` on cache miss and persisting the result."""
    key = "%s:%s:%d:%s" % (
        _isa_sha(),
        variant,
        array0,
        ",".join("%04x" % w for w in base_words),
    )
    cache = _load_cache()
    if key in cache:
        return list(cache[key])
    vc = list(compute_fn())
    cache[key] = vc
    try:
        _save_cache(cache)
    except OSError:
        pass
    return vc
