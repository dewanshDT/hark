//! Render a view to pixels with Slint's software renderer, without a display. Used by the
//! visual check and tests. Sets Slint's platform, so do not mix it with [`crate::Overlay`] in one
//! process.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use hark_config::Captions;
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, PhysicalSize};

use crate::model::{self, ViewModel};
use crate::text::InterMeasure;
use crate::ui::{self, OverlayWindow};
use crate::view::View;

/// A rendered image with straight (not premultiplied) alpha.
pub struct Frame {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// `width * height * 4` bytes, top-left first.
    pub rgba: Vec<u8>,
}

struct Headless;

thread_local! {
    static LAST: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
    static PLATFORM_SET: Cell<bool> = const { Cell::new(false) };
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        LAST.with(|l| *l.borrow_mut() = Some(window.clone()));
        Ok(window)
    }
}

fn ensure_platform() {
    PLATFORM_SET.with(|set| {
        if !set.get() {
            slint::platform::set_platform(Box::new(Headless)).expect("slint platform already set");
            set.set(true);
        }
    });
}

/// Draw `view` at `scale` (2.0 for retina) on a transparent background. `showing_original`
/// picks the raw-text variant of the toast and review.
pub fn render(view: &View, cfg: &Captions, showing_original: bool, scale: f32) -> Frame {
    let vm = model::build(view, cfg, showing_original, &InterMeasure);
    render_model(&vm, cfg, scale)
}

/// Like [`render`] for an already built view model.
pub fn render_model(vm: &ViewModel, cfg: &Captions, scale: f32) -> Frame {
    ensure_platform();
    let ui = OverlayWindow::new().expect("create window");
    ui::apply(&ui, vm, cfg, &|_| 1.0);
    ui.show().expect("show");
    let (w, h) = ui::fit(&ui);

    let window = ui.window();
    window.dispatch_event(WindowEvent::ScaleFactorChanged {
        scale_factor: scale,
    });
    let (pw, ph) = ((w * scale).ceil() as u32, (h * scale).ceil() as u32);
    window.set_size(PhysicalSize::new(pw, ph));

    let adapter = LAST
        .with(|l| l.borrow().clone())
        .expect("a window was created");
    let mut buffer = vec![PremultipliedRgbaColor::default(); (pw * ph) as usize];
    adapter.draw_if_needed(|renderer| {
        renderer.render(&mut buffer, pw as usize);
    });

    let rgba = buffer
        .iter()
        .flat_map(|p| {
            let a = u32::from(p.alpha);
            let straight = |c: u8| {
                (u32::from(c) * 255 + a / 2)
                    .checked_div(a)
                    .map_or(0, |v| v.min(255) as u8)
            };
            [
                straight(p.red),
                straight(p.green),
                straight(p.blue),
                p.alpha,
            ]
        })
        .collect();
    Frame {
        width: pw,
        height: ph,
        rgba,
    }
}
