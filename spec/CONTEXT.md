# Hark — Context

Facts gathered while building V1. Update this file when the facts change. It is not locked.

## Hardware (codebox, observed 2026-11-18)

- Proxmox KVM guest (VM 109, `codebox`, 192.168.1.47).
- Intel Core i3-6100 @ 3.70 GHz: 2 cores / 4 threads, with AVX2, FMA and F16C. No AVX-512.
- 4.8 GiB RAM and **no swap**. About 3.9 GiB is free at idle.
- No GPU.
- **No sound devices at all.** `/dev/snd` is missing, as are ALSA, PulseAudio and PipeWire. The VM has an emulated ICH9 HDA controller, but no driver is loaded and there is no physical mic behind it.
- No sudo (the no-new-privileges flag is set), so no apt packages can be installed. Python 3.12.3, gcc, make and git are present; cmake is not.
- Internet access works: PyPI and Hugging Face are reachable.

**Consequence:** you can't do live mic capture on codebox. Live recording has to happen on a machine with a microphone (the user's laptop). On codebox the full pipeline is tested with a file-backed audio source that plays real speech at real-time pace through the same capture → VAD → chunk → engine path.

## Engine candidates (researched 2026-11-18)

| Engine | Package | x86_64 Linux | Size | Languages | Notes |
|---|---|---|---|---|---|
| Cactus Whistle | `cactus-compute` 4.2.5 (pure Python; downloads native engine + `whistle.cact` from HF `Cactus-Compute/whistle` on first use) | see DECISIONS | 16.9 MB, 2–4 bit quant | en de fr es it nl pl | Released 2026-10-02. Word timestamps. Claims to beat Whisper base on clean read speech. |
| whisper.cpp tiny/base | `pywhispercpp` 1.5.1 (manylinux x86_64 wheel, bundles whisper.cpp) | yes | tiny.en 75 MB, base.en 142 MB (ggml f16) | en / multilingual | Mature. Pads every input to a 30 s window, so short chunks pay a fixed cost. |
| Moonshine (v2) | `moonshine-voice` 0.1.6 (manylinux_2_34 x86_64 wheel) | yes | tiny / base / streaming variants | en (+ some others) | Encoder cost scales with input length, so it's fast on short chunks. Brings `sounddevice`. |

Benchmark results on codebox go in `BENCHMARKS.md`.

## Sources

- https://huggingface.co/Cactus-Compute/whistle
- https://pypi.org/project/cactus-compute/
- https://pypi.org/project/moonshine-voice/
- https://pypi.org/project/pywhispercpp/
- https://dev.to/jamilxt/whistle-a-169-mb-speech-to-text-model-that-runs-on-any-cpu-hands-on-test-3175
