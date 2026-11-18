# Hark — Locked Spec

> **Locked 2026-11-18.** This is the user's original brief, verbatim. Do not edit it.
> Changes in scope go in `DECISIONS.md` as a dated entry the user has approved.

---

# Build a Local Edge AI Transcription TUI

I want to build a lightweight, local-first terminal application for experimenting with small speech-to-text models.

The application should run in the background, capture microphone audio when explicitly started, and automatically transcribe speech using locally running AI models.

### Core experience

- Launch a terminal UI.
- Select a microphone.
- Start, pause and stop recording.
- Automatically detect speech and split audio into manageable chunks.
- Transcribe chunks in the background without interrupting audio capture.
- Display transcription results as they become available.
- Browse previous transcription sessions.
- Store transcripts and metadata locally.
- Show useful runtime metrics like processing speed, memory consumption, audio duration and pending jobs.

### Model experimentation

I specifically want to experiment with lightweight edge transcription models, particularly:
- Cactus / Whistle
- Whisper.cpp (Tiny / Base)
- Moonshine

Research their current capabilities and compatibility with the available hardware. Pick the best starting model and get it working. Keep the transcription engine modular so I can switch models and compare their performance later.

### Engineering direction

Keep the application lightweight and modular. Separate audio capture, speech detection, chunk processing, transcription engines, storage and the terminal UI.

Choose the language, libraries, architecture and installation approach yourself based on the environment. Prefer minimal dependencies and genuine local inference.

Recording must always be explicitly started, visibly indicated, and easy to pause or stop. No cloud transcription, uploads or telemetry.

### What I want delivered

A working V1 that I can launch from my terminal, start recording, speak naturally, and watch my transcription appear.

Include installation instructions, sensible defaults and a simple configuration file.

Don't overengineer it. No web dashboard, no unnecessary infrastructure, and no premature Storm/MCP integration.

Investigate, make the technical decisions yourself, implement the application, test it on the available hardware, and report actual performance results.

Prioritize getting the complete recording-to-transcription experience working over building an elaborate architecture.
