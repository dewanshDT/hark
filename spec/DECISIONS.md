# Hark — Decisions

Dated log of the technical decisions, newest last. Any change to the locked scope in `SPEC.md` needs the user's approval and is recorded here.

## 2026-11-18

- **Project home.** Hark is a standalone repo at `/var/lib/storm-runtime/workspaces/hark`, outside scratch and outside Storm, per the spec ("no premature Storm/MCP integration"). The user asked for a `spec/` folder that locks the spec and the context.
- **Language.** Python 3.12 in a venv. All three candidate engines ship Python wheels for x86_64 Linux and macOS arm64, and no sudo or compiler toolchain is needed.
- **Testing without a mic.** Codebox has no audio hardware (see CONTEXT.md). Capture is an interface: a `sounddevice` mic source for real use, plus a file source that replays a WAV at real-time speed. Codebox tests run through the file source.
