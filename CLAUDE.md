# Hark

A local-first terminal app for live speech-to-text with small edge models.

Read these before working:
- `spec/SPEC.md`: the locked brief. It's read-only, so don't edit it. Scope changes go in `spec/DECISIONS.md` once the user has approved them.
- `spec/CONTEXT.md`: hardware and environment facts, plus engine research.
- `spec/DECISIONS.md`: the dated decision log. Append to it, never rewrite it.
- `spec/BENCHMARKS.md`: measured engine performance.

Hard rules from the spec: recording only starts on an explicit action and is always visibly shown. There is no cloud transcription, no uploads and no telemetry. Model downloads on first use are the only network access.
