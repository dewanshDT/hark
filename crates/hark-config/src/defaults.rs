use hark_core::shortcut::DEFAULT_KEY;

/// Engine used when the config does not name one.
pub const DEFAULT_ENGINE: &str = "moonshine-base";
/// Chord that inserts the last dictation again.
pub const DEFAULT_PASTE_LAST: &str = "ctrl+option+v";
/// Cleanup model offered by default.
pub const DEFAULT_CLEANUP_MODEL: &str =
    "unsloth/Qwen3-4B-Instruct-2507-GGUF/Qwen3-4B-Instruct-2507-Q4_K_M.gguf";
/// Smaller cleanup model for slow machines.
pub const FAST_CLEANUP_MODEL: &str = "unsloth/gemma-3-1b-it-GGUF/gemma-3-1b-it-Q4_K_M.gguf";
/// Vocabulary a fresh config starts with.
pub const DEFAULT_WORDS: [&str; 5] = ["Dewansh", "Storm", "Hark", "Moonshine", "Wispr Flow"];
/// Heard → meant replacements a fresh config starts with.
pub const DEFAULT_REPLACE: [(&str, &str); 3] = [
    ("Divange", "Dewansh"),
    ("Devansh", "Dewansh"),
    ("Mool Shah", "Moonshine"),
];

pub(crate) fn toml_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The commented config a new install starts with.
pub fn default_toml() -> String {
    let words = DEFAULT_WORDS
        .iter()
        .map(|w| toml_str(w))
        .collect::<Vec<_>>()
        .join(", ");
    let replace = DEFAULT_REPLACE
        .iter()
        .map(|(h, m)| format!("{} = {}", toml_str(h), toml_str(m)))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        r##"# Hark configuration. Delete a line to fall back to its default.

[engine]
# whistle | moonshine-tiny | moonshine-base | whisper-tiny | whisper-base   (`hark bench` compares them)
name = "{DEFAULT_ENGINE}"
threads = 0          # 0 = automatic
language = "en"

[audio]
device = ""          # "" = system default input. Otherwise an index or part of the name (see `hark devices`).

[vad]
threshold_db = 9     # how far above the background noise counts as speech. Raise it in a noisy room.
floor_db = -55       # never treat anything quieter than this as speech
min_speech_ms = 200  # ignore blips shorter than this
silence_ms = 600     # this much quiet ends a chunk
max_chunk_s = 15     # split long monologues at about this length
preroll_ms = 300     # keep this much audio from just before speech starts

[storage]
dir = ""             # "" = the platform data directory
keep_audio = true    # save each session's audio (audio.wav) next to its transcript, to re-run other engines later

[vocabulary]
# Names and jargon to expect. Engines that support it are biased toward these spellings.
words = [{words}]

[vocabulary.replace]
# Heard = meant, fixed in every engine's output. Case-insensitive, whole words only.
{replace}

[cleanup]
# A local LLM tidies each segment after the engine: punctuation, filler words, "Tuesday, no, Wednesday",
# misheard vocabulary words. The engine's text is always kept next to the cleaned one. Off by default.
backend = "off"      # off | llama (in-process) | server (OpenAI-compatible, local only)
model = ""           # llama: GGUF path or org/repo/file.gguf, e.g. "{DEFAULT_CLEANUP_MODEL}"
remove_fillers = true # drop um, uh, er, ah, hmm before anything else; works with backend = "off"
url = ""             # server: e.g. "http://127.0.0.1:11434/v1" (Ollama) or "http://127.0.0.1:8080/v1" (llama.cpp)

[shortcut]
key = "{DEFAULT_KEY}" # the key to hold (or press) to dictate
mode = "hold"        # hold | toggle
auto_stop_s = 4      # toggle mode: finish after this many seconds of silence once you have spoken (0 = off)
paste_last = "ctrl+option+v" # insert the last dictation again; "off" turns it off

[behaviour]
after = "insert"     # insert (type it right away, with undo) | review (fn inserts, esc discards)
undo_seconds = 5     # how long esc can undo an insert
first_run_done = false # set once the welcome flow has been finished

[captions]
position = "bottom"  # bottom | top | corner | compact
corner = "left"      # left | right (when position = "corner")
align = "center"     # left | center | right
size = 20            # text size in points
lines = 2            # how many lines of captions to show
background = 0.8     # backdrop opacity, 0 to 1
line_gap = 0         # points between caption lines, 0 to 16
text_color = "#FFFFFF"       # caption text colour, #RRGGBB
background_color = "#080808" # caption backdrop colour, #RRGGBB

[memory]
load = "on_talk"     # on_talk (load models when you start talking) | always (keep them loaded)
unload_after_s = 120 # free the models after this long without dictation

[history]
keep_days = 30       # 0 = don't keep, -1 = forever
keep_audio = true    # keep each session's audio next to its transcript

[app]
open_at_login = true # start Hark when you log in
start_sound = false  # play a quiet sound when listening starts

[updates]
auto_check = true    # look for a new Hark release now and then (only github.com is contacted)
"##
    )
}
