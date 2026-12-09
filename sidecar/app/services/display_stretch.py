# SPDX-License-Identifier: AGPL-3.0-or-later

"""
Jura Trace Sidecar — contrast stretch for pictures a person looks at.

Display only. Nothing here feeds a score, a threshold or a verdict: the
detectors work out their numbers from the raw values first, and call this
afterwards to make the picture they hand back readable.

Why it exists: scaling by the single largest value (255 / max) lets one
outlying pixel set the brightness of the whole picture. On an ordinary
camera JPEG the ELA picture then has a median of 0 and a mean near 10 out
of 255, which a person sees as a black box (Paul, 9 December 2026).
"""

import math

import numpy as np

# The value shown as full white. The few values above it are clipped.
DISPLAY_PERCENTILE = 99.5
# Below 1 lifts the faint end, so low differences are visible, not black.
DISPLAY_GAMMA = 0.7


def stretch_for_display(
    values: np.ndarray,
    percentile: float = DISPLAY_PERCENTILE,
    gamma: float = DISPLAY_GAMMA,
) -> np.ndarray:
    """Map non-negative values to 0..255 so the bulk of them is visible.

    The lowest value maps to 0 and the `percentile` value to 255. An array
    with no spread comes back all zero.
    """
    arr = np.asarray(values, dtype=np.float32)
    if arr.size == 0:
        return np.zeros(arr.shape, dtype=np.uint8)
    low = float(arr.min())
    top = float(np.percentile(arr, percentile))
    if top <= low:
        top = float(arr.max())
    if top <= low:
        return np.zeros(arr.shape, dtype=np.uint8)
    scaled = np.clip((arr - low) / (top - low), 0.0, 1.0)
    return np.round(255.0 * scaled**gamma).astype(np.uint8)


def block_size_for(width: int, height: int) -> int:
    """Side of the square a picture's local average is taken over.

    About 512 blocks along the longer side, never fewer than 4 pixels or
    more than 16, and 1 for a picture too small to average.
    """
    longest = max(width, height)
    if min(width, height) < 8:
        return 1
    return max(4, min(16, math.ceil(longest / 512)))


def block_mean(arr: np.ndarray, block: int) -> np.ndarray:
    """Mean of each `block` x `block` square of an (H, W, C) uint8 array.

    Edge rows and columns that do not fill a square are left out. Sums are
    integer, so no float copy of the full picture is made.
    """
    if block <= 1:
        return arr.astype(np.float32)
    h, w = arr.shape[0] // block * block, arr.shape[1] // block * block
    channels = arr.shape[2]
    squares = arr[:h, :w].reshape(h // block, block, w // block, block, channels)
    sums = squares.sum(axis=3, dtype=np.uint32).sum(axis=1, dtype=np.uint32)
    return sums.astype(np.float32) / float(block * block)
