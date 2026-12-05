//! Manual and CI probe for the Linux backends. Never touches anything unless asked; run it
//! inside a nested or headless compositor, or on a session you own.

use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use hark_config::{CaptionAlign, CaptionCorner, CaptionPosition, Captions};
use hark_linux::{Edge, Session, focus, overlay, portal, tray, vkbd, x11};
use hark_overlay::layout::layout;
use hark_overlay::model;
use hark_overlay::text::InterMeasure;
use hark_overlay::{Caption, View};

#[derive(Parser)]
#[command(name = "hark-linux-probe")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Print the session type and which backends answer.
    Doctor,
    /// Type text through the virtual keyboard (Wayland) or XTest (X11).
    Type {
        text: String,
        /// Wait after creating the keyboard, for compositors that had none before.
        #[arg(long, default_value_t = 0)]
        settle_ms: u64,
    },
    /// Hold a virtual keyboard open, so the seat has one before clients bind (headless tests).
    Hold {
        #[arg(long, default_value_t = 20)]
        seconds: u64,
    },
    /// Open a focusable window and print what is typed into it.
    Sink {
        #[arg(long, default_value_t = 10)]
        seconds: u64,
        #[arg(long, default_value_t = 1000)]
        want: usize,
    },
    /// Show the caption overlay.
    Overlay {
        #[arg(long, default_value_t = 5)]
        seconds: u64,
        #[arg(long, default_value_t = 1)]
        scale: u32,
    },
    /// Bind a portal shortcut and print its edges.
    Portal {
        #[arg(long, default_value = "CTRL+ALT+space")]
        trigger: String,
        #[arg(long, default_value_t = 30)]
        seconds: u64,
    },
    /// Grab an X11 key (F13 or ctrl+alt+space) and print its edges.
    X11Hotkey {
        #[arg(long, default_value_t = 30)]
        seconds: u64,
    },
    /// Draw the overlay over a coloured backdrop into a PNG, without any display.
    Png { out: std::path::PathBuf },
    /// Grab ctrl+alt+space, fake-press it with XTest and check both edges arrive (X11 only).
    X11Selftest,
    /// Open an X11 window and print what is typed into it (X11 only).
    X11Sink {
        #[arg(long, default_value_t = 10)]
        seconds: u64,
        #[arg(long, default_value_t = 1000)]
        want: usize,
    },
    /// Run an agent-like idle loop (hotkey grab where X11 is available, tray) and print memory.
    Idle {
        #[arg(long, default_value_t = 10)]
        seconds: u64,
    },
    /// Serve a StatusNotifierWatcher on the session bus, so the tray works under a bare bus.
    MockWatcher {
        #[arg(long, default_value_t = 60)]
        seconds: u64,
    },
    /// Show a tray icon.
    Tray {
        #[arg(long, default_value_t = 30)]
        seconds: u64,
    },
}

struct Watcher;

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, _service: String) {}

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

fn print_memory() {
    if let Ok(text) = std::fs::read_to_string("/proc/self/smaps_rollup") {
        for line in text
            .lines()
            .filter(|l| l.starts_with("Rss") || l.starts_with("Pss"))
        {
            println!("{line}");
        }
    }
}

fn captions() -> Captions {
    Captions {
        position: CaptionPosition::Bottom,
        corner: CaptionCorner::Left,
        align: CaptionAlign::Center,
        size: 20,
        lines: 2,
        background: 0.8,
        line_gap: 0,
        text_color: "#FFFFFF".into(),
        background_color: "#080808".into(),
    }
}

fn plan() -> hark_overlay::layout::Plan {
    let cfg = captions();
    let view = View::Listening {
        elapsed: Duration::from_secs(3),
        warming: false,
        toggle: false,
        shortcut: "ctrl+alt+space".into(),
        app: Some("foot".into()),
        caption: Caption {
            text: "So I think we should ship the Linux build on Friday".into(),
            stable_words: 8,
        },
    };
    let vm = model::build(&view, &cfg, false, &InterMeasure);
    layout(&vm, &cfg, &InterMeasure)
}

fn type_text(text: &str, settle_ms: u64) -> Result<()> {
    match Session::detect() {
        Session::Wayland => {
            let mut kb = vkbd::VirtualKeyboard::connect()?;
            std::thread::sleep(Duration::from_millis(settle_ms));
            kb.type_text(text)?;
        }
        Session::X11 => x11::type_text(text)?,
        Session::None => bail!("no WAYLAND_DISPLAY or DISPLAY"),
    }
    Ok(())
}

fn edges(rx: mpsc::Receiver<Edge>, seconds: u64) {
    let end = std::time::Instant::now() + Duration::from_secs(seconds);
    while let Some(left) = end.checked_duration_since(std::time::Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(e) => println!("{e:?}"),
            Err(_) => break,
        }
    }
}

fn write_png(out: &std::path::Path) -> Result<()> {
    let state = hark_overlay::soft::State {
        scale: 2.0,
        ..Default::default()
    };
    let raster = hark_overlay::soft::render(&plan(), &state).context("render")?;
    let (rw, w, h) = (
        raster.width as usize,
        raster.width as usize + 80,
        raster.height as usize + 80,
    );
    let mut rgb = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let t = x as f32 / w as f32;
            let px = [
                (220.0 - 150.0 * t) as u8,
                (90.0 + 60.0 * t) as u8,
                (60.0 + 150.0 * t) as u8,
            ];
            rgb[(y * w + x) * 3..][..3].copy_from_slice(&px);
        }
    }
    for (i, p) in raster.rgba.chunks(4).enumerate() {
        let (x, y) = (i % rw + 40, i / rw + 40);
        let a = u32::from(p[3]);
        let dst = &mut rgb[(y * w + x) * 3..][..3];
        for (d, s) in dst.iter_mut().zip(&p[..3]) {
            *d = (u32::from(*s) + u32::from(*d) * (255 - a) / 255).min(255) as u8;
        }
    }
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(out)?),
        w as u32,
        h as u32,
    );
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Cmd::Doctor => {
            println!("session: {:?}", Session::detect());
            println!("portal GlobalShortcuts: {:?}", portal::version());
            println!("hyprland focus: {:?}", focus::hyprland());
        }
        Cmd::Hold { seconds } => {
            let mut kb = vkbd::VirtualKeyboard::connect()?;
            kb.prime()?;
            std::thread::sleep(Duration::from_secs(seconds));
        }
        Cmd::Type { text, settle_ms } => type_text(&text, settle_ms)?,
        Cmd::Sink { seconds, want } => {
            let got = overlay::run_sink(Duration::from_secs(seconds), want)?;
            println!("{got}");
        }
        Cmd::Overlay { seconds, scale } => {
            let kind = overlay::show(&plan(), scale, Duration::from_secs(seconds))?;
            println!("surface: {kind:?}");
            print_memory();
        }
        Cmd::Portal { trigger, seconds } => {
            let (tx, rx) = mpsc::channel();
            let _hotkey =
                portal::start("dictate", "Hold to dictate", &trigger, tx).context("portal bind")?;
            println!("bound; waiting for edges");
            edges(rx, seconds);
        }
        Cmd::X11Hotkey { seconds } => {
            let (tx, rx) = mpsc::channel();
            let _hotkey = x11::grab(x11::sym::SPACE, 4 | 8, tx)?;
            println!("grabbed ctrl+alt+space");
            edges(rx, seconds);
        }
        Cmd::Png { out } => write_png(&out)?,
        Cmd::X11Selftest => {
            let (tx, rx) = mpsc::channel();
            let _hotkey = x11::grab(x11::sym::SPACE, 4 | 8, tx)?;
            x11::fake_chord(&[0xFFE3, 0xFFE9, x11::sym::SPACE])?;
            let got: Vec<Edge> = rx.iter().take(2).collect();
            println!("{got:?}");
            if got != [Edge::Down, Edge::Up] {
                bail!("expected Down then Up");
            }
        }
        Cmd::X11Sink { seconds, want } => {
            println!("{}", x11::run_sink(Duration::from_secs(seconds), want)?);
        }
        Cmd::Idle { seconds } => {
            let (tx, _rx) = mpsc::channel();
            let _hotkey = x11::grab(x11::sym::SPACE, 4 | 8, tx).ok();
            let _tray = tray::spawn(16, vec![0xFF; 16 * 16 * 4], |_| {}).ok();
            std::thread::sleep(Duration::from_secs(seconds));
            print_memory();
        }
        Cmd::MockWatcher { seconds } => {
            let _conn = zbus::blocking::connection::Builder::session()?
                .name("org.kde.StatusNotifierWatcher")?
                .serve_at("/StatusNotifierWatcher", Watcher)?
                .build()?;
            std::thread::sleep(Duration::from_secs(seconds));
        }
        Cmd::Tray { seconds } => {
            let size = 16;
            let mut argb = Vec::new();
            for _ in 0..size * size {
                argb.extend_from_slice(&[0xFF, 0xE5, 0x3E, 0x3E]);
            }
            let handle = tray::spawn(size, argb, |a| println!("{a:?}"))?;
            println!("tray up");
            std::thread::sleep(Duration::from_secs(seconds));
            handle.shutdown();
        }
    }
    Ok(())
}
