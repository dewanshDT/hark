# M1 test pack (your M1 Mac)

Two parts, about 30–40 minutes including downloads. Nothing here records you unless you hold fn in Part B.

## Get the builds

From the latest green **macos** run on `main` (GitHub › Actions › macos), download the artifacts `hark-rs-macos`, `overlay-slint`, `overlay-appkit` and `measure-scripts`. With the GitHub CLI:

```sh
mkdir -p ~/hark-m1 && cd ~/hark-m1
gh run download -R dewanshDT/hark --name hark-rs-macos --name overlay-slint --name overlay-appkit --name measure-scripts
for z in */*.zip; do unzip -oq "$z"; done
cp measure-scripts/measure.sh .
xattr -dr com.apple.quarantine hark-rs HarkSlint.app HarkAppKit.app 2>/dev/null; chmod +x hark-rs measure.sh
```

The builds are ad-hoc signed, not notarised (D40), which is why the quarantine flag has to go.

## Part A: the Rust core on the M1 (with Metal)

Models download once to `~/Library/Application Support/Hark/models`. Moonshine Base is 250 MB; the clean-up models are 2.5 GB (Qwen3-4B) and 0.8 GB (Gemma 3 1B).

```sh
./hark-rs models download moonshine-base
./hark-rs models download qwen3-4b-instruct
./hark-rs models download gemma3-1b-it

# 1. One dictation from a file (expect the JFK sentence)
curl -sLO https://github.com/ggml-org/whisper.cpp/raw/master/samples/jfk.wav
./hark-rs transcribe jfk.wav --engine moonshine-base --no-store

# 2. Clean-up speed on Metal: decides whether clean-up turns on by default on your Mac (D24: ≤1.25 s)
./hark-rs bench-cleanup | tee bench-cleanup.txt

# 3. Speech accuracy and speed on the 73 LibriSpeech clips (uses the Python repo's fetch script)
#    in your hark clone:  git pull && .venv/bin/pip install pyarrow soundfile && .venv/bin/python scripts/fetch_testset.py testdata
./hark-rs bench ~/path/to/hark/testdata/ls/refs.json --engines moonshine-tiny,moonshine-base,whisper-base,parakeet-tdt | tee bench-speech.txt
```

Optional: `./hark-rs devices` should list your mic.

## Part B: pick the overlay library

Follow `prototypes/README.md` (also in the repo): grant Input Monitoring, set System Settings › Keyboard › "Press Globe key to" → "Do Nothing", then run the five `measure.sh` variants.

## Send back

- `bench-cleanup.txt` and `bench-speech.txt`
- the `results/` folder from `measure.sh` (or the five `summary.md` files)
- three observations: did the captions show over a full-screen app and on every Space, did either app ever steal focus from the app you were typing in, and which one looked closer to the design

The overlay library is then decided by the numbers (Slint unless it idles above ~30 MB or misbehaves, D-UI), and M2 starts.
