"""Gear presets and clean-up of the gear the user sends."""

import json
import re
from functools import lru_cache
from pathlib import Path

from .models import GearProfile

DATA_DIR = Path(__file__).parent / "data"


@lru_cache
def guitar_presets() -> list[GearProfile]:
    return _load("guitars.json")


@lru_cache
def amp_presets() -> list[GearProfile]:
    return _load("amps.json")


def _load(name: str) -> list[GearProfile]:
    raw = json.loads((DATA_DIR / name).read_text(encoding="utf-8"))
    return [normalize_profile(GearProfile.model_validate(p)) for p in raw]


def slug(text: str) -> str:
    s = re.sub(r"[^a-z0-9]+", "_", text.lower()).strip("_")
    if not s or s[0].isdigit():
        s = "c_" + s
    return s[:40]


def normalize_profile(profile: GearProfile) -> GearProfile:
    """Give every control a clean, unique id taken from its label.

    The ids become property names in the JSON schema Claude must fill in,
    so they need to be predictable and unique within one piece of gear.
    """
    p = profile.model_copy(deep=True)
    seen: dict[str, int] = {}
    for c in p.controls:
        base = slug(c.label)
        n = seen.get(base, 0) + 1
        seen[base] = n
        c.id = base if n == 1 else f"{base}_{n}"
    return p
