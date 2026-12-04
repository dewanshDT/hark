# Hark

Local-first dictation: hold a key, see your words as captions, and they land in the app you're using. Small on-device models only (v1), nothing uploaded, no telemetry.

The spec, context and decisions live in the **Storm vault `personal`, under `Hark/`**, not in this repo.
Start from `Hark/INDEX.md` (note id `4b5e496e-da94-454c-ae29-09c4acbde863`). Key notes: `spec.architecture` (how v1 is built), `spec.interaction` and `spec.design` (what it does and looks like), `spec.decisions` (D1..Dn; supersede, never rewrite), `CONVENTIONS` (milestones, task IDs), `work/M1` (current tasks).

Layout:
- `crates/` Rust workspace (v1 app core). `prototypes/` throwaway M1 overlay prototypes, outside the workspace.
- `hark/`, `tests/`, `scripts/` the Python TUI: the reference implementation and benchmark harness (D36). Keep it working until the Rust core matches it.

Hard rules: recording only starts on an explicit action and is always visibly shown. No cloud transcription, no uploads, no telemetry (D39). Network is allowed only in `hark-models` (user-started model downloads) and `hark-update` (a release check against github.com, switchable off, and a download the user starts; nothing identifying is sent). Raw engine text is always kept (D10).
