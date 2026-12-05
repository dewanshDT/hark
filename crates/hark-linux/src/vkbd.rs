//! Text insertion on wlroots-style compositors (Hyprland, sway, river, niri, Wayfire) through
//! `zwp_virtual_keyboard_v1`: upload a keymap that holds the text's characters, then press and
//! release their keys. The focused client decodes the keysyms, so any Unicode types.

use std::io::Write;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

use crate::keymap;
use crate::{Error, Result};

const XKB_V1: u32 = 1;
const KEY_PRESSED: u32 = 1;
const KEY_RELEASED: u32 = 0;
const SETTLE: Duration = Duration::from_millis(15);

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

macro_rules! ignore {
    ($($ty:ty),*) => {$(
        impl Dispatch<$ty, ()> for State {
            fn event(
                _: &mut Self,
                _: &$ty,
                _: <$ty as wayland_client::Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}
ignore!(
    wl_seat::WlSeat,
    ZwpVirtualKeyboardManagerV1,
    ZwpVirtualKeyboardV1
);

/// A connection holding one virtual keyboard.
pub struct VirtualKeyboard {
    queue: EventQueue<State>,
    keyboard: ZwpVirtualKeyboardV1,
    start: Instant,
}

impl VirtualKeyboard {
    /// Connects to the compositor in `WAYLAND_DISPLAY` and creates the keyboard.
    pub fn connect() -> Result<Self> {
        let conn = Connection::connect_to_env().map_err(Error::sys)?;
        let (globals, queue) = registry_queue_init::<State>(&conn).map_err(Error::sys)?;
        let qh = queue.handle();
        let seat: wl_seat::WlSeat = globals
            .bind(&qh, 1..=1, ())
            .map_err(|_| Error::Unavailable("no wl_seat".into()))?;
        let manager: ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ()).map_err(|_| {
            Error::Unavailable("compositor lacks zwp_virtual_keyboard_manager_v1".into())
        })?;
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());
        Ok(Self {
            queue,
            keyboard,
            start: Instant::now(),
        })
    }

    fn now(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    fn flush(&mut self) -> Result<()> {
        self.queue.roundtrip(&mut State).map_err(Error::sys)?;
        Ok(())
    }

    /// Uploads a keymap without pressing anything, so a compositor that had no keyboard has one
    /// ready for the clients that bind to it.
    pub fn prime(&mut self) -> Result<()> {
        if let Some(chunk) = keymap::chunks("a").first() {
            self.upload(&chunk.keymap)?;
        }
        Ok(())
    }

    fn upload(&mut self, keymap: &str) -> Result<()> {
        let fd = memfd_create("hark-keymap", MemfdFlags::CLOEXEC).map_err(Error::sys)?;
        let mut file = std::fs::File::from(fd);
        file.write_all(keymap.as_bytes()).map_err(Error::sys)?;
        file.write_all(&[0]).map_err(Error::sys)?;
        self.keyboard
            .keymap(XKB_V1, file.as_fd(), keymap.len() as u32 + 1);
        self.keyboard.modifiers(0, 0, 0, 0);
        self.flush()
    }

    /// Types `text` into the focused client.
    pub fn type_text(&mut self, text: &str) -> Result<()> {
        for chunk in keymap::chunks(text) {
            self.upload(&chunk.keymap)?;
            std::thread::sleep(SETTLE);
            for key in &chunk.keys {
                self.keyboard.key(self.now(), *key, KEY_PRESSED);
                self.keyboard.key(self.now(), *key, KEY_RELEASED);
            }
            self.flush()?;
            std::thread::sleep(SETTLE);
        }
        Ok(())
    }
}

impl Drop for VirtualKeyboard {
    fn drop(&mut self) {
        self.keyboard.destroy();
        let _ = self.flush();
    }
}
