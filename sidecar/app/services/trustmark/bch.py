# SPDX-License-Identifier: AGPL-3.0-or-later

"""
Binary BCH code over GF(2^7), written for Jura Trace from the textbook
construction (generator polynomial from minimal polynomials, syndromes,
Berlekamp-Massey, Chien search). It is not derived from Adobe's
``bchecc.py`` or the Linux kernel's ``bch.c``.

TrustMark uses the field GF(2^7) with primitive polynomial 137
(x^7 + x^3 + 1), so the full code length is 127 bits. A packet uses a
shortened code: the data bits, padded with zeros to whole bytes, followed
by ``7 * t`` check bits. Bits are ordered most significant first: the first
bit of the message is the coefficient of the highest power of x. That is
the convention TrustMark's codewords follow; the tests check it against
codewords from Adobe's ``trustmark`` crate.
"""

from __future__ import annotations

from functools import lru_cache

M = 7
N = (1 << M) - 1  # 127
PRIMITIVE_POLY = 137  # x^7 + x^3 + 1


@lru_cache(maxsize=1)
def _tables() -> tuple[list[int], list[int]]:
    """Antilog (exp) and log tables for GF(2^7)."""
    exp = [0] * (2 * N)
    log = [0] * (N + 1)
    x = 1
    for i in range(N):
        exp[i] = x
        log[x] = i
        x <<= 1
        if x & (1 << M):
            x ^= PRIMITIVE_POLY
    for i in range(N, 2 * N):
        exp[i] = exp[i - N]
    return exp, log


def _gf_mul(a: int, b: int) -> int:
    if a == 0 or b == 0:
        return 0
    exp, log = _tables()
    return exp[log[a] + log[b]]


def _gf_inv(a: int) -> int:
    exp, log = _tables()
    return exp[(N - log[a]) % N]


def _gf_pow_alpha(k: int) -> int:
    exp, _ = _tables()
    return exp[k % N]


def _poly2_mul(a: int, b: int) -> int:
    """Multiply two polynomials over GF(2), each held as an int bit mask."""
    out = 0
    while b:
        if b & 1:
            out ^= a
        a <<= 1
        b >>= 1
    return out


def _minimal_poly(i: int) -> int:
    """Minimal polynomial over GF(2) of alpha^i, as a bit mask."""
    # The conjugates of alpha^i are alpha^(i * 2^k).
    conj = []
    e = i % N
    while e not in conj:
        conj.append(e)
        e = (e * 2) % N
    # Multiply out (x - alpha^e) for each conjugate, coefficients in GF(2^7).
    poly = [1]  # lowest degree first
    for e in conj:
        root = _gf_pow_alpha(e)
        nxt = [0] * (len(poly) + 1)
        for k, c in enumerate(poly):
            nxt[k + 1] ^= c
            nxt[k] ^= _gf_mul(c, root)
        poly = nxt
    mask = 0
    for k, c in enumerate(poly):
        if c not in (0, 1):  # pragma: no cover - would mean a maths error
            raise AssertionError("minimal polynomial has a non-binary coefficient")
        if c:
            mask |= 1 << k
    return mask


@lru_cache(maxsize=None)
def generator(t: int) -> int:
    """Generator polynomial for a t-error-correcting code, as a bit mask."""
    g = 1
    seen: set[int] = set()
    for i in range(1, 2 * t + 1):
        m = _minimal_poly(i)
        if m not in seen:
            seen.add(m)
            g = _poly2_mul(g, m)
    return g


def ecc_bit_count(t: int) -> int:
    return generator(t).bit_length() - 1


def encode(message_bits: list[int], t: int) -> list[int]:
    """Check bits for ``message_bits`` (most significant first)."""
    g = generator(t)
    r = ecc_bit_count(t)
    if len(message_bits) + r > N:
        raise ValueError("message too long for a 127-bit BCH code")
    rem = 0
    for bit in message_bits:
        feedback = ((rem >> (r - 1)) & 1) ^ (bit & 1)
        rem = (rem << 1) & ((1 << r) - 1)
        if feedback:
            rem ^= g & ((1 << r) - 1)
    return [(rem >> (r - 1 - k)) & 1 for k in range(r)]


def decode(codeword_bits: list[int], t: int) -> tuple[list[int], int] | None:
    """
    Correct up to t bit errors in a (shortened) codeword, most significant
    bit first. Returns the corrected bits and the number of bits flipped, or
    None when the errors cannot be corrected.
    """
    n = len(codeword_bits)
    if n > N:
        raise ValueError("codeword longer than 127 bits")
    exp, _ = _tables()

    # Syndromes S_j = r(alpha^j), j = 1..2t. Bit k has degree n - 1 - k.
    syndromes = []
    for j in range(1, 2 * t + 1):
        s = 0
        for k, bit in enumerate(codeword_bits):
            if bit:
                s ^= exp[(j * (n - 1 - k)) % N]
        syndromes.append(s)
    if not any(syndromes):
        return list(codeword_bits), 0

    # Berlekamp-Massey: error locator sigma(x), lowest degree first.
    sigma = [1]
    prev = [1]
    length = 0
    shift = 1
    prev_disc = 1
    for i in range(2 * t):
        disc = syndromes[i]
        for k in range(1, length + 1):
            if k < len(sigma):
                disc ^= _gf_mul(sigma[k], syndromes[i - k])
        if disc == 0:
            shift += 1
            continue
        coef = _gf_mul(disc, _gf_inv(prev_disc))
        candidate = sigma + [0] * max(0, len(prev) + shift - len(sigma))
        for k, c in enumerate(prev):
            candidate[k + shift] ^= _gf_mul(coef, c)
        if 2 * length <= i:
            prev, length, prev_disc, shift = sigma, i + 1 - length, disc, 1
        else:
            shift += 1
        sigma = candidate
    while len(sigma) > 1 and sigma[-1] == 0:
        sigma.pop()
    if length > t or len(sigma) - 1 != length:
        return None

    # Chien search over the positions that exist in the shortened code.
    # An error at degree d is a root of sigma at alpha^(-d).
    error_degrees = []
    for d in range(n):
        x = exp[(N - d) % N]
        val = 0
        xp = 1
        for c in sigma:
            if c:
                val ^= _gf_mul(c, xp)
            xp = _gf_mul(xp, x)
        if val == 0:
            error_degrees.append(d)
    if len(error_degrees) != length:
        return None

    corrected = list(codeword_bits)
    for d in error_degrees:
        corrected[n - 1 - d] ^= 1
    return corrected, len(error_degrees)
