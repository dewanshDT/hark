# Hark v1 Mac test pack (M1 + M2 + M3)

One pass on your M1 covers all three milestones (D43). It takes about an hour, plus a day of normal use. Send back the files and notes marked **Send back**.

## 0. Get Hark.app

**A. From CI.** Download the `hark-app` artifact from the latest green `macos` run on `main`:

```sh
mkdir -p ~/hark-test && cd ~/hark-test
gh run download -R dewanshDT/hark --name hark-app
unzip -oq hark-app.zip
curl -fsSLO https://raw.githubusercontent.com/dewanshDT/hark/main/scripts/install.sh
```

To use the browser instead, open https://github.com/dewanshDT/hark/actions/workflows/macos.yml, pick the latest green run on `main` and download `hark-app`. Artifact zips from the browser are double-zipped: unzip once to get `hark-app.zip`. (Or clone the repo and use its `scripts/install.sh`.)

**B. Build it on the Mac** (needs Xcode command line tools, `rustup`, `brew install cmake librsvg`, and Flutter 3.44.8 on PATH):

```sh
git clone https://github.com/dewanshDT/hark && cd hark
crates/hark-agent/bundle/build.sh        # writes hark-app.zip
```

Then install it with the real installer, which also creates the stable signing identity (D40):

```sh
sh scripts/install.sh --from-zip hark-app.zip
```

## 1. First run (M3)

Hark opens Hark Settings on the Welcome page by itself.

1. Walk the six steps. Microphone's Continue stays disabled until you allow it. The speech model download shows in the footer.
2. Allow Microphone and Accessibility when asked. Every prompt should name **Hark**, not "Hark Settings".
3. On Start mode, use "Open Keyboard Settings" and set "Press Globe key to" → "Do Nothing".
4. On Clean-up, note the measured seconds per sentence it shows.
5. The last step's test dictation should type into the field on that page.

**Send back:** anything that looked off, and the clean-up timing.

## 2. Daily dictation (M2)

In Notes, Slack, Safari (a text field), Terminal and VS Code:

1. Hold fn, talk, release. You should see the "Listening" chip at once, then captions, then "Tidying up", then the text typed in, and an "Inserted into … · Undo · Show original" toast for 5 s.
2. Click **Undo** in the toast. Only the dictated text should go.
3. Copy an image, dictate, then paste. The image should come back (the clipboard is restored).
4. Press esc while talking. Nothing should be typed.
5. Press fn+arrow and fn+F-keys. They must not start a dictation or flash captions.
6. Captions must show over a full-screen app and on every Space, and Hark must never take focus from the app you're typing in, even when you click toast buttons.
7. Menu bar: the icon is red while you talk and the bars ripple while tidying. The menu's first line describes the state, then comes the memory line. Check Pause and Quit.
   - Ready menu: "Hark is ready", "Hold fn anywhere and talk", Start dictation, Paste last dictation (⌃⌥V), Recent ›, ✓ Clean up text, ✓ Insert automatically, ⌘, opens Hark, ⌘Q quits.
   - Start dictation then Finish/Cancel from the menu; the header shows a live m:ss and the memory line reads "Using N MB while listening. Back to M MB … after you stop."
   - Dictate, click in a text field, press ⌃⌥V: the last text is typed and the Inserted toast appears (esc undoes it). With no history the chord reaches the app unchanged.
   - Recent › shows the last five (truncated); clicking one copies it and shows "Copied to the clipboard".
   - Toggle both checkmarks: config.toml changes and the check follows within a second.
   - Remove Accessibility: the amber-dot fix row is first, Start dictation and Paste are greyed.
8. Settings: change Captions (Bottom/Top/Corner, size, lines) and watch the overlay change on the next dictation. Turn on "Let me review": now fn inserts and esc discards.
9. History: check search, then "Insert again" (it types into the app you were using before), "Copy what I said", and "Always replace a word".

## 3. Numbers (M1 + M2 budgets)

After about 10 normal dictations, 3 cold ones (wait 2+ min idle first) and 5 idle minutes:

```sh
H=/Applications/Hark.app/Contents/MacOS
$H/hark-agent --report | tee report.txt                         # caption ≤100 ms, first words ≤400 ms warm / ≤1.5 s cold, idle ≤30 MB
$H/hark-rs bench-cleanup | tee bench-cleanup.txt                # clean-up on Metal (D24: ≤1.25 s, keep WER ≤3%)
curl -sLO https://github.com/ggml-org/whisper.cpp/raw/master/samples/jfk.wav
$H/hark-rs worker-demo jfk.wav --engine moonshine-base | tee worker-demo.txt   # caption cadence on the M1
```

Optional (speech accuracy on the M1): in a Python clone, run `.venv/bin/python scripts/fetch_testset.py testdata`, then `$H/hark-rs bench <clone>/testdata/ls/refs.json --engines moonshine-tiny,moonshine-base,whisper-base,parakeet-tdt | tee bench-speech.txt`.

**Send back:** `report.txt`, `bench-cleanup.txt`, `worker-demo.txt` (and `bench-speech.txt` if you ran it). If idle memory is over 30 MB or the overlay misbehaves, the AppKit fallback replaces Slint (D43).

## 4. Update keeps permissions (M3)

Run the install command a second time (`sh scripts/install.sh --from-zip hark-app.zip`). Hark should come back **without** asking for Microphone or Accessibility again. Then log out and back in: Hark should start on its own (login item).

## 5. A day of real use

Use Hark for your normal writing for a day. Note anything that mis-hears, mis-types, lags or looks wrong; `~/Library/Logs/Hark/agent.log` has the details.

**Send back:** your notes. After that, the fixes go in and v1.0.0 is tagged.

Uninstall at any time with `sh scripts/uninstall.sh` (`--purge` also removes models, history and config).
