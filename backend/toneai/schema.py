"""Builds the JSON schema Claude has to fill in, fresh for every request.

The trick: the user's own controls become required properties, and switch
positions become enums. Claude then can't skip a knob, invent one your amp
doesn't have, or pick a switch position that doesn't exist.

Structured outputs don't support `minimum`/`maximum`, so knob ranges go in
the description and validate.py clamps anything out of range.
"""

from .models import Control, GearProfile, MatchRequest


def _obj(properties: dict, description: str = "") -> dict:
    schema = {
        "type": "object",
        "properties": properties,
        "required": list(properties),
        "additionalProperties": False,
    }
    if description:
        schema["description"] = description
    return schema


def _str(description: str) -> dict:
    return {"type": "string", "description": description}


def _str_list(description: str) -> dict:
    return {"type": "array", "items": {"type": "string"}, "description": description}


def _setting(c: Control) -> dict:
    if c.kind == "switch":
        value = {"type": "string", "enum": c.options, "description": f"Position for '{c.label}'"}
    else:
        value = {
            "type": "number",
            "description": f"'{c.label}' from {c.min:g} to {c.max:g}, in steps of 0.5",
        }
    return _obj({"value": value, "reason": _str("One short sentence on why")})


def _gear(profile: GearProfile, what: str) -> dict:
    return _obj(
        {c.id: _setting(c) for c in profile.controls},
        f"A setting for every control on the player's {what}",
    )


PEDAL = _obj(
    {
        "category": _str("Effect type, e.g. Overdrive, Fuzz, Compressor, Delay, Reverb"),
        "necessity": {
            "type": "string",
            "enum": ["required", "recommended", "optional"],
            "description": "How much this pedal matters on THIS player's rig",
        },
        "purpose": _str("What it adds to this tone, one sentence"),
        "original_pedal": _str("Pedal used on the recording, or 'not well documented'"),
        "suggested_pedals": _str_list("2-3 widely available pedals that do the job, cheapest first"),
        "use_owned": _str("Exact name of one of the player's own pedals that does this job, or empty string"),
        "amp_can_cover": {
            "type": "boolean",
            "description": "True if the player's amp can already produce this effect",
        },
        "settings": {
            "type": "array",
            "description": "Settings using the knob names of the first suggested pedal",
            "items": _obj(
                {
                    "name": _str("Knob or switch name"),
                    "setting": _str("Clock position like '1 o'clock', or a switch state"),
                }
            ),
        },
    }
)


def build_output_schema(req: MatchRequest) -> dict:
    return _obj(
        {
            "tone_summary": _str("One or two sentences describing the target tone"),
            "original_rig": _obj(
                {
                    "guitar": _str("Guitar and pickup used on the recording"),
                    "amp": _str("Amp used on the recording"),
                    "pedals": _str_list("Pedals used on the recording"),
                    "notes": _str("Anything else that shapes the sound: tuning, recording tricks"),
                }
            ),
            "confidence": {"type": "string", "enum": ["high", "medium", "low"]},
            "guitar_settings": _gear(req.guitar, "guitar"),
            "amp_settings": _gear(req.amp, "amp"),
            "pedals": {
                "type": "array",
                "description": "Pedals in signal-chain order, guitar first, amp last. Empty if none are needed.",
                "items": PEDAL,
            },
            "playing_tips": _str_list("2-4 short tips on playing technique for this tone"),
            "caveats": _str("What this rig can't fully reproduce, one or two sentences"),
        }
    )
