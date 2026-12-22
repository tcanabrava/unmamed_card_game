#!/usr/bin/env python3
"""Mix local Stable Audio 3 Small SFX takes for the battle timeline.

See assets/battle/README.md for the model files and runner. The game ships
only the Vorbis mix. Re-running without arguments leaves the game untouched.
"""

import argparse
from pathlib import Path
import subprocess
import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfilt

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "target/battle-review"
SEEDS = {"rush": 115, "combo": 115, "miss": 115}
PROMPTS = {
    "heartbeat": "Human heartbeat heard through a stethoscope, a deep muffled lub dub, two short soft bass thumps then silence, natural intimate low frequency heart sounds",
    "stamp": "One loud heavy rubber stamp slamming onto a sheet of paper on a wooden desk, a sharp mechanical ka-chunk with a deep wooden thump",
    "flick": "One playing card being flicked very quickly across a table, sharp paper snap with a short airy swish",
    "guard": "A thick ring binder snapping shut, sturdy padded clack and papers flapping, single solid impact",
    "hit": "A single powerful boxing glove punch hitting a heavy padded bag with a sharp leather slap and a deep bass thud, cinematic fight impact",
    "tear": "A single quick rip of a small paper receipt, crisp paper tearing snap",
    "block": "A single short solid shield block with a crisp steel clang, deep impact against a heavy metal shield, short ringing tail",
    "coin": "A single gold coin bouncing on a hard surface, bright metallic clink clink with a short ringing decay",
    "grit": "One crisp mechanical click of a metal typewriter carriage then a short desk bell ding",
    "rush": "A single espresso cup being quickly set down with a bright porcelain clink against the ceramic coffee saucer, clear resonant note",
    "combo": "A small brass service bell struck once, bright high pitched clear resonant ringing ding with a shimmering tail",
    "miss": "Fast airy whoosh sound effect, air rushing by at high speed, soft whipping swish, no impact",
    "win": "Short triumphant brass fanfare, three staccato notes in a rising major chord played by orchestral trumpets, victory sting, clean studio recording",
    "loss": "A single comical muted trombone descending glissando, sad wah wah short failure sting, clean studio recording",
    "book": "A very heavy hardback book slamming shut with rustling pages and a deep punchy thump",
    "keys": "A metal keyring full of keys shaken once, short jingling and clattering",
    "tape": "A piece of sticky packing tape pulled off the roll quickly with a short loud ripping zip",
    "tray": "A silver metal serving tray being struck once, bright metallic clatter with a hollow low ringing tone",
    "clock": "Mechanical time clock punching one card with a sharp double clunk and spring click",
}

# Source in/out (ms), target level of the loudest 50 ms (dBFS).
# Keep throws clear of the impact and leave room for two contacts 150 ms apart.
EDITS = {
    "heartbeat": (102, 488, -21),
    "flick": (151, 302, -22),
    "stamp": (470, 795, -15),
    "guard": (366, 640, -17),
    "hit": (154, 410, -15),
    "tear": (163, 337, -18),
    "block": (0, 298, -18),
    "coin": (103, 332, -22),
    "grit": (30, 452, -20),
    "rush": (108, 236, -19),
    "combo": (0, 546, -23),
    "miss": (433, 868, -21),
    "win": (0, 2220, -20),
    "loss": (58, 2100, -20),
    "book": (549, 812, -19),
    "keys": (115, 339, -23),
    "tape": (469, 685, -23),
    "tray": (32, 342, -23),
    "clock": (70, 167, -21),
}


def generate(name, path, args):
    prompt = PROMPTS[name]
    if name not in ("win", "loss"):
        prompt += ", very close dry foley recording, isolated sound effect, quiet room"
    # Cache only successful renders. A CPU batch can take several minutes.
    temp = path.with_suffix(".part.wav")
    subprocess.run(
        [
            args.runner,
            "--models-dir",
            args.models,
            "--model",
            "small-sfx",
            "--encoding",
            "q8_0",
            "--t5-encoding",
            "q8_0",
            "--ae-encoding",
            "f16",
            "--threads",
            "6",
            "--duration",
            "2.4" if name in ("win", "loss") else "1.6",
            "--steps",
            "8",
            "--seed",
            str(SEEDS.get(name, 1867)),
            "--prompt",
            prompt,
            "--out",
            temp,
        ],
        check=True,
    )
    temp.replace(path)


def mix(name, path, out):
    rate, pcm = wavfile.read(path)
    start, end, db = EDITS[name]
    if (
        pcm.ndim != 2
        or pcm.shape[1] != 2
        or pcm.dtype != np.int16
        or len(pcm) * 1000 < end * rate
    ):
        raise ValueError(f"{path}: expected a full stereo PCM16 take")
    # Remove subsonic rumble and soften paper hiss before matching levels.
    edges = [65, 900] if name == "heartbeat" else [48, 14500]
    band = butter(2, edges, fs=rate, btype="bandpass", output="sos")
    source = sosfilt(band, pcm / 32768.0, axis=0)

    def cut(a, b, fade):
        x = source[round(a * rate / 1000) : round(b * rate / 1000)].copy()
        n = rate // 1000
        x[:n] *= np.linspace(0, 1, n)[:, None]
        n *= fade
        x[-n:] *= np.linspace(1, 0, n)[:, None]
        return x

    x = cut(start, end, min(55, (end - start) // 5))
    if name == "heartbeat":
        # Round off the bass onset and bring the softer second beat forward.
        x[: rate // 80] *= np.linspace(0, 1, rate // 80)[:, None]
        x[rate // 6 :] *= 1.35
    if name == "clock":
        x = np.concatenate((x, cut(922, 1040, 24)))
    if name == "rush":
        x = np.concatenate((x * 1.8, cut(1005, 1210, 32)))
    if name == "combo":
        # Let the strike cut through before the bright bell.
        x = np.pad(x, ((rate // 20, 0), (0, 0)))
    if name == "book":
        # Bring the quieter rustling pages forward before the cover slams.
        x[: rate // 10] *= np.linspace(12, 1, rate // 10)[:, None]
    window = rate // 20
    power = np.cumsum(np.mean(x * x, axis=1))
    level = np.sqrt(np.max(power[window:] - power[:-window]) / window)
    if level < 1e-5:
        raise ValueError(f"{name}: silent edit, check the source timing")
    x *= 10 ** (db / 20) / level
    x = 0.79 * np.tanh(x / 0.79)
    tempo = ["-af", "atempo=1.48"] if name in ("win", "loss") else []
    subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-y",
            "-f",
            "f32le",
            "-ar",
            str(rate),
            "-ac",
            "2",
            "-i",
            "-",
            *tempo,
            "-c:a",
            "libvorbis",
            "-q:a",
            "6",
            out / f"{name}.ogg",
        ],
        input=x.astype("<f4").tobytes(),
        check=True,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--runner", type=Path, default=WORK / "sa3-build/bin/sa3-generate"
    )
    parser.add_argument("--models", type=Path, default=WORK / "sa3-models")
    parser.add_argument("--takes", type=Path, default=WORK / "foley")
    parser.add_argument(
        "--render", action="store_true", help="generate missing WAVs locally"
    )
    parser.add_argument("--out", type=Path, default=WORK / "mix")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    args.takes.mkdir(parents=True, exist_ok=True)
    for name in EDITS:
        path = args.takes / f"{name}-{SEEDS.get(name, 1867)}.wav"
        if not path.exists():
            if not args.render:
                parser.error(f"{path} missing. Set up sa3.cpp and use --render.")
            generate(name, path, args)
        mix(name, path, args.out)


if __name__ == "__main__":
    main()
