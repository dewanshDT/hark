# Hark

A local-first terminal app for live speech-to-text with small edge models.

The spec, context and decisions live in the **Storm vault `personal`, under `Hark/`**, not in this repo.
Start from `Hark/INDEX.md` (note id `4b5e496e-da94-454c-ae29-09c4acbde863`), which routes to:
- `spec.brief`: the user's prompt, verbatim and locked. Never edit it.
- `spec.discovery`: hardware facts and engine research.
- `spec.decisions`: settled decisions D1..Dn. Supersede them, don't rewrite them.
- `log.2026-11`: the append-only journal.

Hard rules from the brief: recording only starts on an explicit action and is always visibly shown. There is no cloud transcription, no uploads and no telemetry. Model downloads on first use are the only network access.
