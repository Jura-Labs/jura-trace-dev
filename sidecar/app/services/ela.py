# SPDX-License-Identifier: AGPL-3.0-or-later

"""
Jura Trace Sidecar — Error Level Analysis (ELA).

ELA detects JPEG compression artefacts that indicate image manipulation.
When an unmodified JPEG is re-saved at the same quality level, compression
artefacts are uniform. Edited regions show different error levels because
they were compressed at a different stage.

Algorithm:
1. Load original image as RGB.
2. Re-save as JPEG at a known quality level (default 90).
3. Compute pixel-wise absolute difference.
4. Average the difference locally and stretch it for visibility (display
   only; the statistics come from the raw difference).
5. Regions with significantly different error levels indicate manipulation.
"""

import base64
import io

import numpy as np
from PIL import Image, ImageChops

from app.models.schemas import ElaResponse
from app.services.display_stretch import (
    block_mean,
    block_size_for,
    box_smooth,
    display_step_for,
    stretch_with_floor,
)


def perform_ela(image_bytes: bytes, quality: int = 90) -> ElaResponse:
    """
    Perform Error Level Analysis on an image.

    Args:
        image_bytes: Raw bytes of the input image.
        quality: JPEG recompression quality (1-100). 90 recommended.

    Returns:
        ElaResponse with heatmap, statistics, and manipulation score.

    Raises:
        ValueError: If image cannot be decoded.
    """
    try:
        original = Image.open(io.BytesIO(image_bytes)).convert("RGB")
    except Exception as exc:
        raise ValueError(f"Cannot decode image: {exc}") from exc

    # Re-save at specified JPEG quality
    buffer = io.BytesIO()
    original.save(buffer, format="JPEG", quality=quality)
    buffer.seek(0)
    recompressed = Image.open(buffer)

    # Pixel-wise difference
    ela_image = ImageChops.difference(original, recompressed)

    # Statistics
    extrema = ela_image.getextrema()
    max_diff = max(ex[1] for ex in extrema)

    # v1.3.0 memory (8 GB laptops): integer sums are exact here, so these
    # means equal the float64 ones bit for bit, without a float64 copy of
    # the whole image.
    ela_array = np.asarray(ela_image, dtype=np.uint8)
    mean_diff = float(ela_array.sum(dtype=np.uint64)) / ela_array.size
    # Every number is now worked out. Let go of the three full-size images
    # before the display picture is built, so its temporaries do not sit on
    # top of them (a 48 MP file is 144 MB for each).
    del original, recompressed, buffer, ela_image

    # The picture a person looks at. Display only: the numbers above are
    # already worked out and nothing below changes them. Most pixels of an
    # ordinary JPEG differ by 0 or 1 after the re-save, so the picture shows
    # a local average, not single pixels.
    #
    # Size: up to DISPLAY_MAX_SIDE on the long side and never larger than
    # the file, so "click to enlarge" shows detail. The average is taken
    # over the same area of the file as before (4 to 16 pixels across), as
    # a sliding window on the display grid.
    #
    # Brightness: a fixed scale for small differences (see
    # ELA_DISPLAY_FLOOR), so a clean photo is not drawn in full white.
    width, height = ela_array.shape[1], ela_array.shape[0]
    step = display_step_for(width, height)
    window = max(1, round(block_size_for(width, height) / step))
    local = block_mean(ela_array, step)
    del ela_array
    local = box_smooth(local, window)
    ela_enhanced = Image.fromarray(stretch_with_floor(local))
    del local

    # Encode as base64 PNG
    output_buffer = io.BytesIO()
    ela_enhanced.save(output_buffer, format="PNG")
    ela_base64 = base64.b64encode(output_buffer.getvalue()).decode("utf-8")

    # Normalised score: 0.0 (clean) to 1.0 (highly manipulated)
    score = min(mean_diff / 25.0, 1.0)

    # Heuristic threshold for suspicious flag
    suspicious = mean_diff > 12.0

    return ElaResponse(
        ela_image_base64=ela_base64,
        max_difference=round(max_diff, 2),
        mean_difference=round(mean_diff, 2),
        score=round(score, 4),
        suspicious=suspicious,
    )
