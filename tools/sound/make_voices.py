"""Has the lines in assets/data/voices.ron and announcers.ron spoken by ElevenLabs, and
makes the units sound as if they came over a radio.

    python3 -m venv venv && venv/bin/pip install numpy
    venv/bin/python tools/sound/make_voices.py [--dry] [--all]

It needs ffmpeg, a key for the ElevenLabs API in $ELEVENLABS_API_KEY or in the file
~/.config/elevenlabs.key, and in that account the voices in voices.json, by their names.
Each was designed there from the description beside it. Lines cost credits, about one for
each letter, so every take is kept in $VOICE_CACHE and only new lines are spoken; --dry
says how many those are, --all makes the files of the old ones anew too. For another take of a line delete its file there. Lines that are
not in the script any more lose their files in assets/voices."""
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
import zlib
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
CACHE = Path(os.environ.get("VOICE_CACHE", ROOT / "target/scratch/voice/takes"))
OUT = ROOT / "assets/voices"
VOICES = json.loads(Path(__file__).with_name("voices.json").read_text())
MODEL = "eleven_v4"
RATE = 24000
# How a line is spoken, where the voice wouldn't know by itself.
MOOD = {"attack": "[shouting] ", "hurt": "[shouting] ", "trouble": "[shouting] ", "flee": "[screaming] ", "lost": "[screaming] "}


def script():
    """{(voice, occasion, text)}: all there is to say"""
    units, shared = {}, {}
    for name in ("voices", "announcers"):
        text = re.sub(r"^\s*//.*$", "", (ROOT / f"assets/data/{name}.ron").read_text(), flags=re.M)
        for who, body in re.findall(r'^    "([\w/]+)": \((.*?)\),\n(?=\s*(?:"|\}|$))', text, re.S | re.M):
            lists = {k: json.loads(f"[{v}]") for k, v in re.findall(r'(\w+): \[((?:"[^"]*"(?:,\s*)?)*)\]', body)}
            voice = re.search(r'voice: "([\w-]+)"', body)
            if voice:
                units[who] = voice[1], lists
            else:
                shared[who] = lists
    out = {}
    for voice, lists in units.values():
        for says in [lists] + [shared[a] for a in lists.pop("also", [])]:
            for occasion, lines in says.items():
                out.update(((voice, occasion, text), None) for text in lines)
    return list(out)


def slug(occasion, text):
    """The file's name, as in src/voices.rs."""
    return f"{occasion}-{'_'.join(re.findall('[a-z0-9]+', text.lower()))}"


def ask(path, body=None):
    key = os.environ.get("ELEVENLABS_API_KEY") or Path("~/.config/elevenlabs.key").expanduser().read_text().strip()
    r = urllib.request.Request("https://api.elevenlabs.io" + path, data=body and json.dumps(body).encode(), headers={"xi-api-key": key, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=180) as a:
            return a.read()
    except urllib.error.HTTPError as e:
        sys.exit(f"ElevenLabs: {e.code} {e.read()[:300]}")


def speak(ids, line):
    voice, occasion, text = line
    mood = MOOD.get(occasion, "") if VOICES[voice]["radio"] else ""
    take = CACHE / voice / f"{slug(occasion, text)}.mp3"
    sound = ask(f"/v1/text-to-speech/{ids[VOICES[voice]['name']]}?output_format=mp3_44100_128", {"text": mood + text, "model_id": MODEL, "language_code": "en"})
    take.parent.mkdir(parents=True, exist_ok=True)
    take.write_bytes(sound)


def band(x, low, high, soft=0.25):
    """Only what lies between two frequencies. Silence around it, as this filter wraps round."""
    pad = RATE // 4
    f = np.fft.rfftfreq(len(x) + 2 * pad, 1 / RATE)
    f[0] = 1e-3
    gain = 1 / (1 + (low / f) ** (2 / soft)) if low else np.ones_like(f)
    gain = gain / (1 + (f / high) ** (2 / soft)) if high else gain
    return np.fft.irfft(np.fft.rfft(np.pad(x, pad)) * np.sqrt(gain), len(x) + 2 * pad)[pad:-pad]


def squash(x, much):
    return np.tanh(x * much) / np.tanh(much)


def level(x, to=0.12):
    """As loud as all the others while it speaks."""
    n = RATE // 50
    parts = np.sqrt(np.mean(x[: len(x) // n * n].reshape(-1, n) ** 2, axis=1))
    said = parts[parts > parts.max() * 0.15]
    return x * to / np.sqrt(np.mean(said**2))


def crackle(rng, long=0.2):
    """What a radio makes when somebody is about to speak: the button, static that
    breaks up, and sparks in it."""
    t = np.arange(int(long * RATE)) / RATE
    noise = rng.normal(size=len(t))
    # It comes and goes in steps, as the receiver finds the voice.
    steps = np.repeat(rng.choice([0.15, 0.5, 1.0], int(long / 0.014) + 1), int(0.014 * RATE) + 1)[: len(t)]
    sparks = np.where(rng.random(len(t)) < 0.006, rng.normal(size=len(t)) * 9, 0)
    y = band(noise * steps + sparks, 600, 4200)
    y *= np.minimum(1, t / 0.004) * np.clip((long - t) / 0.05, 0.12, 1)
    y += band(noise * np.exp(-(((t - 0.008) / 0.004) ** 2)), 400, 2600) * 3
    return y * 0.055 / np.sqrt(np.mean(y**2))


def trim(x):
    """Without the silence before and after."""
    loud = np.sqrt(np.convolve(x**2, np.ones(480) / 480, "same"))
    at = np.flatnonzero(loud > loud.max() * 0.03)
    return x[max(0, at[0] - RATE // 50) : at[-1] + RATE // 12]


def radio(x, seed):
    rng = np.random.default_rng(seed)
    x = level(np.pad(x, (int(0.03 * RATE), int(0.1 * RATE))))
    hiss = rng.normal(size=len(x))
    y = squash(band(x, 330, 3600), 5) * 0.4 + band(hiss, 700, 3200) * 0.006
    # The button is let go.
    t = np.arange(len(x)) / RATE
    y += band(hiss * np.exp(-(((t - len(x) / RATE + 0.05) / 0.007) ** 2)), 900, 3000) * 0.12
    burst, over = crackle(rng), int(0.03 * RATE)
    return np.concatenate([burst, np.zeros(len(y) - over)]) + np.concatenate([np.zeros(len(burst) - over), level(y)])


def finish(line):
    """From the take to the file in the game."""
    voice, occasion, text = line
    name = slug(occasion, text)
    take, path = CACHE / voice / f"{name}.mp3", OUT / voice / f"{name}.ogg"
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(take), "-ar", str(RATE), "-ac", "1", "-f", "f32le", "-"], capture_output=True, check=True).stdout
    x = trim(np.frombuffer(raw, np.float32).astype(float))
    y = radio(x, zlib.crc32(f"{voice}/{name}".encode())) if VOICES[voice]["radio"] else level(x)
    y = y * min(1, 0.92 / np.abs(y).max())
    y *= np.minimum(1, np.minimum(np.arange(len(y)), np.arange(len(y))[::-1]) / (0.006 * RATE))
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".part.ogg")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-ar", "44100", "-c:a", "libvorbis", "-q:a", "2",
                    "-map_metadata", "-1", str(tmp)], input=y.astype(np.float32).tobytes(), check=True)
    tmp.rename(path)
    return path


def main():
    lines = script()
    files = {(v, slug(o, t)) for v, o, t in lines}
    new = [x for x in lines if not (CACHE / x[0] / f"{slug(x[1], x[2])}.mp3").exists()]
    # Whoever has the game but not the takes only speaks what is missing in the game.
    new = [x for x in new if not (OUT / x[0] / f"{slug(x[1], x[2])}.ogg").exists()]
    print(f"{len(lines)} lines, {len(new)} to be spoken, {sum(len(MOOD.get(o, '') + t) for _, o, t in new)} letters")
    if "--dry" in sys.argv:
        return
    with ThreadPoolExecutor(3) as pool:
        if new:
            ids = {v["name"]: v["voice_id"] for v in json.loads(ask("/v1/voices"))["voices"]}
            list(pool.map(lambda x: speak(ids, x), new))
    due = []
    for x in lines:
        take, path = CACHE / x[0] / f"{slug(x[1], x[2])}.mp3", OUT / x[0] / f"{slug(x[1], x[2])}.ogg"
        if take.exists() and ("--all" in sys.argv or not path.exists() or path.stat().st_mtime < take.stat().st_mtime):
            due.append(x)
    with ProcessPoolExecutor() as pool:
        made = list(pool.map(finish, due, chunksize=8))
    for f in [f for f in OUT.glob("**/*.ogg") if (f.parent.relative_to(OUT).as_posix(), f.stem) not in files]:
        f.unlink()
    for d in sorted((d for d in OUT.glob("**/*") if d.is_dir()), reverse=True):
        if not any(d.iterdir()):
            d.rmdir()
    print(f"{len(made)} files made")


if __name__ == "__main__":
    main()
