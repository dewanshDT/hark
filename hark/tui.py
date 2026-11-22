"""Terminal UI (Textual). Everything heavy runs on pipeline threads; the UI only renders events and metrics."""

from __future__ import annotations

import os
import time
from datetime import datetime

from rich.text import Text
from textual.app import App, ComposeResult
from textual.binding import Binding
from textual.containers import Horizontal, Vertical
from textual.screen import ModalScreen, Screen
from textual.widgets import Footer, Label, OptionList, RichLog, Static
from textual.widgets.option_list import Option

from . import engines, storage
from .audio import FileSource, MicSource, list_input_devices
from .config import Config
from .pipeline import Recorder, rss_mb


def fmt_dur(s: float) -> str:
    s = int(s)
    return f"{s // 3600}:{s // 60 % 60:02d}:{s % 60:02d}" if s >= 3600 else f"{s // 60:02d}:{s % 60:02d}"


def level_bar(db: float, width: int = 16) -> str:
    filled = max(0, min(width, int((db + 60) / 60 * width)))
    return "█" * filled + "░" * (width - filled)


def segment_line(seg: dict, pending: bool = False) -> Text:
    """One transcript line. While cleanup is pending the engine's text shows dim, then the cleaned text replaces it."""
    stamp = (f"[{fmt_dur(seg['start'])}] ", "cyan")
    if pending:
        return Text.assemble(stamp, (seg["text"], "dim"), (" …", "dim"))
    return Text.assemble(stamp, storage.display_text(seg))


class Picker(ModalScreen[str | None]):
    """A list to choose from; returns the option id or None."""

    BINDINGS = [Binding("escape", "dismiss(None)", "Cancel")]
    DEFAULT_CSS = """
    Picker { align: center middle; }
    Picker > Vertical { width: 70; max-height: 24; border: round $accent; background: $surface; padding: 0 1; }
    Picker OptionList { height: auto; max-height: 20; border: none; }
    """

    def __init__(self, title: str, options: list[tuple[str, str]]):
        super().__init__()
        self.title_text = title
        self.options = options

    def compose(self) -> ComposeResult:
        with Vertical():
            yield Label(Text(self.title_text, style="bold"))
            yield OptionList(*[Option(label, id=oid) for oid, label in self.options])

    def on_option_list_option_selected(self, event: OptionList.OptionSelected) -> None:
        self.dismiss(event.option.id)


class HistoryScreen(Screen):
    BINDINGS = [Binding("escape,h", "app.pop_screen", "Back"), Binding("o", "open_dir", "Show path")]
    DEFAULT_CSS = """
    HistoryScreen Horizontal { height: 1fr; }
    HistoryScreen OptionList { width: 48; border: round $panel; }
    HistoryScreen RichLog { border: round $panel; }
    """

    def __init__(self, cfg: Config):
        super().__init__()
        self.cfg = cfg
        self.sessions = storage.list_sessions(cfg.data_dir)

    def compose(self) -> ComposeResult:
        with Horizontal():
            opts = []
            for m in self.sessions:
                when = datetime.fromtimestamp(m["started"]).strftime("%b %d %H:%M")
                label = Text.assemble((f"{when}  ", "bold"), (f"{fmt_dur(m.get('audio_s', 0))}  ", ""),
                                      (m.get("engine", ""), "dim"), "\n", (m["preview"][:42] or "(no speech)", "italic"))
                opts.append(Option(label, id=m["dir"]))
            yield OptionList(*opts) if opts else Static("  No sessions yet.")
            yield RichLog(wrap=True, markup=False, id="history-text")
        yield Footer()

    def on_mount(self) -> None:
        if self.sessions:
            self.show(self.sessions[0]["dir"])

    def on_option_list_option_highlighted(self, event: OptionList.OptionHighlighted) -> None:
        self.show(event.option.id)

    def show(self, session_dir: str) -> None:
        log = self.query_one("#history-text", RichLog)
        log.clear()
        m = next(s for s in self.sessions if s["dir"] == session_dir)
        rtf = m.get("rtf")
        log.write(Text.assemble(
            (m["id"], "bold"), f"\nengine {m.get('engine')}  source {m.get('source')}\n",
            f"audio {fmt_dur(m.get('audio_s', 0))}  speech {m.get('speech_s', 0):.1f}s  chunks {m.get('chunks', 0)}  "
            f"words {m.get('words', 0)}" + (f"  RTF {rtf:.3f}" if rtf else "") + f"\n{session_dir}\n", style="dim"))
        for seg in storage.load_segments(session_dir):
            if storage.display_text(seg):
                log.write(segment_line(seg))

    def action_open_dir(self) -> None:
        opt = self.query_one(OptionList)
        if opt.highlighted is not None:
            self.notify(self.sessions[opt.highlighted]["dir"], timeout=8)


class HarkApp(App):
    TITLE = "hark"
    CSS = """
    #status { height: 3; padding: 0 1; border: round $panel; }
    #status.recording { border: heavy $error; }
    #status.paused { border: heavy $warning; }
    #main { height: 1fr; }
    #transcript { border: round $panel; padding: 0 1; }
    #metrics { width: 34; border: round $panel; padding: 0 1; }
    """
    BINDINGS = [
        Binding("r", "record", "Record/Resume"),
        Binding("space,p", "pause", "Pause"),
        Binding("s", "stop", "Stop"),
        Binding("m", "pick_mic", "Mic"),
        Binding("e", "pick_engine", "Engine"),
        Binding("h", "history", "History"),
        Binding("q", "quit_app", "Quit"),
    ]

    def __init__(self, cfg: Config, file: str | None = None, file_speed: float = 1.0):
        super().__init__()
        self.cfg = cfg
        self.file = file
        self.file_speed = file_speed
        self.engine_status = "loading"
        self.engine_name = cfg.engine
        self.recorder = Recorder(cfg, self._make_source(), self._event)
        self._cpu = (time.monotonic(), sum(os.times()[:2]))
        self._cpu_pct = 0.0
        self.cleanup_status = "loading" if self.recorder.cleaner else "off"
        self._lines: list[Text | dict] = []  # transcript log, kept so a cleaned segment can replace its raw line
        self._live: dict[tuple, dict] = {}   # (session id, index) -> segment, for the cleaner's updates

    # -- layout -----------------------------------------------------------------------------------

    def compose(self) -> ComposeResult:
        yield Static(id="status")
        with Horizontal(id="main"):
            yield RichLog(wrap=True, markup=False, id="transcript")
            yield Static(id="metrics")
        yield Footer()

    def on_mount(self) -> None:
        self._say(Text("Press r to start recording. Nothing is captured until you do.", style="dim"))
        self.recorder.set_engine(self.cfg.engine)
        self.set_interval(0.25, self.refresh_panels)
        self.refresh_panels()

    def _make_source(self):
        if self.file:
            return FileSource(self.file, speed=self.file_speed)
        return MicSource(self._device_index(self.cfg.device))

    def _device_index(self, device: str):
        if device in ("", None):
            return None
        if str(device).isdigit():
            return int(device)
        return device  # sounddevice matches on a substring of the name

    # -- events from pipeline threads -----------------------------------------------------------

    def _event(self, kind: str, payload) -> None:
        try:
            self.call_from_thread(self._handle, kind, payload)
        except RuntimeError:
            pass  # app is shutting down

    def _say(self, line: Text | dict) -> None:
        self._lines.append(line)
        if len(self._lines) > 1000:
            del self._lines[:500]
        self.query_one("#transcript", RichLog).write(self._render_line(line))

    @staticmethod
    def _render_line(line: Text | dict) -> Text:
        return line if isinstance(line, Text) else segment_line(line, pending=line.get("cleaning", False))

    def _redraw(self) -> None:
        log = self.query_one("#transcript", RichLog)
        log.clear()
        for line in self._lines[-500:]:
            log.write(self._render_line(line))

    def _handle(self, kind: str, payload) -> None:
        say = self._say
        if kind == "segment":
            if payload["text"]:
                self._live[payload["session"], payload["index"]] = payload
                say(payload)
        elif kind == "cleaned":
            seg = self._live.pop((payload["session"], payload["index"]), None)
            if seg is not None:
                seg.update(payload, cleaning=False)
                self._redraw()
        elif kind == "engine_loading":
            self.engine_status, self.engine_name = "loading", payload
            say(Text(f"Loading {payload} (the first time, this downloads the model)…", style="dim"))
        elif kind == "engine_ready":
            self.engine_status = "ready"
            say(Text(f"{payload} ready in {self.recorder.metrics.load_s:.1f}s", style="dim green"))
        elif kind == "engine_error":
            self.engine_status = "error"
            say(Text(f"Engine error: {payload}", style="bold red"))
        elif kind == "cleanup_loading":
            say(Text(f"Loading cleanup model {self.cfg.cleanup_model or self.cfg.cleanup_url}…", style="dim"))
        elif kind == "cleanup_ready":
            self.cleanup_status = "ready"
            say(Text(f"cleanup ready in {payload:.1f}s", style="dim green"))
        elif kind == "cleanup_error":
            if self.cleanup_status != "ready":
                self.cleanup_status = "error"
            say(Text(f"Cleanup error: {payload} (raw text kept)", style="bold red"))
        elif kind == "state":
            if payload == "recording":
                say(Text("● recording", style="bold red"))
            elif payload == "paused":
                say(Text("❚❚ paused (microphone closed)", style="yellow"))
        elif kind == "session_closed":
            say(Text(f"■ session saved: {payload.dir}", style="dim"))
        self.refresh_panels()

    # -- rendering ----------------------------------------------------------------------------------

    def refresh_panels(self) -> None:
        r, m = self.recorder, self.recorder.metrics
        status = self.query_one("#status", Static)
        status.set_class(r.state == "recording", "recording")
        status.set_class(r.state == "paused", "paused")
        badge = {"recording": ("● REC", "bold white on red"), "paused": ("❚❚ PAUSED", "bold black on yellow"),
                 "idle": ("■ STOPPED", "bold white on grey30")}[r.state]
        try:
            source = r.source.label
        except Exception as e:
            source = f"no input device ({e})"
        eng_style = {"ready": "green", "loading": "yellow", "error": "red"}[self.engine_status]
        status.update(Text.assemble(
            (f" {badge[0]} ", badge[1]), f"  {fmt_dur(m.captured_s)}  ",
            (level_bar(m.level_db if r.state == "recording" else -100), "green" if r.state == "recording" else "grey30"),
            "    mic: ", (source[:40], "bold"), "   engine: ", (f"{self.engine_name} ({self.engine_status})", eng_style)))

        now, cpu = time.monotonic(), sum(os.times()[:2])
        if now - self._cpu[0] >= 1.0:
            self._cpu_pct = 100 * (cpu - self._cpu[1]) / (now - self._cpu[0])
            self._cpu = (now, cpu)
        mem, peak = rss_mb()
        speed = f"{1 / m.rtf:.1f}× realtime" if m.rtf else "–"
        rows = [
            ("audio captured", fmt_dur(m.captured_s)),
            ("speech sent", f"{m.speech_s:.1f}s"),
            ("chunks done", str(m.chunks_done)),
            ("pending jobs", str(m.pending)),
            ("", ""),
            ("speed (avg)", speed),
            ("RTF avg / last", f"{m.rtf:.3f} / {m.last_rtf:.3f}"),
            ("latency (last)", f"{m.last_latency_s:.2f}s"),
            ("model load", f"{m.load_s:.1f}s"),
            ("", ""),
            ("memory" + (" (peak)" if peak else ""), f"{mem:.0f} MB"),
            ("cpu", f"{self._cpu_pct:.0f}%"),
            ("input level", f"{m.level_db:.0f} dB" if r.state == "recording" else "–"),
        ]
        if r.cleaner:
            rows += [
                ("", ""),
                ("cleanup", self.cleanup_status),
                ("cleanup backlog", str(m.clean_pending)),
                ("cleanup (last)", f"{m.last_clean_s:.2f}s"),
                ("cleanup rejected", str(m.clean_rejected)),
            ]
        body = Text("metrics\n", style="bold")
        for k, v in rows:
            body.append(f"{k:<16}", style="dim")
            body.append(f"{v}\n")
        self.query_one("#metrics", Static).update(body)

    # -- actions --------------------------------------------------------------------------------------

    RECORDING_ACTIONS = {"record", "pause", "stop", "pick_mic", "pick_engine", "history"}

    def check_action(self, action: str, parameters) -> bool | None:
        # Recording controls only work on the main screen, where the REC indicator is visible.
        if action in self.RECORDING_ACTIONS and len(self.screen_stack) > 1:
            return False
        return True

    def action_record(self) -> None:
        if self.engine_status == "error":
            self.notify("No engine loaded. Press e to pick one.", severity="error")
            return
        try:
            self.recorder.start()
        except Exception as e:
            self.notify(f"Could not open input: {e}", severity="error", timeout=10)

    def action_pause(self) -> None:
        self.recorder.toggle_pause()

    def action_stop(self) -> None:
        self.recorder.stop()

    def action_pick_mic(self) -> None:
        if self.recorder.state != "idle":
            self.notify("Stop recording before switching input.")
            return
        try:
            devices = list_input_devices()
        except Exception as e:
            self.notify(str(e), severity="error", timeout=10)
            return
        if not devices:
            self.notify("No input devices found.", severity="error")
            return
        opts = [(str(d["index"]), f"{d['index']:>2}  {d['name']}" + ("  (default)" if d["default"] else ""))
                for d in devices]

        def chosen(idx: str | None) -> None:
            if idx is not None:
                self.file = None
                self.recorder.source = MicSource(int(idx))
                self.refresh_panels()

        self.push_screen(Picker("Select microphone", opts), chosen)

    def action_pick_engine(self) -> None:
        if self.recorder.state != "idle":
            self.notify("Stop recording before switching engine.")
            return
        opts = [(name, name + ("  (current)" if name == self.engine_name else "")) for name in engines.ENGINES]

        def chosen(name: str | None) -> None:
            if name and name != self.engine_name:
                self.recorder.set_engine(name)

        self.push_screen(Picker("Select engine", opts), chosen)

    def action_history(self) -> None:
        if self.recorder.state != "idle":
            self.notify("Stop recording to browse past sessions.")
            return
        self.push_screen(HistoryScreen(self.cfg))

    def action_quit_app(self) -> None:
        if self.recorder.state == "idle":
            self.exit()  # on_unmount drains any queued chunks before the engine shuts down
            return
        self.notify("Stopping and saving the session…")
        self.recorder.stop(done=lambda: self.call_from_thread(self.exit))

    def on_unmount(self) -> None:
        self.recorder.close()
