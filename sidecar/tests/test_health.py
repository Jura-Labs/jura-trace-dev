# SPDX-License-Identifier: AGPL-3.0-or-later

"""Tests for the health endpoint."""

import pytest
from httpx import ASGITransport, AsyncClient

from main import app


@pytest.mark.asyncio
async def test_health_returns_200():
    """Health endpoint should return 200 OK."""
    transport = ASGITransport(app=app)
    async with AsyncClient(transport=transport, base_url="http://test") as client:
        response = await client.get("/health")
    assert response.status_code == 200


@pytest.mark.asyncio
async def test_health_response_structure():
    """Health response should have required fields."""
    transport = ASGITransport(app=app)
    async with AsyncClient(transport=transport, base_url="http://test") as client:
        response = await client.get("/health")
    data = response.json()
    assert data["status"] == "ok"
    # Version is sourced from main.py's FastAPI(version=...) — keep this
    # assertion structural so it doesn't break on every release bump.
    assert isinstance(data["version"], str) and data["version"]
    assert data["version"] == app.version
    assert data["service"] == "jura-trace-sidecar"
    assert "capabilities" in data
    assert data["capabilities"]["ela"] is True
    assert data["capabilities"]["deepfake"] is True


@pytest.mark.asyncio
@pytest.mark.parametrize("present", [True, False])
async def test_health_watermark_follows_the_trustmark_weights(monkeypatch, present):
    """The watermark capability is true exactly when the TrustMark Q weights are installed."""
    from app.services.trustmark import codec

    monkeypatch.setattr(codec, "models_present", lambda directory=None: present)
    transport = ASGITransport(app=app)
    async with AsyncClient(transport=transport, base_url="http://test") as client:
        response = await client.get("/health")
    assert response.json()["capabilities"]["watermark"] is present
