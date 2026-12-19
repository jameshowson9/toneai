Server:

cd toneai/backend
python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
python3 -m uvicorn toneai.main:app --reload

client:
cd tonematch/app
cargo run --release