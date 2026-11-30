# SPDX-License-Identifier: AGPL-3.0-or-later

"""
Jura Trace Sidecar — Configuration.

Uses pydantic-settings to load from environment variables with sensible defaults.
"""

from pydantic_settings import BaseSettings


class Settings(BaseSettings):
    sidecar_port: int = 8200
    sidecar_log_level: str = "INFO"
    ela_quality: int = 90
    # 200 MB — matches the Rust importer's MAX_IMPORT_FILE_SIZE_BYTES so any
    # file the desktop accepts also reaches the sidecar. The previous 20 MB
    # cap silently rejected typical 42 MP DSLR JPEGs (Sony A7R-series _DSC*),
    # which the Rust layer then counted as a sidecar-detector failure; the
    # user saw "Insufficient signal — only 2 of 13 detectors ran" (EXIF +
    # C2PA in Rust only) on a clean image.
    max_image_size: int = 200_000_000  # 200 MB
    # Shared-secret API key for sidecar authentication.
    # Set JURA_SIDECAR_KEY in the environment. If empty (default), every
    # /forensics request is refused with 503; see verify_api_key in main.py.
    sidecar_key: str = ""

    model_config = {"env_prefix": "JURA_"}


settings = Settings()
