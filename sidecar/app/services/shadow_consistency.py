# SPDX-License-Identifier: AGPL-3.0-or-later

"""
Jura Trace Sidecar — Shadow/Lighting Direction Consistency Analysis.

Estimates the dominant light direction across image regions using gradient
analysis. Detects when regions have incompatible shadow/light directions,
which may indicate compositing from multiple source images with different
lighting conditions.

Algorithm:
1. Convert to greyscale, compute Sobel gradients.
2. Compute magnitude-weighted circular mean of gradient angles globally.
3. Segment foreground into connected components via Otsu threshold.
4. For each component, compute local light direction.
5. Flag components with >80 degree deviation from the global direction.
"""

import base64

import cv2
import numpy as np


def perform_shadow_consistency(image_bytes: bytes) -> dict:
    """
    Estimate dominant light direction across image regions using gradient
    analysis. Detect when regions have incompatible shadow/light directions.

    Args:
        image_bytes: Raw bytes of the input image.

    Returns:
        Dict with heatmap, per-region directions, inconsistency counts, and summary.
    """
    nparr = np.frombuffer(image_bytes, np.uint8)
    img = cv2.imdecode(nparr, cv2.IMREAD_COLOR)
    del nparr
    if img is None:
        return _neutral_result("Could not decode image")

    # Memory (W48-17): the arrays below are float64 at full image size, so on
    # a 48 MP photo each one is about 366 MB. Work is done in place and each
    # array is freed when it is no longer needed. Every element still goes
    # through the same numpy and OpenCV calls in the same order, in float64,
    # so the answer is bit-identical to the earlier version (pinned by
    # tests/test_shadow_consistency.py).
    h, w = img.shape[:2]
    # One greyscale conversion serves both the gradients and the threshold.
    grey_u8 = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY)
    del img
    grey = grey_u8.astype(np.float64)

    # Compute gradients
    grad_x = cv2.Sobel(grey, cv2.CV_64F, 1, 0, ksize=3)
    grad_y = cv2.Sobel(grey, cv2.CV_64F, 0, 1, ksize=3)
    del grey

    # angle = arctan2(grad_y, grad_x) * 180 / pi, -180 to 180. Taken before
    # the gradients are squared in place below.
    angle = np.arctan2(grad_y, grad_x)
    np.multiply(angle, 180, out=angle)
    np.divide(angle, np.pi, out=angle)

    # magnitude = sqrt(grad_x**2 + grad_y**2), built in grad_x's buffer.
    magnitude = np.square(grad_x, out=grad_x)
    np.add(magnitude, np.square(grad_y, out=grad_y), out=magnitude)
    del grad_x, grad_y
    np.sqrt(magnitude, out=magnitude)

    # Global dominant light direction (magnitude-weighted circular mean)
    global_direction = _weighted_circular_mean(angle, magnitude)

    # Segment into foreground components using Otsu threshold
    _, binary = cv2.threshold(grey_u8, 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)
    del grey_u8

    # Find connected components
    num_labels, labels, stats, _centroids = cv2.connectedComponentsWithStats(
        binary, connectivity=8
    )
    del binary, _centroids

    regions = []
    min_area = (h * w) * 0.03  # Minimum 3% of image area

    for label_id in range(1, num_labels):  # Skip background (0)
        area = stats[label_id, cv2.CC_STAT_AREA]
        if area < min_area:
            continue

        x = int(stats[label_id, cv2.CC_STAT_LEFT])
        y = int(stats[label_id, cv2.CC_STAT_TOP])
        rw = int(stats[label_id, cv2.CC_STAT_WIDTH])
        rh = int(stats[label_id, cv2.CC_STAT_HEIGHT])

        # Extract region mask
        mask = labels[y : y + rh, x : x + rw] == label_id
        region_angle = angle[y : y + rh, x : x + rw][mask]
        region_mag = magnitude[y : y + rh, x : x + rw][mask]

        if len(region_angle) < 100:
            continue

        # Regional light direction
        region_direction = _weighted_circular_mean(region_angle, region_mag)

        # Circular deviation from global
        deviation = abs(_circular_difference(region_direction, global_direction))

        inconsistent = deviation > 80.0

        regions.append(
            {
                "x": x,
                "y": y,
                "width": rw,
                "height": rh,
                "area": int(area),
                "gradient_angle_mean": round(region_direction, 2),
                "deviation_from_global": round(deviation, 2),
                "inconsistent": inconsistent,
            }
        )

    inconsistent_count = sum(1 for r in regions if r["inconsistent"])
    total = len(regions)

    del labels

    if total < 3:
        return _neutral_result("Insufficient foreground components for shadow analysis")

    score = (
        min(inconsistent_count / max(total, 1) * 0.6, 1.0)
        if inconsistent_count > 0
        else 0.0
    )
    suspicious = inconsistent_count >= 2 and score > 0.4

    # Generate heatmap showing gradient directions. This is the last use of
    # angle and magnitude: the heatmap overwrites them in place.
    heatmap = _generate_shadow_heatmap(angle, magnitude, h, w)
    del angle, magnitude

    summary = f"Global light direction: {global_direction:.0f} degrees. "
    if inconsistent_count > 0:
        summary += (
            f"{inconsistent_count}/{total} regions show inconsistent "
            f"shadow direction (>80 degree deviation)"
        )
        if suspicious:
            summary += ". Pattern suggests possible composite"
    else:
        summary += f"All {total} foreground regions consistent"

    return {
        "heatmap_base64": heatmap,
        "global_light_direction": round(global_direction, 2),
        "regions": regions,
        "inconsistent_regions": inconsistent_count,
        "total_regions": total,
        "score": round(score, 4),
        "suspicious": suspicious,
        "summary": summary,
    }


def _weighted_circular_mean(angles: np.ndarray, weights: np.ndarray) -> float:
    """Compute magnitude-weighted circular mean of angles in degrees.

    Same arithmetic as sum(w * sin(radians(angles))) and the cosine twin,
    with w = weights / (sum(weights) + 1e-10), but with two scratch arrays
    instead of six. The inputs are not changed.
    """
    w = weights / (np.sum(weights) + 1e-10)
    term = np.radians(angles)
    np.sin(term, out=term)
    np.multiply(w, term, out=term)
    sin_mean = np.sum(term)
    np.radians(angles, out=term)
    np.cos(term, out=term)
    np.multiply(w, term, out=term)
    cos_mean = np.sum(term)
    del w, term
    return float(np.degrees(np.arctan2(sin_mean, cos_mean)))


def _circular_difference(a: float, b: float) -> float:
    """Compute smallest circular difference between two angles."""
    diff = (a - b + 180) % 360 - 180
    return diff


def _generate_shadow_heatmap(
    angle: np.ndarray, magnitude: np.ndarray, h: int, w: int
) -> str:
    """Visualise gradient direction as HSV heatmap.

    Overwrites angle and magnitude (float64, same shape) to save memory;
    the caller must not use them afterwards.
    """
    # Normalise angle to 0-180 for HSV hue: (angle + 180) / 360 * 179
    np.add(angle, 180, out=angle)
    np.divide(angle, 360, out=angle)
    np.multiply(angle, 179, out=angle)
    hue = angle.astype(np.uint8)
    sat = np.full_like(hue, 255)
    # clip(magnitude / (max + 1e-10) * 255, 0, 255)
    peak = np.max(magnitude) + 1e-10
    np.divide(magnitude, peak, out=magnitude)
    np.multiply(magnitude, 255, out=magnitude)
    np.clip(magnitude, 0, 255, out=magnitude)
    val = magnitude.astype(np.uint8)

    hsv = np.stack([hue, sat, val], axis=-1)
    del hue, sat, val
    bgr = cv2.cvtColor(hsv, cv2.COLOR_HSV2BGR)
    del hsv
    _, buf = cv2.imencode(".png", bgr)
    del bgr
    return base64.b64encode(buf).decode("utf-8")


def _neutral_result(summary: str) -> dict:
    return {
        "heatmap_base64": None,
        "global_light_direction": 0.0,
        "regions": [],
        "inconsistent_regions": 0,
        "total_regions": 0,
        "score": 0.0,
        "suspicious": False,
        "summary": summary,
    }
