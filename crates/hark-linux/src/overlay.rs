//! The caption overlay on Wayland. With `wlr-layer-shell` (Hyprland, sway, KDE, river, niri) the
//! plan is drawn into an `ARGB8888` shm buffer on the overlay layer: no keyboard focus, and an
//! input region that covers only the buttons. Without it (GNOME) the same buffer goes into a
//! plain `xdg_toplevel`, which the user can pin above other windows.
//!
//! [`run_sink`] is the test counterpart: a toplevel that takes keyboard focus and records the
//! text it is sent, to verify insertion end to end.

use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use hark_overlay::layout::Plan;
use hark_overlay::soft;
use rustix::event::{PollFd, PollFlags, poll};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{
    KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::xdg::XdgShell;
use smithay_client_toolkit::shell::xdg::window::{
    Window, WindowConfigure, WindowDecorations, WindowHandler,
};
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_registry,
    delegate_seat, delegate_shm, delegate_xdg_shell, delegate_xdg_window, registry_handlers,
};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_keyboard, wl_output, wl_seat, wl_shm, wl_surface};
use wayland_client::{Connection, QueueHandle};

use crate::{Error, Result};

/// Points between the bottom of the screen and the overlay.
pub const BOTTOM_MARGIN: i32 = 104;

/// How the overlay ended up on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// `wlr-layer-shell` overlay layer.
    Layer,
    /// Undecorated-as-possible `xdg_toplevel` (compositors without layer-shell).
    Toplevel,
}

enum Shell {
    Layer(LayerSurface),
    Toplevel(Window),
}

struct App {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    shell: Shell,
    size: (u32, u32),
    pixels: Vec<u8>,
    configured: bool,
    interactive: bool,
    regions: Vec<(i32, i32, i32, i32)>,
    compositor: CompositorState,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    typed: String,
    sink: bool,
}

impl App {
    fn surface(&self) -> &wl_surface::WlSurface {
        match &self.shell {
            Shell::Layer(l) => l.wl_surface(),
            Shell::Toplevel(w) => w.wl_surface(),
        }
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) {
        let (w, h) = self.size;
        let stride = w as i32 * 4;
        let Ok((buffer, canvas)) =
            self.pool
                .create_buffer(w as i32, h as i32, stride, wl_shm::Format::Argb8888)
        else {
            return;
        };
        let n = canvas.len().min(self.pixels.len());
        canvas[..n].copy_from_slice(&self.pixels[..n]);
        let surface = self.surface().clone();
        surface.damage_buffer(0, 0, w as i32, h as i32);
        let _ = buffer.attach_to(&surface);
        if !self.sink && matches!(self.shell, Shell::Layer(_)) {
            let region = Region::new(&self.compositor).ok();
            if let Some(region) = &region {
                for &(x, y, rw, rh) in &self.regions {
                    region.add(x, y, rw, rh);
                }
                surface.set_input_region(Some(region.wl_region()));
            }
        }
        let _ = qh;
        surface.commit();
    }

    fn configured(&mut self, qh: &QueueHandle<Self>) {
        if !self.configured {
            self.configured = true;
            self.draw(qh);
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {}
    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        self.configured(qh);
    }
}

impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {}
    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &Window,
        _: WindowConfigure,
        _: u32,
    ) {
        self.configured(qh);
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        cap: Capability,
    ) {
        eprintln!("seat capability {cap:?}");
        if self.sink && cap == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = self.seats.get_keyboard(qh, &seat, None).ok();
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        _: Capability,
    ) {
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        eprintln!("key {:?} utf8 {:?}", event.keysym, event.utf8);
        if let Some(s) = event.utf8 {
            self.typed.push_str(&s);
        }
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_seat!(App);
delegate_keyboard!(App);
delegate_layer!(App);
delegate_xdg_shell!(App);
delegate_xdg_window!(App);
delegate_registry!(App);

/// Shows `plan` for `hold`, then removes it. `scale` is device pixels per point (integer
/// scales only: the buffer scale follows the output). Returns which surface kind was used.
pub fn show(plan: &Plan, scale: u32, hold: Duration) -> Result<Surface> {
    let state = soft::State {
        scale: scale as f32,
        ..soft::State::default()
    };
    let raster = soft::render(plan, &state).ok_or_else(|| Error::System("empty plan".into()))?;
    let pixels = raster.to_bgra();
    let size = (raster.width, raster.height);
    let regions = plan
        .hits
        .iter()
        .map(|h| {
            (
                h.rect.x as i32,
                h.rect.y as i32,
                h.rect.w.ceil() as i32,
                h.rect.h.ceil() as i32,
            )
        })
        .collect();
    let (mut app, mut queue, surface) = connect(size, pixels, regions, false, scale)?;
    let until = Instant::now() + hold;
    while Instant::now() < until {
        pump(&mut queue, &mut app)?;
    }
    Ok(surface)
}

/// Opens a focusable window and returns everything typed into it within `timeout`, stopping
/// early once `want` characters arrived.
pub fn run_sink(timeout: Duration, want: usize) -> Result<String> {
    let (mut app, mut queue, _) =
        connect((320, 120), vec![0xE0; 320 * 120 * 4], Vec::new(), true, 1)?;
    let until = Instant::now() + timeout;
    while Instant::now() < until && app.typed.chars().count() < want {
        pump(&mut queue, &mut app)?;
    }
    Ok(app.typed)
}

fn pump(queue: &mut wayland_client::EventQueue<App>, app: &mut App) -> Result<()> {
    queue.dispatch_pending(app).map_err(Error::sys)?;
    queue.flush().map_err(Error::sys)?;
    if let Some(guard) = queue.prepare_read() {
        let fd = guard.connection_fd();
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        let wait = rustix::time::Timespec {
            tv_sec: 0,
            tv_nsec: 20_000_000,
        };
        if poll(&mut fds, Some(&wait)).is_ok_and(|n| n > 0) {
            let _ = guard.read();
        }
    }
    queue.dispatch_pending(app).map_err(Error::sys)?;
    Ok(())
}

#[allow(clippy::type_complexity)]
fn connect(
    size: (u32, u32),
    pixels: Vec<u8>,
    regions: Vec<(i32, i32, i32, i32)>,
    sink: bool,
    scale: u32,
) -> Result<(App, wayland_client::EventQueue<App>, Surface)> {
    let conn = Connection::connect_to_env().map_err(Error::sys)?;
    let (globals, mut queue) = registry_queue_init(&conn).map_err(Error::sys)?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).map_err(Error::sys)?;
    let shm = Shm::bind(&globals, &qh).map_err(Error::sys)?;
    let surface = compositor.create_surface(&qh);
    let (w, h) = (size.0 / scale, size.1 / scale);
    let layer_shell = if sink {
        None
    } else {
        LayerShell::bind(&globals, &qh).ok()
    };
    let (shell, kind) = if let Some(ls) = layer_shell {
        let layer = ls.create_layer_surface(&qh, surface, Layer::Overlay, Some("hark"), None);
        layer.set_anchor(Anchor::BOTTOM);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_exclusive_zone(-1);
        layer.set_margin(0, 0, BOTTOM_MARGIN, 0);
        layer.set_size(w, h);
        layer.wl_surface().set_buffer_scale(scale as i32);
        layer.commit();
        (Shell::Layer(layer), Surface::Layer)
    } else {
        let xdg = XdgShell::bind(&globals, &qh).map_err(|_| {
            Error::Unavailable("neither wlr-layer-shell nor xdg-shell is available".into())
        })?;
        let window = xdg.create_window(surface, WindowDecorations::RequestServer, &qh);
        window.set_title("Hark");
        window.set_app_id("dev.dewansh.hark.overlay");
        window.set_min_size(NonZeroU32::new(w).map(|v| (v.get(), h)));
        window.wl_surface().set_buffer_scale(scale as i32);
        window.commit();
        (Shell::Toplevel(window), Surface::Toplevel)
    };
    let pool = SlotPool::new((size.0 * size.1 * 4) as usize, &shm).map_err(Error::sys)?;
    let mut app = App {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        shm,
        pool,
        shell,
        size,
        pixels,
        configured: false,
        interactive: !regions.is_empty(),
        regions,
        compositor,
        keyboard: None,
        typed: String::new(),
        sink,
    };
    queue.roundtrip(&mut app).map_err(Error::sys)?;
    let _ = app.interactive;
    Ok((app, queue, kind))
}
