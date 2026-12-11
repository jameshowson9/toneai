import os
import sys
from pathlib import Path

# Tests never call the real API.
os.environ["TONE_MOCK"] = "1"
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
