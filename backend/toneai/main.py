"""ToneAI backend.

Run from the backend folder:
    python -m uvicorn toneai.main:app --reload
"""

import hashlib
from collections import OrderedDict

from dotenv import load_dotenv

load_dotenv()  # read backend/.env before anything looks at the environment

from fastapi import FastAPI, HTTPException  # noqa: E402

from .gear import amp_presets, guitar_presets, normalize_profile  # noqa: E402
from .llm import ToneEngine, ToneEngineError  # noqa: E402
from .models import GearProfile, MatchRequest, MatchResponse  # noqa: E402
from .validate import build_response  # noqa: E402

app = FastAPI(title="ToneAI", version="0.1.0")
engine = ToneEngine()

# Same song + same gear = same answer, so don't pay for it twice.
_cache: OrderedDict[str, MatchResponse] = OrderedDict()
CACHE_SIZE = 256


@app.get("/health")
def health() -> dict:
    return {"ok": True, "model": engine.model}


@app.get("/gear/guitars")
def guitars() -> list[GearProfile]:
    return guitar_presets()


@app.get("/gear/amps")
def amps() -> list[GearProfile]:
    return amp_presets()


@app.post("/match")
def match(req: MatchRequest) -> MatchResponse:
    req = req.model_copy(update={
        "guitar": normalize_profile(req.guitar),
        "amp": normalize_profile(req.amp),
    })

    key = hashlib.sha256(req.model_dump_json().encode()).hexdigest()
    if key in _cache:
        _cache.move_to_end(key)
        return _cache[key]

    try:
        raw = engine.match(req)
    except ToneEngineError as e:
        raise HTTPException(status_code=e.status, detail=str(e)) from e

    result = build_response(req, raw, engine.model)
    _cache[key] = result
    if len(_cache) > CACHE_SIZE:
        _cache.popitem(last=False)
    return result
