"""Speaks the lines in assets/data/voices.ron and announcers.ron with Kokoro (Apache 2.0),
and makes them sound as if they came over a radio, a loudspeaker or from inside a tank.

    python3 -m venv venv && venv/bin/pip install kokoro-onnx soundfile
    KOKORO=folder venv/bin/python tools/sound/make_voices.py OUT [mp3|ogg] [unit ...]

KOKORO holds kokoro-v1.0.onnx and voices-v1.0.bin, from the releases of
github.com/thewh1teagle/kokoro-onnx. What was spoken once is kept in $VOICE_CACHE, so
only new lines take time. With ogg every line becomes a file, OUT/unit/occasion-1.ogg;
with mp3 every unit one, for reading along, and OUT/lines.json says where each line is."""
import hashlib
import json
import os
import re
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
CACHE = Path(os.environ.get("VOICE_CACHE", ROOT / "target/scratch/voice/cache"))
MODEL = Path(os.environ.get("KOKORO", ROOT / "target/scratch/voice/model"))
RATE = 24000


def script():
    """unit: (how it speaks, {occasion: [lines]})"""
    out = {}
    for name in ("voices", "announcers"):
        text = re.sub(r"^\s*//.*$", "", (ROOT / f"assets/data/{name}.ron").read_text(), flags=re.M)
        for m in re.finditer(r'^    "([\w/]+)": \((.*?)\),\n(?=\s*(?:"|\}|$))', text, re.S | re.M):
            how, body = {"speed": 1.0, "pitch": 1.0}, m[2]
            for k, v in re.findall(r'\b(voice|speed|pitch|through): "?([\w.+]+)"?', body.split("[")[0]):
                how[k] = v if k in ("voice", "through") else float(v)
            says = {k: json.loads(f"[{v}]") for k, v in re.findall(r'(\w+): \[((?:"[^"]*"(?:, )?)*)\]', body)}
            out[m[1]] = how, says
    return out


engine = None


def speak(job):
    """The bare voice."""
    global engine
    text, voice, speed = job
    path = CACHE / (hashlib.sha1(f"{text}|{voice}|{speed}".encode()).hexdigest() + ".npy")
    if path.exists():
        return path
    if engine is None:
        import onnxruntime
        from kokoro_onnx import Kokoro
        o = onnxruntime.SessionOptions()
        o.intra_op_num_threads = 2
        session = onnxruntime.InferenceSession(str(MODEL / "kokoro-v1.0.onnx"), o, providers=["CPUExecutionProvider"])
        engine = Kokoro.from_session(session, str(MODEL / "voices-v1.0.bin"))
    names = voice.split("+")
    style = sum(engine.get_voice_style(n) for n in names) / len(names)
    sound, _ = engine.create(text, voice=style, speed=speed, lang="en-gb" if names[0][0] == "b" else "en-us")
    tmp = path.with_suffix(f".{os.getpid()}.npy")
    with open(tmp, "wb") as f:
        np.save(f, np.asarray(sound, np.float32))
        os.fsync(f.fileno())
    tmp.rename(path)
    return path


def band(x, low, high, soft=0.25):
    """Only what lies between two frequencies. Silence around it, as this filter wraps round."""
    pad = RATE // 4
    f = np.fft.rfftfreq(len(x) + 2 * pad, 1 / RATE)
    f[0] = 1e-3
    gain = 1 / (1 + (low / f) ** (2 / soft)) if low else np.ones_like(f)
    gain = gain / (1 + (f / high) ** (2 / soft)) if high else gain
    return np.fft.irfft(np.fft.rfft(np.pad(x, pad)) * np.sqrt(gain), len(x) + 2 * pad)[pad:-pad]


def later(x, seconds, much):
    n = int(seconds * RATE)
    return np.pad(x, (n, 0))[: len(x)] * much


def squash(x, much):
    return np.tanh(x * much) / np.tanh(much)


def tune(x, pitch):
    """Higher or lower, and as long as before."""
    if pitch == 1.0:
        return x
    r = subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-af",
                        f"asetrate={RATE * pitch:.0f},aresample={RATE},atempo={1 / pitch:.4f}", "-f", "f32le", "-"], input=x.astype(np.float32).tobytes(), capture_output=True, check=True)
    return np.frombuffer(r.stdout, np.float32).astype(float)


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


def through(x, what, seed):
    rng = np.random.default_rng(seed)
    x = level(np.pad(x, (int(0.03 * RATE), int(0.12 * RATE))))
    t = np.arange(len(x)) / RATE
    hiss = rng.normal(size=len(x))
    if what == "Radio":
        y = squash(band(x, 330, 3600), 5) * 0.4 + band(hiss, 700, 3200) * 0.006
        # The button is pressed, and let go.
        for at in (0.004, len(x) / RATE - 0.05):
            y += band(hiss * np.exp(-(((t - at) / 0.007) ** 2)), 900, 3000) * 0.12
    elif what == "Speaker":
        y = squash(band(x, 420, 4200), 4) * 0.4
        y = y + later(y, 0.085, 0.3) + later(y, 0.19, 0.16) + band(hiss, 300, 2500) * 0.004
    elif what == "System":
        y = band(x, 110, 9000) + later(band(x, 900, 7000), 0.011, 0.35) + later(band(x, 500, 5000), 0.13, 0.13)
    elif what == "Hull":
        y = squash(band(x, 170, 4600), 2.5) * 0.5
        y = y + later(y, 0.017, 0.38) + later(y, 0.029, 0.28) + later(y, 0.047, 0.16) + band(hiss, 40, 170) * 0.03
    elif what == "Machine":
        y = band(x, 200, 6500)
        y = 0.55 * y + 0.6 * y * np.sin(2 * np.pi * 62 * t) + later(y, 0.006, 0.4) + later(y, 0.012, 0.25)
        y = np.round(y * 60) / 60
    elif what == "Water":
        y = squash(band(x, 220, 2300), 3) * 0.45 * (1 + 0.12 * np.sin(2 * np.pi * 5.5 * t))
        y = y + later(y, 0.03, 0.3) + band(hiss, 60, 420) * 0.02 * (1 + np.sin(2 * np.pi * 1.4 * t))
    else:
        y = band(x, 90, 10000) + later(band(x, 300, 5000), 0.021, 0.12)
    y = level(y)
    # Units come over the radio, announcers don't.
    if what not in ("System", "Speaker"):
        burst = crackle(rng)
        tail = int(0.03 * RATE)
        y = np.concatenate([burst, np.zeros(len(y) - tail)]) + np.concatenate([np.zeros(len(burst) - tail), y])
    y *= min(1, 0.92 / np.abs(y).max())
    ends = np.minimum(1, np.minimum(np.arange(len(y)), np.arange(len(y))[::-1]) / (0.006 * RATE))
    return y * ends


def encode(x, path, kind):
    path.parent.mkdir(parents=True, exist_ok=True)
    how = ["-c:a", "libmp3lame", "-b:a", "48k"] if kind == "mp3" else ["-ar", "44100", "-c:a", "libvorbis", "-q:a", "1"]
    tmp = path.with_name(path.stem + ".part." + kind)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-", *how, str(tmp)], input=x.astype(np.float32).tobytes(), check=True)
    tmp.rename(path)


def unit(job):
    name, how, says, out, kind = job
    where, whole, at = {}, [], 0
    for occasion, lines in says.items():
        for i, text in enumerate(lines):
            bare = np.load(speak((text, how["voice"], how["speed"]))).astype(float)
            x = through(tune(bare, how["pitch"]), how.get("through", "Air"), len(text))
            if kind == "ogg":
                encode(x, out / name / f"{occasion}-{i + 1}.ogg", kind)
            else:
                where[f"{occasion}-{i + 1}"] = [round(at / RATE, 3), round(len(x) / RATE, 3)]
                whole += [x, np.zeros(RATE // 5)]
                at += len(x) + RATE // 5
    if kind == "mp3":
        encode(np.concatenate(whole), out / f"{name.replace('/', '-')}.mp3", kind)
    return name, where


def main():
    out, kind, only = Path(sys.argv[1]), (sys.argv[2:] or ["ogg"])[0], sys.argv[3:]
    CACHE.mkdir(parents=True, exist_ok=True)
    units = {k: v for k, v in script().items() if not only or k in only}
    with ProcessPoolExecutor(3) as pool:
        jobs = [(n, how, says, out, kind) for n, (how, says) in units.items()]
        where = {}
        for name, w in pool.map(unit, jobs):
            where[name] = w
            print(f"{len(where)}/{len(jobs)} {name}", flush=True)
    if kind == "mp3":
        (out / "lines.json").write_text(json.dumps(where))


if __name__ == "__main__":
    main()
