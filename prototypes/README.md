# Overlay prototypes (HK-M1-11)

Two throwaway macOS menu-bar apps with identical behaviour, built to pick the caption overlay UI library by measurement on an M1 Mac: **Slint** (Rust) versus **native AppKit** (Swift). The deciding number is memory while idle, since the always-on part must be as small as possible.

Both apps:

- run as menu-bar-only apps (no Dock icon) with a waveform template icon and a menu: title, "Show captions (demo)", "Quit";
- watch the fn key with a listen-only CGEventTap; holding fn shows the caption overlay, releasing hides it;
- draw a borderless, transparent, always-on-top, click-through, non-activating overlay on all Spaces and over full-screen apps, bottom-centre 104 pt above the bottom of the main screen;
- stream the scripted demo sentence at one word per 240 ms (newest two words at 55% opacity, at most two caption lines);
- log fn-down to first-frame and first-word latency to stdout and `~/Library/Logs/HarkPrototype/<impl>.log`.

By default the overlay window is created on fn-down and destroyed on release (lowest idle memory). `--keep-window` keeps one hidden window around instead, to measure the difference.

Known differences, kept small on purpose:

- Slint cannot measure text, so it wraps captions on an 88-character budget; AppKit wraps on measured width (1100 pt).
- Slint has two renderers compiled in: `--renderer femtovg` (default, GPU) and `--renderer software`. Measure both.
- Slint "first frame" comes from the renderer's after-rendering hook (femtovg); the software renderer has no hook, so its latency is logged on the next event-loop turn (approximate). AppKit logs after forcing a draw and a Core Animation flush.

## Steps on your M1

1. Open the latest green run of the `macos` workflow in GitHub Actions and download the artifacts `overlay-slint`, `overlay-appkit` and `measure-scripts` (or `gh run download <run-id>`).
2. Unzip each. You get `HarkSlint.app`, `HarkAppKit.app` and `measure.sh`. Put them in one folder.
3. Remove the quarantine flag (the apps are ad-hoc signed, not notarized):

   ```sh
   xattr -dr com.apple.quarantine HarkSlint.app HarkAppKit.app
   chmod +x measure.sh
   ```

4. Grant permissions. On first launch macOS asks for **Input Monitoring** (the fn tap); if the prompt does not appear, add the app under System Settings > Privacy & Security > **Input Monitoring** (and **Accessibility** if the tap still fails), then relaunch. The apps print a clear error and keep running without the tap if it cannot be created. The Globe/fn key may also open the emoji picker or dictation: set System Settings > Keyboard > "Press Globe key to" to "Do Nothing".
5. Smoke test: launch one app (`open HarkAppKit.app`), use the menu bar icon > "Show captions (demo)", then hold fn. Quit it from the menu.
6. Measure each variant. The script launches the app, idles 10 s, asks you to hold fn about 5 s, then samples 10 s after release:

   ```sh
   ./measure.sh appkit HarkAppKit.app
   ./measure.sh appkit HarkAppKit.app --keep-window
   ./measure.sh slint  HarkSlint.app
   ./measure.sh slint  HarkSlint.app --renderer software
   ./measure.sh slint  HarkSlint.app --keep-window
   ```

   Each run writes `results/<impl>-<timestamp>/` with `summary.md`, `summary.json`, raw `footprint`/`vmmap`/`ps` output and the app log.
7. Send back the `results/` folder (or the `summary.md` files), plus: whether the overlay appeared over a full-screen app and on every Space, whether it ever stole focus from the app you were typing in, and how the text looked next to the design.

## Results template

| Variant | Idle footprint (MB) | Idle RSS (MB) | Showing footprint (MB) | After release footprint (MB) | fn-down to first frame (ms) | Over full-screen / all Spaces | Steals focus |
|---|---|---|---|---|---|---|---|
| AppKit, destroy on release | | | | | | | |
| AppKit, `--keep-window` | | | | | | | |
| Slint femtovg, destroy on release | | | | | | | |
| Slint software, destroy on release | | | | | | | |
| Slint femtovg, `--keep-window` | | | | | | | |

## Build locally on a Mac

```sh
prototypes/overlay-appkit/build.sh   # swiftc -O, bundle, ad-hoc sign, zip
prototypes/overlay-slint/build.sh    # cargo build --release, bundle, ad-hoc sign, zip
```
