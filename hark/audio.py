"""Audio capture. Every source delivers 16 kHz mono float32 blocks to a callback from its own thread.

MicSource: a real microphone through sounddevice/PortAudio, used only between start() and stop().
FileSource: replays a WAV at real-time pace through the same path, for testing on machines with no mic.
"""

from __future__ import annotations

import threading
import time
import wave
from typing import Callable

import numpy as np

SAMPLE_RATE = 16000
BLOCK = 480  # 30 ms at 16 kHz

Callback = Callable[[np.ndarray], None]
OnEnd = Callable[[], None] | None


def resample(x: np.ndarray, src_rate: int, dst_rate: int = SAMPLE_RATE) -> np.ndarray:
    """Linear-interpolation resampling. Good enough for speech going into a 16 kHz model."""
    if src_rate == dst_rate or len(x) == 0:
        return x.astype(np.float32, copy=False)
    n = int(round(len(x) * dst_rate / src_rate))
    return np.interp(np.linspace(0, len(x) - 1, n), np.arange(len(x)), x).astype(np.float32)


def read_wav(path: str) -> np.ndarray:
    """Read a PCM WAV as 16 kHz mono float32."""
    with wave.open(str(path)) as w:
        width, channels, rate = w.getsampwidth(), w.getnchannels(), w.getframerate()
        raw = w.readframes(w.getnframes())
    if width == 2:
        x = np.frombuffer(raw, np.int16).astype(np.float32) / 32768
    elif width == 4:
        x = np.frombuffer(raw, np.int32).astype(np.float32) / 2147483648
    elif width == 1:
        x = (np.frombuffer(raw, np.uint8).astype(np.float32) - 128) / 128
    else:
        raise ValueError(f"unsupported WAV sample width {width}")
    if channels > 1:
        x = x.reshape(-1, channels).mean(axis=1)
    return resample(x, rate)


class WavWriter:
    """Appends 16 kHz mono float32 blocks to a 16-bit WAV."""

    def __init__(self, path):
        self._w = wave.open(str(path), "wb")
        self._w.setnchannels(1)
        self._w.setsampwidth(2)
        self._w.setframerate(SAMPLE_RATE)

    def write(self, block: np.ndarray) -> None:
        self._w.writeframes((np.clip(block, -1, 1) * 32767).astype(np.int16).tobytes())

    def close(self) -> None:
        self._w.close()


def _sd():
    """Import sounddevice lazily: it needs the PortAudio system library, which headless boxes may lack."""
    try:
        import sounddevice
    except OSError as e:  # PortAudio library not found
        raise RuntimeError(f"PortAudio is not available ({e}). On Debian/Ubuntu: sudo apt install libportaudio2") from e
    return sounddevice


def list_input_devices() -> list[dict]:
    """[{index, name, default, rate}] for every device with input channels."""
    sd = _sd()
    try:
        default_in = sd.default.device[0]
    except Exception:
        default_in = -1
    return [
        {"index": i, "name": d["name"], "default": i == default_in, "rate": int(d["default_samplerate"])}
        for i, d in enumerate(sd.query_devices())
        if d["max_input_channels"] > 0
    ]


class MicSource:
    def __init__(self, device: int | str | None = None):
        self.device = device if device not in ("", None) else None
        self._stream = None

    @property
    def label(self) -> str:
        sd = _sd()
        info = sd.query_devices(self.device, "input")
        return info["name"]

    def start(self, callback: Callback, on_end: OnEnd = None) -> None:
        sd = _sd()
        rate = SAMPLE_RATE
        try:
            sd.check_input_settings(device=self.device, channels=1, samplerate=SAMPLE_RATE, dtype="float32")
        except Exception:
            rate = int(sd.query_devices(self.device, "input")["default_samplerate"])

        def on_audio(indata, frames, time_info, status):
            block = indata[:, 0].copy()
            callback(resample(block, rate) if rate != SAMPLE_RATE else block)

        self._stream = sd.InputStream(device=self.device, channels=1, samplerate=rate, dtype="float32",
                                      blocksize=int(rate * BLOCK / SAMPLE_RATE), callback=on_audio)
        self._stream.start()

    def stop(self) -> None:
        if self._stream is not None:
            self._stream.stop()
            self._stream.close()
            self._stream = None


class FileSource:
    """Plays a WAV into the pipeline at real-time speed (speed=1.0) or faster. Pausing keeps the position."""

    def __init__(self, path: str, speed: float = 1.0):
        self.path = path
        self.speed = speed
        self._audio = read_wav(path)
        self._pos = 0
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None
        self.finished = threading.Event()

    @property
    def label(self) -> str:
        return f"file: {self.path}"

    @property
    def duration(self) -> float:
        return len(self._audio) / SAMPLE_RATE

    def start(self, callback: Callback, on_end: OnEnd = None) -> None:
        self._stop.clear()
        if self._pos >= len(self._audio):  # replay from the top after the file has ended
            self._pos = 0
            self.finished.clear()

        def run():
            t0, start_pos = time.perf_counter(), self._pos
            while not self._stop.is_set() and self._pos < len(self._audio):
                callback(self._audio[self._pos:self._pos + BLOCK])
                self._pos += BLOCK
                if self.speed > 0:
                    lag = t0 + (self._pos - start_pos) / SAMPLE_RATE / self.speed - time.perf_counter()
                    if lag > 0:
                        time.sleep(lag)
            if self._pos >= len(self._audio):
                self.finished.set()
                if on_end is not None:
                    on_end()

        self._thread = threading.Thread(target=run, name="hark-file-source", daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._stop.set()
        if self._thread is not None and self._thread is not threading.current_thread():
            self._thread.join()
        self._thread = None
