# voice-rvc

Bell's trained voices. Chatbot text → base TTS → **RVC v2** (your trained model) → body shift + sound design → speakers / wav.
No GUI, no WebUI. Bell (the Tabby app + robot) uses it automatically when a trained voice is picked.

```
voice-rvc/
├── voices/                 <- ONE FOLDER PER VOICE (add yours here)
│   └── prime/
│       ├── model.pth       your RVC weights          (git-ignored)
│       ├── model.index     your feature index        (git-ignored)
│       └── voice.json      tuned settings for this voice
├── config.py               global defaults (voice.json overrides them per voice)
├── server.py               HTTP service on :8180 (Bell starts it for you)
├── speak.py                CLI: speak / save one line
├── tune.py                 auto-tune a new voice -> writes its voice.json
├── audition.py             compare base voices / pitches with measurements
└── rvc_voice/              the library
    ├── tts_base.py         Kokoro (Bell's local server) / edge-tts / Piper
    ├── rvc_engine.py       RVC wrapper: one GPU engine, hot-swaps voices, caches the index
    ├── fx.py               body shift + presets: clean, commander, prime, robot
    ├── voices.py           voice folder loading / voice.json
    └── pipeline.py         VoicePipeline (one voice) + VoiceBank (all voices)
```

## How the Prime voice works

1. **Base TTS**: Kokoro `am_onyx` at 0.86 speed (offline, already part of Bell). Measured: steadiest pitch of all
   base voices tested, fewest RVC cracks. edge-tts voices gave 2-4x more octave flips.
2. **RVC at +4 semitones** (~105 Hz): where *your* model is cleanest (found by `tune.py`). Forcing an RVC
   model far below its trained range makes it crack, so depth doesn't come from here.
3. **Body shift -4 st**: lowers pitch **and formants** after RVC (Rubber Band). Lower formants = a physically
   bigger speaker. Lands around 85 Hz.
4. **`prime` FX**: sub-octave "engine" layer, two metal-chassis comb resonances, light grit, chest EQ,
   presence boost, subtle chorus width, compression, wide hall. Pauses between sentences (0.32 s).

Speed (RTX 4050): first audio ~1.5 s, then faster than real time (~0.5x). GPU memory ~0.7 GB.

## Add a new voice (after training)

```powershell
mkdir voices\myvoice
copy <trained>.pth   voices\myvoice\
copy added_*.index   voices\myvoice\      # the "added_" one, not "trained_"
.\.venv\Scripts\python tune.py myvoice      # finds its best pitch, writes voice.json
.\.venv\Scripts\python speak.py "Testing." --voice myvoice
```

It then appears in Bell's tray menu: right click Bell -> Voice -> "<label> - trained voice".
Edit `voices/myvoice/voice.json` to taste (the server reloads it automatically):

```json
{
  "label": "My Voice",
  "description": "what it is",
  "tts_engine": "kokoro",        "kokoro_voice": "am_onyx",   "kokoro_speed": 0.9,
  "pitch_shift": 4,              "body_shift": -3,            "fx_preset": "commander",
  "index_rate": 0.75,            "protect": 0.5,              "rms_mix_rate": 0.75,
  "sentence_gap": 0.25
}
```

Any setting from `config.py` can go in voice.json (lowercase).

## Setup (once, already done on this PC)

```powershell
cd C:\code\bell\voice-rvc
uv venv --python 3.10 .venv
uv pip install --python .venv\Scripts\python.exe torch==2.3.1 torchaudio==2.3.1 --index-url https://download.pytorch.org/whl/cu121
uv pip install --python .venv\Scripts\python.exe -r requirements.txt
```

First run downloads RVC's helper models (HuBERT, RMVPE).

## Use

```powershell
.\.venv\Scripts\python speak.py "Testing one two three."
.\.venv\Scripts\python speak.py "Testing." --voice prime --pitch 3 --out test.wav
.\.venv\Scripts\python speak.py --list

.\.venv\Scripts\python server.py
curl -X POST localhost:8180/tts   -d "{\"text\":\"Hello\",\"voice\":\"prime\"}" -o out.wav
curl -X POST localhost:8180/speak -d "{\"text\":\"Hello\"}"
curl localhost:8180/voices
```

From Python:

```python
from rvc_voice import VoiceBank
bank = VoiceBank()                  # default voice = config.VOICE
bank.get("prime").speak(reply_text)
wav = bank.get().synth_wav(reply_text)
```

## In Bell

- Picking a trained voice (tray menu, or pref `voice_name = "rvc:<folder>"`) makes Bell start
  `server.py` (log: `server.log`). Until it's warm, and whenever it's down, Bell speaks with Kokoro.
- Personality **Prime** (app -> Personality) = noble robot-mentor lines + AI chat style.
- Override the folder location with env `BELL_RVC_DIR`.

## Notes

- GPU is shared with Ollama (7B ≈ 4.2 GB) and whisper: total ≈ 5.7 / 6 GB. If it runs out,
  set `DEVICE = "cpu"` in config.py (slower, ~1-3 s per sentence).
- `F0_METHOD`: use `rmvpe`. `harvest` crashes inside rvc-python when called this way.
- Only use voice models you have the right to use (your own voice, or voices whose owner consented).
