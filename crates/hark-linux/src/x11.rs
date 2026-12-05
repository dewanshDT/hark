//! The X11 path: `XGrabKey` for the hotkey (KeyPress and KeyRelease both arrive, so hold works)
//! and XTest for typing. Also what XWayland clients see, but XGrabKey cannot see keys pressed
//! while a native Wayland window has focus: on Wayland use the portal or `dictate` commands.

use std::sync::mpsc::Sender;
use std::thread::JoinHandle;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, KeyButMask, ModMask};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use crate::{Edge, Error, Result};

const KEY_PRESS: u8 = 2;
const KEY_RELEASE: u8 = 3;

/// Keysym values of the keys Hark can grab here.
pub mod sym {
    /// `space`.
    pub const SPACE: u32 = 0x0020;
    /// `F13`.
    pub const F13: u32 = 0xFFCA;
}

/// A grabbed key. Dropping it ungrabs and stops the thread on the next event.
pub struct X11Hotkey {
    _thread: JoinHandle<()>,
}

fn keycode_of(conn: &RustConnection, keysym: u32) -> Result<u8> {
    let setup = conn.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let map = conn
        .get_keyboard_mapping(min, max - min + 1)
        .map_err(Error::sys)?
        .reply()
        .map_err(Error::sys)?;
    let per = map.keysyms_per_keycode as usize;
    map.keysyms
        .chunks(per)
        .position(|syms| syms.contains(&keysym))
        .map(|i| min + i as u8)
        .ok_or_else(|| Error::System(format!("no key for keysym {keysym:#x}")))
}

/// Grabs `keysym` with `modifiers` (X11 mask: shift 1, control 4, mod1/alt 8, mod4/super 64)
/// on the root window and forwards both edges.
pub fn grab(keysym: u32, modifiers: u16, tx: Sender<Edge>) -> Result<X11Hotkey> {
    let (conn, screen) = RustConnection::connect(None).map_err(Error::sys)?;
    let root = conn.setup().roots[screen].root;
    let code = keycode_of(&conn, keysym)?;
    // NumLock (mod2) and CapsLock must not stop the grab matching.
    for extra in [0u16, 2, 0x10, 0x12] {
        conn.grab_key(
            false,
            root,
            ModMask::from(modifiers | extra),
            code,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        )
        .map_err(Error::sys)?
        .check()
        .map_err(|e| Error::System(format!("XGrabKey refused (key in use?): {e}")))?;
    }
    conn.flush().map_err(Error::sys)?;
    let thread = std::thread::spawn(move || {
        let mut down = false;
        while let Ok(event) = conn.wait_for_event() {
            let edge = match event {
                Event::KeyPress(e) if e.detail == code => Edge::Down,
                // Auto-repeat shows up as a release immediately followed by a press with the
                // same timestamp; the pending-event peek below drops that pair.
                Event::KeyRelease(e) if e.detail == code => {
                    if let Ok(Some(Event::KeyPress(next))) = conn.poll_for_event()
                        && next.detail == code
                        && next.time == e.time
                    {
                        continue;
                    }
                    Edge::Up
                }
                _ => continue,
            };
            if (edge == Edge::Down) == down {
                continue;
            }
            down = edge == Edge::Down;
            if tx.send(edge).is_err() {
                break;
            }
        }
    });
    let _ = KeyButMask::from(0u16);
    Ok(X11Hotkey { _thread: thread })
}

/// Types `text` with XTest. Each distinct character gets a keycode that has no keysym, so the
/// mapping holds the whole chunk while the key events are sent and clients that read it late
/// still decode every character; the mapping is cleared afterwards.
pub fn type_text(text: &str) -> Result<()> {
    let (conn, screen) = RustConnection::connect(None).map_err(Error::sys)?;
    let root = conn.setup().roots[screen].root;
    let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn
        .get_keyboard_mapping(min, max - min + 1)
        .map_err(Error::sys)?
        .reply()
        .map_err(Error::sys)?;
    let per = map.keysyms_per_keycode as usize;
    let free: Vec<u8> = map
        .keysyms
        .chunks(per)
        .enumerate()
        .filter(|(_, syms)| syms.iter().all(|s| *s == 0))
        .map(|(i, _)| min + i as u8)
        .collect();
    if free.is_empty() {
        return Err(Error::Unavailable("no unused keycode to type with".into()));
    }
    let sync = |c: &RustConnection| -> Result<()> {
        c.flush().map_err(Error::sys)?;
        c.get_input_focus()
            .map_err(Error::sys)?
            .reply()
            .map_err(Error::sys)?;
        Ok(())
    };
    let chars: Vec<char> = text.chars().collect();
    for chunk in chars.chunks(free.len()) {
        let mut distinct: Vec<char> = Vec::new();
        for c in chunk {
            if !distinct.contains(c) && distinct.len() < free.len() {
                distinct.push(*c);
            }
        }
        for (c, code) in distinct.iter().zip(&free) {
            let sym = match c {
                '\n' => 0xFF0D,
                '\t' => 0xFF09,
                c if (*c as u32) < 0x100 => *c as u32,
                c => 0x0100_0000 + *c as u32,
            };
            // Filling every column keeps the server from reading a lone letter as a lower/upper pair.
            conn.change_keyboard_mapping(1, *code, per as u8, &vec![sym; per])
                .map_err(Error::sys)?;
        }
        sync(&conn)?;
        for c in chunk {
            let Some(i) = distinct.iter().position(|d| d == c) else {
                continue;
            };
            for ty in [KEY_PRESS, KEY_RELEASE] {
                conn.xtest_fake_input(ty, free[i], 0, root, 0, 0, 0)
                    .map_err(Error::sys)?;
            }
        }
        sync(&conn)?;
        std::thread::sleep(std::time::Duration::from_millis(60));
        for code in free.iter().take(distinct.len()) {
            conn.change_keyboard_mapping(1, *code, per as u8, &vec![0; per])
                .map_err(Error::sys)?;
        }
        sync(&conn)?;
    }
    Ok(())
}

fn keycode_for(conn: &RustConnection, keysym: u32) -> Result<u8> {
    keycode_of(conn, keysym)
}

/// Presses the keys of `keysyms` in order with XTest, then releases them in reverse. For tests.
pub fn fake_chord(keysyms: &[u32]) -> Result<()> {
    let (conn, screen) = RustConnection::connect(None).map_err(Error::sys)?;
    let root = conn.setup().roots[screen].root;
    let codes = keysyms
        .iter()
        .map(|s| keycode_for(&conn, *s))
        .collect::<Result<Vec<_>>>()?;
    for c in &codes {
        conn.xtest_fake_input(KEY_PRESS, *c, 0, root, 0, 0, 0)
            .map_err(Error::sys)?;
    }
    for c in codes.iter().rev() {
        conn.xtest_fake_input(KEY_RELEASE, *c, 0, root, 0, 0, 0)
            .map_err(Error::sys)?;
    }
    conn.flush().map_err(Error::sys)?;
    conn.get_input_focus()
        .map_err(Error::sys)?
        .reply()
        .map_err(Error::sys)?;
    Ok(())
}

/// Opens a window, takes focus and returns the text typed into it within `timeout` (stops early
/// at `want` characters). Test counterpart of [`type_text`].
pub fn run_sink(timeout: std::time::Duration, want: usize) -> Result<String> {
    use x11rb::protocol::xproto::{CreateWindowAux, EventMask, InputFocus, WindowClass};
    let (conn, screen) = RustConnection::connect(None).map_err(Error::sys)?;
    let root = conn.setup().roots[screen].root;
    let win = conn.generate_id().map_err(Error::sys)?;
    conn.create_window(
        0,
        win,
        root,
        0,
        0,
        200,
        100,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS),
    )
    .map_err(Error::sys)?;
    conn.map_window(win).map_err(Error::sys)?;
    conn.set_input_focus(InputFocus::POINTER_ROOT, win, 0u32)
        .map_err(Error::sys)?;
    conn.flush().map_err(Error::sys)?;
    eprintln!("ready");
    let setup = conn.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let until = std::time::Instant::now() + timeout;
    let mut typed = String::new();
    while std::time::Instant::now() < until && typed.chars().count() < want {
        let Some(event) = conn.poll_for_event().map_err(Error::sys)? else {
            std::thread::sleep(std::time::Duration::from_millis(5));
            continue;
        };
        if let Event::KeyPress(e) = event {
            let map = conn
                .get_keyboard_mapping(min, max - min + 1)
                .map_err(Error::sys)?
                .reply()
                .map_err(Error::sys)?;
            let per = map.keysyms_per_keycode as usize;
            let sym = map.keysyms[(e.detail - min) as usize * per];
            let c = match sym {
                0xFF0D => Some('\n'),
                0xFF09 => Some('\t'),
                s if s >= 0x0100_0000 => char::from_u32(s - 0x0100_0000),
                s => char::from_u32(s),
            };
            typed.extend(c);
        }
    }
    let _ = KeyButMask::from(0u16);
    Ok(typed)
}
