import json
from pathlib import Path

from fastapi.testclient import TestClient

from toneai.gear import amp_presets, guitar_presets, normalize_profile
from toneai.main import app
from toneai.models import Control, GearProfile, MatchRequest, SongQuery
from toneai.prompt import build_user_message
from toneai.schema import build_output_schema
from toneai.validate import build_response

client = TestClient(app)


def make_request(**overrides) -> MatchRequest:
    data = dict(
        song=SongQuery(title="Sunshine of Your Love", artist="Cream", part="main riff"),
        guitar=normalize_profile(guitar_presets()[0]),
        amp=normalize_profile(amp_presets()[2]),
        owned_pedals=["Boss DS-1"],
    )
    data.update(overrides)
    return MatchRequest(**data)


# ---------- gear ----------

def test_presets_load_and_have_unique_ids():
    for profile in guitar_presets() + amp_presets():
        ids = [c.id for c in profile.controls]
        assert len(ids) == len(set(ids)), profile.name


def test_duplicate_labels_get_unique_ids():
    p = normalize_profile(GearProfile(name="x", controls=[Control(label="Volume"), Control(label="Volume")]))
    assert [c.id for c in p.controls] == ["volume", "volume_2"]


def test_switch_needs_two_positions():
    try:
        Control(label="Channel", kind="switch", options=["Clean"])
    except ValueError:
        return
    raise AssertionError("expected a validation error")


# ---------- schema ----------

def _walk(node):
    if isinstance(node, dict):
        yield node
        for v in node.values():
            yield from _walk(v)
    elif isinstance(node, list):
        for v in node:
            yield from _walk(v)


def test_schema_follows_structured_output_rules():
    schema = build_output_schema(make_request())
    for node in _walk(schema):
        if node.get("type") == "object":
            assert node["additionalProperties"] is False
            assert set(node["required"]) == set(node["properties"])
        assert "minimum" not in node and "maximum" not in node


def test_schema_lists_exactly_the_users_controls():
    req = make_request()
    schema = build_output_schema(req)
    amp_props = schema["properties"]["amp_settings"]["properties"]
    assert list(amp_props) == [c.id for c in req.amp.controls]
    channel = amp_props["channel"]["properties"]["value"]
    assert channel["enum"] == ["Clean", "Drive"]


def test_prompt_mentions_gear_and_owned_pedals():
    msg = build_user_message(make_request())
    assert "Sunshine of Your Love" in msg and "Boss DS-1" in msg and "pickup_selector" in msg


# ---------- validation ----------

def test_validation_clamps_and_drops_bad_values():
    req = make_request()
    raw = {
        "tone_summary": "x", "original_rig": {}, "confidence": "high",
        "guitar_settings": {
            "pickup_selector": {"value": "neck", "reason": "case-insensitive match"},
            "volume": {"value": 14, "reason": "too high"},
            "tone_1_neck": {"value": "loud", "reason": "not a number"},
            "whammy": {"value": 5, "reason": "doesn't exist"},
        },
        "amp_settings": {},
        "pedals": [{"category": "Fuzz", "necessity": "essential", "use_owned": "Big Muff"}],
    }
    res = build_response(req, raw, "test")
    by_id = {s.control_id: s for s in res.guitar_settings}
    assert by_id["pickup_selector"].option == "Neck"
    assert by_id["volume"].value == 10
    assert "tone_1_neck" not in by_id
    assert res.pedals[0].necessity == "optional"  # unknown values fall back to optional
    assert res.pedals[0].use_owned is None  # Big Muff isn't one of their pedals
    text = " ".join(res.warnings)
    assert "whammy" in text and "into its range" in text and "Big Muff" in text


# ---------- API ----------

def test_gear_endpoints():
    assert len(client.get("/gear/guitars").json()) >= 5
    assert len(client.get("/gear/amps").json()) >= 5


def test_match_end_to_end_in_mock_mode(tmp_path):
    req = make_request()
    r = client.post("/match", json=json.loads(req.model_dump_json()))
    assert r.status_code == 200, r.text
    body = r.json()
    assert body["model"] == "mock"
    assert len(body["guitar_settings"]) == len(req.guitar.controls)
    assert len(body["amp_settings"]) == len(req.amp.controls)
    assert body["pedals"][0]["use_owned"] == "Boss DS-1"
    assert body["warnings"] == []
    # Save a sample for the Rust app's deserialisation test.
    sample = Path(__file__).resolve().parents[2] / "app" / "tests" / "sample_response.json"
    sample.parent.mkdir(parents=True, exist_ok=True)
    sample.write_text(json.dumps(body, indent=2))


def test_match_rejects_bad_gear():
    bad = {"song": {"title": "x"}, "guitar": {"name": "g", "controls": []},
           "amp": {"name": "a", "controls": [{"label": "Gain"}]}}
    assert client.post("/match", json=bad).status_code == 422

