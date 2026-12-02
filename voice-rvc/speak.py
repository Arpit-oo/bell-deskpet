"""Command line: speak or save one line.

    python speak.py "Hello there."
    python speak.py "Hello there." --voice prime --out hello.wav
    python speak.py "Hello there." --pitch 2
    python speak.py --list
"""

import argparse
import sys
import time

from rvc_voice import VoiceBank, voices


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("text", nargs="?", help="text to speak (default: read stdin)")
    ap.add_argument("--voice", help="folder name in voices/ (default: config.VOICE)")
    ap.add_argument("--out", help="write wav here instead of playing")
    ap.add_argument("--pitch", type=int, help="override the voice's PITCH_SHIFT (semitones)")
    ap.add_argument("--list", action="store_true", help="list voices and exit")
    a = ap.parse_args()

    if a.list:
        for n in voices.list_voices():
            print(f"{n:16s} {voices.read_json(n).get('description', '')}")
        return

    text = a.text if a.text is not None else sys.stdin.read()
    t = time.time()
    bank = VoiceBank(a.voice)
    pipe = bank.get()
    print(f"voice {bank.default} on {bank.rvc.device}, loaded in {time.time() - t:.1f}s", file=sys.stderr)

    t = time.time()
    if a.out:
        with open(a.out, "wb") as f:
            f.write(pipe.synth_wav(text, a.pitch))
        print(f"wrote {a.out} in {time.time() - t:.1f}s", file=sys.stderr)
    else:
        pipe.speak(text, a.pitch)


if __name__ == "__main__":
    main()
