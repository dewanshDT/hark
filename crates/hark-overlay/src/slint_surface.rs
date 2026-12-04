//! The Slint backend: a software-rendered window for platforms without a native backend.

use hark_config::Captions;
use slint::{ComponentHandle, LogicalPosition};

use crate::overlay;
use crate::placement;
use crate::platform;
use crate::surface::{Draw, Surface};
use crate::ui::{self, OverlayWindow};

#[derive(Default)]
pub(crate) struct SlintSurface {
    window: Option<OverlayWindow>,
    visible: bool,
    size: (f32, f32),
}

fn create_window() -> Option<OverlayWindow> {
    let ui = OverlayWindow::new().ok()?;
    ui.on_button_clicked(|index| {
        if let Ok(index) = usize::try_from(index) {
            overlay::button_pressed(index);
        }
    });
    Some(ui)
}

fn place(ui: &OverlayWindow, size: (f32, f32), cfg: &Captions) {
    if let Some(screen) = platform::screen() {
        let (x, y) = placement::position(screen, size, cfg);
        ui.window().set_position(LogicalPosition::new(x, y));
    }
}

impl Surface for SlintSurface {
    fn present(&mut self, d: &Draw<'_>) -> bool {
        if self.window.is_none() {
            self.window = create_window();
            self.visible = false;
        }
        let Some(ui) = &self.window else {
            tracing::warn!("cannot create the overlay window");
            return false;
        };
        ui.set_fading(false);
        ui::apply(ui, d.vm, d.cfg, d.alpha);
        let mut size = ui::fit(ui);
        if !self.visible {
            let sized = size.0 > 0.0 && size.1 > 0.0;
            if sized {
                place(ui, size, d.cfg);
            }
            if ui.show().is_err() {
                tracing::warn!("cannot show the overlay window");
                return false;
            }
            if !sized {
                size = ui::fit(ui);
                place(ui, size, d.cfg);
            }
            self.visible = true;
            self.size = size;
        } else if size != self.size {
            place(ui, size, d.cfg);
            self.size = size;
        }
        true
    }

    fn refresh(&mut self, d: &Draw<'_>) {
        if let Some(ui) = &self.window {
            ui::apply(ui, d.vm, d.cfg, d.alpha);
        }
    }

    fn set_fading(&mut self, fading: bool) {
        if let Some(ui) = &self.window {
            ui.set_fading(fading);
        }
    }

    fn dismiss(&mut self) -> Option<Box<dyn FnOnce()>> {
        self.visible = false;
        let ui = self.window.take()?;
        Some(Box::new(move || {
            let _ = ui.hide();
            drop(ui);
        }))
    }
}
