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

# The ELA picture (review of 9 December 2026). A stretch from each picture's
# own lowest value to its own 99.5th percentile drew a difference of 2 in 255
# as full white on a clean camera photo, and rounding noise of 0.125 in 255
# as white specks on a JPEG last saved at quality 90. So the ELA picture has
# a fixed scale for small differences: full white is never a local difference
# below ELA_DISPLAY_FLOOR (out of 255), and black is always no difference. A
# file whose differences are larger than the floor is still scaled to its own
# 99.5th percentile, so it does not burn out.
ELA_DISPLAY_FLOOR = 8.0
ELA_DISPLAY_GAMMA = 0.5

# Longest side of the picture handed to the screen. Large enough to show
# detail when a person enlarges it, small enough that a 48 MP file costs a
# few megabytes, not a full-size copy. Never larger than the file itself.
DISPLAY_MAX_SIDE = 1600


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


def stretch_with_floor(
    values: np.ndarray,
    floor: float = ELA_DISPLAY_FLOOR,
    percentile: float = DISPLAY_PERCENTILE,
    gamma: float = ELA_DISPLAY_GAMMA,
) -> np.ndarray:
    """Map non-negative values to 0..255 on a scale that starts at zero.

    Zero maps to 0. Full white is the `percentile` value or `floor`,
    whichever is larger, so values far below `floor` stay dark however
    little spread the array has. Display only.
    """
    arr = np.asarray(values, dtype=np.float32)
    if arr.size == 0:
        return np.zeros(arr.shape, dtype=np.uint8)
    top = max(float(np.percentile(arr, percentile)), float(floor))
    if top <= 0.0:
        return np.zeros(arr.shape, dtype=np.uint8)
    scaled = np.clip(arr / top, 0.0, 1.0)
    return np.round(255.0 * scaled**gamma).astype(np.uint8)


def display_step_for(width: int, height: int, max_side: int = DISPLAY_MAX_SIDE) -> int:
    """How many pixels of the file one pixel of the display picture covers.

    1 for a file no longer than `max_side`, so its picture is never larger
    than the file and never smaller than it needs to be. Never more than
    the short side, so a very thin image still has a row or column to show
    (its picture is then longer than `max_side`).
    """
    step = math.ceil(max(width, height) / max_side)
    return max(1, min(step, width, height))


def box_smooth(arr: np.ndarray, size: int) -> np.ndarray:
    """Mean of each pixel's `size` x `size` neighbourhood, same shape back.

    For an (H, W, C) float array. Edges repeat the outermost pixel. Uses
    running sums, so the cost does not grow with `size`, and works one
    channel at a time to keep the temporaries small.
    """
    out = np.asarray(arr, dtype=np.float32)
    if size <= 1 or out.shape[0] < 2 or out.shape[1] < 2:
        return out
    before = size // 2
    after = size - 1 - before
    out = out.copy()
    for channel in range(out.shape[2]):
        plane = out[:, :, channel]
        for axis in (0, 1):
            pad = [(0, 0), (0, 0)]
            pad[axis] = (before + 1, after)
            sums = np.cumsum(
                np.pad(plane, pad, mode="edge"), axis=axis, dtype=np.float64
            )
            n = plane.shape[axis]
            if axis == 0:
                plane = (sums[size : size + n] - sums[:n]) / size
            else:
                plane = (sums[:, size : size + n] - sums[:, :n]) / size
        out[:, :, channel] = plane
    return out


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
    integer, so no float copy of the full picture is made, and the rows are
    taken a band at a time so the temporaries stay small on a 48 MP file.
    """
    if block <= 1:
        return arr.astype(np.float32)
    h, w = arr.shape[0] // block * block, arr.shape[1] // block * block
    channels = arr.shape[2]
    rows, cols = h // block, w // block
    out = np.empty((rows, cols, channels), dtype=np.float32)
    band = 64
    for start in range(0, rows, band):
        stop = min(rows, start + band)
        squares = arr[start * block : stop * block, :w].reshape(
            stop - start, block, cols, block, channels
        )
        sums = squares.sum(axis=3, dtype=np.uint32).sum(axis=1, dtype=np.uint32)
        out[start:stop] = sums.astype(np.float32) / float(block * block)
    return out
