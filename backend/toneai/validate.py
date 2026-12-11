"""Turns Claude's raw answer into a MatchResponse the app can trust.

Structured outputs already stop Claude from inventing controls or switch
positions. This layer catches what the schema can't express, mainly knob
values outside the range, and records every fix in `warnings` so you can
see how often it happens.
"""

from .models import (
    GearProfile,
    MatchRequest,
    MatchResponse,
    OriginalRig,
    PedalKnob,
    PedalOut,
    SettingOut,
)

MAX_PEDALS = 8
NECESSITIES = ("required", "recommended", "optional")


def _settings(profile: GearProfile, raw: dict, what: str, warnings: list[str]) -> list[SettingOut]:
    raw = raw if isinstance(raw, dict) else {}
    out: list[SettingOut] = []

    for c in profile.controls:
        item = raw.get(c.id)
        if not isinstance(item, dict) or "value" not in item:
            warnings.append(f"No setting came back for the {what}'s '{c.label}'.")
            continue
        reason = str(item.get("reason", "")).strip()
        value = item["value"]

        if c.kind == "switch":
            match = next((o for o in c.options if o.lower() == str(value).strip().lower()), None)
            if match is None:
                warnings.append(f"Dropped an invalid position '{value}' for the {what}'s '{c.label}'.")
                continue
            out.append(SettingOut(control_id=c.id, label=c.label, kind="switch",
                                  option=match, min=c.min, max=c.max, reason=reason))
        else:
            try:
                v = float(value)
            except (TypeError, ValueError):
                warnings.append(f"Dropped a non-number '{value}' for the {what}'s '{c.label}'.")
                continue
            clamped = min(max(v, c.min), c.max)
            if clamped != v:
                warnings.append(f"Moved the {what}'s '{c.label}' from {v:g} into its range ({clamped:g}).")
            out.append(SettingOut(control_id=c.id, label=c.label, kind="knob",
                                  value=round(clamped * 2) / 2, min=c.min, max=c.max, reason=reason))

    for extra in set(raw) - {c.id for c in profile.controls}:
        warnings.append(f"Ignored a setting for '{extra}', which isn't on the {what}.")
    return out


def _pedals(raw: list, owned: list[str], warnings: list[str]) -> list[PedalOut]:
    raw = raw if isinstance(raw, list) else []
    if len(raw) > MAX_PEDALS:
        warnings.append(f"Kept the first {MAX_PEDALS} of {len(raw)} pedals.")
    out: list[PedalOut] = []

    for item in raw[:MAX_PEDALS]:
        if not isinstance(item, dict):
            continue
        necessity = str(item.get("necessity", "optional")).lower()
        if necessity not in NECESSITIES:
            necessity = "optional"

        use_owned = str(item.get("use_owned") or "").strip()
        if use_owned:
            match = next((p for p in owned if p.lower() == use_owned.lower()), None)
            if match is None:
                warnings.append(f"Ignored '{use_owned}': it isn't one of your pedals.")
            use_owned = match or ""

        settings = [
            PedalKnob(name=str(s.get("name", "")), setting=str(s.get("setting", "")))
            for s in item.get("settings", [])
            if isinstance(s, dict) and s.get("name")
        ]
        out.append(PedalOut(
            position=len(out) + 1,
            category=str(item.get("category", "Effect")),
            necessity=necessity,
            purpose=str(item.get("purpose", "")),
            original_pedal=str(item.get("original_pedal", "")),
            suggested_pedals=[str(p) for p in item.get("suggested_pedals", [])][:4],
            use_owned=use_owned or None,
            amp_can_cover=bool(item.get("amp_can_cover", False)),
            settings=settings,
        ))
    return out


def build_response(req: MatchRequest, raw: dict, model: str) -> MatchResponse:
    warnings: list[str] = []
    rig = raw.get("original_rig") or {}
    confidence = raw.get("confidence", "low")
    if confidence not in ("high", "medium", "low"):
        confidence = "low"

    return MatchResponse(
        song=req.song,
        tone_summary=str(raw.get("tone_summary", "")),
        original_rig=OriginalRig(
            guitar=str(rig.get("guitar", "")),
            amp=str(rig.get("amp", "")),
            pedals=[str(p) for p in rig.get("pedals", [])],
            notes=str(rig.get("notes", "")),
        ),
        confidence=confidence,
        guitar_settings=_settings(req.guitar, raw.get("guitar_settings"), "guitar", warnings),
        amp_settings=_settings(req.amp, raw.get("amp_settings"), "amp", warnings),
        pedals=_pedals(raw.get("pedals"), req.owned_pedals, warnings),
        playing_tips=[str(t) for t in raw.get("playing_tips", [])],
        caveats=str(raw.get("caveats", "")),
        warnings=warnings,
        model=model,
    )
