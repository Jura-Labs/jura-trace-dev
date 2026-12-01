# SPDX-License-Identifier: AGPL-3.0-or-later

"""
TrustMark 100-bit packets, BCH_5 schema only.

A packet is 61 data bits, 35 BCH check bits (t = 5) and 4 version bits
``0001``. The check bits are computed over the data padded with three zero
bits to a whole number of bytes, as TrustMark does.

Jura Trace embeds only BCH_5 and reads only BCH_5. TrustMark's own reader
tries every schema in turn, and on unmarked images one of them "corrects"
often enough to matter (3 of 20 in our spike, 5.9 to 15.3% in the paper).
So a read succeeds only when all three hold:

1. the schema bits (the last two) say BCH_5,
2. BCH decoding with t = 5 succeeds, and
3. the three padding bits are still zero after correction.

Even then the result is only a candidate: the caller must match it against
an ID it can check before calling anything "found".
"""

from __future__ import annotations

from dataclasses import dataclass

from . import bch

PACKET_BITS = 100
DATA_BITS = 61
T = 5
ECC_BITS = 35
PAD_BITS = (8 - DATA_BITS % 8) % 8  # 3
VERSION_BITS = "0001"
SCHEMA = "BCH_5"


def _check_bitstring(bits: str, max_len: int) -> None:
    if any(c not in "01" for c in bits):
        raise ValueError("payload must be a string of 0 and 1")
    if len(bits) > max_len:
        raise ValueError(
            f"payload has {len(bits)} bits; BCH_5 carries at most {max_len}"
        )


def encode_packet(data: str) -> str:
    """
    The 100-bit packet for a data bit string of up to 61 bits. Shorter data
    is padded with zeros on the right, as TrustMark does.
    """
    _check_bitstring(data, DATA_BITS)
    data = data.ljust(DATA_BITS, "0")
    message = [int(c) for c in data] + [0] * PAD_BITS
    ecc = bch.encode(message, T)
    if len(ecc) != ECC_BITS:  # pragma: no cover - fixed by the maths
        raise AssertionError("unexpected check-bit count")
    return data + "".join(map(str, ecc)) + VERSION_BITS


@dataclass(frozen=True)
class ReadResult:
    """A packet that passed all three checks."""

    data: str  # 61 bits
    bits_corrected: int


def decode_packet(raw: str) -> ReadResult | None:
    """Apply the three checks above to 100 raw bits. None when any fails."""
    if len(raw) != PACKET_BITS or any(c not in "01" for c in raw):
        raise ValueError("a packet is 100 bits of 0 and 1")
    if raw[-2:] != VERSION_BITS[-2:]:
        return None
    data = [int(c) for c in raw[:DATA_BITS]]
    ecc = [int(c) for c in raw[DATA_BITS : DATA_BITS + ECC_BITS]]
    decoded = bch.decode(data + [0] * PAD_BITS + ecc, T)
    if decoded is None:
        return None
    corrected, flips = decoded
    if any(corrected[DATA_BITS : DATA_BITS + PAD_BITS]):
        return None
    return ReadResult("".join(map(str, corrected[:DATA_BITS])), flips)
