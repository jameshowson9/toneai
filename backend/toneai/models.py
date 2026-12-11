"""Data shapes shared by the API, the prompt builder and the validator.

These mirror the structs in app/src/model.rs. If you change one side,
change the other.
"""

from typing import Literal

from pydantic import BaseModel, Field, field_validator, model_validator

ControlKind = Literal["knob", "switch"]
Necessity = Literal["required", "recommended", "optional"]
Confidence = Literal["high", "medium", "low"]


# ---------- gear ----------

class Control(BaseModel):
    """One physical control on a guitar or amp: a knob or a switch."""

    id: str = ""  # the server derives this from the label, see gear.normalize_profile
    label: str = Field(min_length=1, max_length=40)
    kind: ControlKind = "knob"
    min: float = 0
    max: float = 10
    options: list[str] = []  # switch positions; ignored for knobs

    @model_validator(mode="after")
    def check_shape(self):
        if self.kind == "knob" and self.max <= self.min:
            raise ValueError(f"'{self.label}': max must be greater than min")
        if self.kind == "switch":
            self.options = [o.strip() for o in self.options if o.strip()]
            if len(self.options) < 2:
                raise ValueError(f"'{self.label}': a switch needs at least two positions")
            if len(set(self.options)) != len(self.options):
                raise ValueError(f"'{self.label}': switch positions must be different")
        return self


class GearProfile(BaseModel):
    """A guitar or amp: a layout name, the user's actual model and its controls."""

    id: str = "custom"
    name: str = Field(min_length=1, max_length=80)  # layout, e.g. "Strat-style (SSS)"
    model: str = Field(default="", max_length=80)  # what they own, e.g. "Squier Affinity Strat"
    controls: list[Control] = Field(min_length=1, max_length=20)


# ---------- request ----------

class SongQuery(BaseModel):
    title: str = Field(min_length=1, max_length=120)
    artist: str = Field(default="", max_length=120)
    part: str = Field(default="", max_length=120)  # "main riff", "solo", "verse chords"...


class MatchRequest(BaseModel):
    song: SongQuery
    guitar: GearProfile
    amp: GearProfile
    owned_pedals: list[str] = Field(default=[], max_length=20)

    @field_validator("owned_pedals")
    @classmethod
    def clean_pedals(cls, v: list[str]) -> list[str]:
        return [p.strip()[:80] for p in v if p.strip()]


# ---------- response ----------

class SettingOut(BaseModel):
    control_id: str
    label: str
    kind: ControlKind
    value: float | None = None  # knobs
    option: str | None = None  # switches
    min: float = 0
    max: float = 10
    reason: str = ""


class PedalKnob(BaseModel):
    name: str
    setting: str


class PedalOut(BaseModel):
    position: int  # 1 = first after the guitar
    category: str
    necessity: Necessity
    purpose: str
    original_pedal: str
    suggested_pedals: list[str]
    use_owned: str | None = None  # one of the user's own pedals that does the job
    amp_can_cover: bool = False
    settings: list[PedalKnob]


class OriginalRig(BaseModel):
    guitar: str
    amp: str
    pedals: list[str]
    notes: str


class MatchResponse(BaseModel):
    song: SongQuery
    tone_summary: str
    original_rig: OriginalRig
    confidence: Confidence
    guitar_settings: list[SettingOut]
    amp_settings: list[SettingOut]
    pedals: list[PedalOut]
    playing_tips: list[str]
    caveats: str
    warnings: list[str] = []  # fixes the server made to the model's answer
    model: str  # which Claude model answered, or "mock"
