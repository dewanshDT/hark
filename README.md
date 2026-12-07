# hark

Local speech-to-text in your terminal. Press `r`, talk, and watch the transcript appear. Small edge models do
the work on your CPU. Nothing leaves the machine.

- Recording only starts when you press `r`. The red `● REC` bar shows when it's on, and the mic stream is
  **closed** while paused or stopped.
- Speech detection splits audio into chunks, and a background worker transcribes them, so capture never waits on
  the model.
- Engines are swappable at runtime (`e`): Moonshine, whisper.cpp, and Cactus Whistle.
- Sessions (transcript, metadata, and optionally the audio) are saved under `~/.local/share/hark/sessions/`, and you
  can browse them with `h`.
- No cloud transcription, no uploads, no telemetry. The network is used only to download a model the first time
  you pick it (see *Privacy*).

License: [MIT](LICENSE). Windows and Linux builds include [Slint](THIRD_PARTY_NOTICES.md) and are distributed under GPLv3 as a combined work; source is MIT. Third-party components: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Windows signing: [Code signing policy](#code-signing-policy).

## Install

The Hark dictation app (Mac, and a Windows beta) installs from [INSTALL.md](INSTALL.md). Windows beta: download `Hark-<version>-windows-x64-setup.exe` from the
[latest release](https://github.com/dewanshDT/hark/releases) and double-click it (SmartScreen: **More info**, then
**Run anyway**; Hark is not code-signed yet), or in PowerShell:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.ps1))) -Pre
```

The terminal app below needs Python ≥ 3.11 and a microphone.

```sh
git clone https://github.com/dewanshDT/hark.git && cd hark
python3 -m venv .venv
.venv/bin/pip install -e '.[moonshine]'     # default engine
# optional, for comparing engines:
.venv/bin/pip install -e '.[all]'           # + whisper.cpp (pywhispercpp) + Cactus Whistle
```

Linux also needs PortAudio for the mic: `sudo apt install libportaudio2` (Debian/Ubuntu). On macOS, sounddevice
bundles it. The first time you record, macOS asks to give your terminal microphone access.

Then, and again after each `git pull`:

```sh
.venv/bin/pip install -e '.[all,cleanup]'   # skip cleanup if you don't want the local LLM
.venv/bin/hark setup                        # update your config and pick the cleanup model for this machine
```

Add `.venv/bin` to your PATH, or alias it: `alias hark=~/path/to/hark/.venv/bin/hark`.

## Use

```sh
hark                 # open the TUI
hark devices         # list microphones
hark --device 2      # pick a mic by index or by part of its name
hark --engine whisper-base
```

| key | action |
|---|---|
| `r` | start recording (or resume) |
| `space` / `p` | pause / resume. The mic is released while paused. |
| `s` | stop. Queued chunks finish transcribing, then the session is saved. |
| `m` | choose microphone |
| `e` | choose engine |
| `h` | browse past sessions |
| `q` | quit (stops and saves first) |

The metrics panel shows audio captured, speech sent to the model, chunks done, **pending jobs**, average and last
real-time factor (engine time ÷ audio time, so lower is faster), latency from end of speech to text, model load
time, process memory, CPU and input level.

### No microphone? Use a WAV

```sh
hark --file talk.wav            # the TUI plays the file in real time, as if it were the mic
hark transcribe talk.wav        # headless, same pipeline, as fast as the engine can go
hark transcribe talk.wav --realtime
```

### Compare engines

```sh
pip install pyarrow soundfile && python scripts/fetch_testset.py testdata   # 73 LibriSpeech clips + references
hark bench testdata/ls/refs.json                                            # all engines
hark bench --engines moonshine-tiny,whisper-tiny my/recordings/             # WAVs with sibling .txt references
```

Every engine runs in its own process, so its peak memory is measured separately.

## Configuration

`~/.config/hark/config.toml` is written with defaults on first run (`hark config` prints its path):

```toml
[engine]
name = "moonshine-base"   # whistle | moonshine-tiny | moonshine-base | whisper-tiny | whisper-base
threads = 0
language = "en"

[audio]
device = ""               # "" = system default

[vad]
threshold_db = 9          # raise in a noisy room, lower if quiet speech is missed
floor_db = -55
min_speech_ms = 200
silence_ms = 600          # pause length that ends a chunk
max_chunk_s = 15
preroll_ms = 300

[storage]
dir = ""                  # "" = ~/.local/share/hark
keep_audio = true

[vocabulary]
words = ["Dewansh", "Storm"]   # names and jargon; engines that support it are biased toward these spellings

[vocabulary.replace]           # heard = meant, fixed in every engine's output (case-insensitive, whole words)
"Divange" = "Dewansh"
```

A new config starts with that vocabulary filled in. After a `git pull`, run `hark setup` to bring an existing config up
to date: it appends sections you don't have yet, fills an empty `words` list, and adds default replacements for words
you haven't mapped. Nothing you set is changed, the old file is kept as `config.toml.bak`, and `--dry-run` shows the
changes first.
Biasing uses whisper.cpp's initial prompt and Whistle's keywords. Moonshine tiny/base can't be biased, so only the replacements apply there.
When a replacement changes a segment, `transcript.jsonl` keeps the engine's original text as `raw`. `hark bench` ignores the vocabulary.

### Cleanup (local LLM, off by default)

A small local LLM tidies each segment after the engine, Wispr Flow style: punctuation and casing, filler words
("um", "you know"), spoken self-corrections ("Tuesday, no, Wednesday" → "Wednesday"), repeated words, and misheard
vocabulary words. It doesn't rephrase or summarize. It runs on its own thread, so recording and transcription never
wait for it. In the TUI the engine's text shows dim until the cleaned line replaces it.

```sh
.venv/bin/pip install -e '.[cleanup]'   # llama-cpp-python (compiles llama.cpp; on macOS it uses Metal)
```

The easy way: `hark setup` measures Qwen3-4B on this machine and turns cleanup on with it if it cleans a segment in
about a second (≤ 1.25 s) and leaves already-clean text alone. If not, it tries the faster gemma-3-1b on the same terms,
and if neither passes it leaves cleanup off and prints the numbers. It doesn't touch a `server` backend or a model path you chose yourself. To set it by hand:

```toml
[cleanup]
backend = "llama"   # off | llama | server
model = ""          # "" = Qwen3-4B-Instruct-2507 Q4_K_M (2.4 GB, downloaded on first use), or a GGUF path / org/repo/file.gguf
url = ""            # server: an OpenAI-compatible server on this machine or your LAN, e.g. http://127.0.0.1:11434/v1
```

- The engine's text is always kept. `transcript.jsonl` gains `clean` and `clean_s`, and `transcript.txt` uses the
  cleaned text.
- If a rewrite is much shorter or longer than the input (outside 0.5×–1.5×), it's treated as a summary or an answer
  and dropped. The segment keeps the engine's text and records the attempt as `clean_rejected`.
- `server` refuses any host that doesn't resolve to a loopback or private address, and never goes through a proxy.
  `llama` loads from the Hugging Face cache without contacting the Hub once the model is downloaded.
- `hark bench-cleanup` compares models on dictation-style samples: speed, memory, word error against hand-cleaned
  text, and whether already-clean text comes back unchanged. Add `-v` to see every output, or `--url` and
  `--models` to test models served by Ollama or LM Studio.

## Layout

```
hark/audio.py      capture: MicSource (sounddevice), FileSource (WAV at real-time pace), WAV I/O
hark/vad.py        speech detection (adaptive energy VAD) + chunking (pre-roll, silence end, max-length split)
hark/pipeline.py   Recorder (state + threads) and Transcriber (owns the engine, background worker)
hark/engines/      one file per engine behind a two-method interface: load(), transcribe(audio) -> str
hark/vocab.py      vocabulary replacements (heard -> meant)
hark/cleanup.py    live LLM cleanup: backends (llama.cpp in-process, local OpenAI-compatible server), worker thread
hark/storage.py    sessions on disk (meta.json, transcript.jsonl, transcript.txt, audio.wav)
hark/tui.py        Textual UI
hark/bench.py      engine comparison
hark/bench_cleanup.py  cleanup model comparison
hark/setup.py      `hark setup`: config updates and cleanup model choice
```

To add an engine, subclass `hark.engines.base.Engine` and add one line to `ENGINES` in `hark/engines/__init__.py`.

## Privacy

- Audio and transcripts stay in `~/.local/share/hark`.
- **Cactus (`cactus-compute`) has usage telemetry on by default.** Hark turns it off
  (`CACTUS_TELEMETRY=0`, `DO_NOT_TRACK=1`) and calls the model class directly, which skips the telemetry hook
  entirely. Hark also loads Whistle with `HF_HUB_OFFLINE=1` once it's cached, because Cactus otherwise contacts
  Hugging Face on every load.
- Models download on first use: Moonshine from Moonshine's CDN, whisper.cpp ggml files from Hugging Face, and Whistle
  from Hugging Face. After that, inference is fully offline.
- Some Moonshine models use the non-commercial Moonshine Community License.

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org)

Status: the application to SignPath Foundation is pending. Windows builds are being onboarded; until it is approved, Windows releases are not code-signed.

Signed files are Hark's own binaries only (`hark-agent.exe`, `hark-worker.exe`, `hark-rs.exe`, `hark_settings.exe`, `hark_ffi.dll` and the `Hark-<version>-windows-x64-setup.exe` installer), built from this repository by the GitHub Actions release workflow. Third-party libraries are not re-signed.

Team roles:

- Committers and reviewers: [Dewansh Singh Thakur](https://github.com/dewanshDT)
- Approvers: [Dewansh Singh Thakur](https://github.com/dewanshDT)

### Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. Audio and text never leave the device: speech recognition and clean-up run locally, and there is no telemetry, analytics or account. The only network use is:

- **Model downloads.** When you pick or download a speech or clean-up model, Hark downloads it from Hugging Face (`huggingface.co`) or GitHub (`github.com`) over HTTPS. Nothing about your audio or text is sent.
- **Update checks.** Hark asks GitHub (`api.github.com`, then `github.com` and `githubusercontent.com` for the download) for the latest Hark release, about once a day while it runs, and when you press "Check for updates". It sends no information about you beyond what any HTTPS request reveals (your IP address and a `Hark` user agent). Turn the daily check off in Settings > About > "Check automatically", or set `auto_check = false` under `[updates]` in the config file. Downloading and installing an update always needs your click.
- **Clean-up server option.** The Python terminal app's `server` clean-up backend only accepts loopback, private-network or link-local addresses and refuses public hosts. The native app does not implement a server backend.

Nothing else connects to the network. Settings, history, vocabulary and downloaded models stay on your computer (see [INSTALL.md](INSTALL.md) for where).
