"""Shared MC-101 probe-campaign framework (`tools/probe_lib/`).

Single source of truth for:
  - numfmt:    ISA RAW word encode/decode (cross-locked with isa.py / Rust DspWord),
               bit-width-aware `#raw.<hex>@off:width` immediate decoding, f32 rounding.
  - journal:   append-only journal reader, canonical seeds(), agenda loader,
               intra-agenda duplicate-ID validator, entry factory.
  - construct: disk-cached 64K N-word sweep for Construct templates.
"""
