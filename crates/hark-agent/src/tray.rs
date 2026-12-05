//! The menu bar item: a native menu and the four icons. macOS only; elsewhere [`NullTray`].

use crate::menu::MenuModel;
use crate::ports::Tray;

/// A tray that shows nothing.
pub struct NullTray;

impl Tray for NullTray {
    fn update(&mut self, _: MenuModel) {}
}

#[cfg(any(target_os = "macos", windows))]
pub use mac::{MacTray, install};

#[cfg(any(target_os = "macos", windows))]
mod mac {
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::sync::mpsc::Sender;
    use std::time::Duration;

    use hark_overlay::event_loop::{self, Timer, TimerMode};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    use crate::icons;
    use crate::menu::{Entry, IconState, MenuAction, MenuModel, same_shape};
    use crate::ports::{Input, Tray};

    const RIPPLE_EVERY: Duration = Duration::from_millis(140);

    struct State {
        tray: TrayIcon,
        model: Option<MenuModel>,
        rows: Vec<Option<MenuItem>>,
        icon: IconState,
        frame: usize,
        ripple: Timer,
    }

    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }

    fn icon(state: IconState, frame: usize) -> (Icon, bool) {
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut img = icons::render(state, frame);
        // The taskbar has no template tinting; the default dark taskbar needs a light glyph.
        #[cfg(windows)]
        if img.template {
            for px in img.rgba.chunks_mut(4) {
                px[..3].fill(255);
            }
        }
        let icon = Icon::from_rgba(img.rgba, icons::SIZE, icons::SIZE)
            .expect("the icon canvas is a valid RGBA buffer");
        (icon, img.template)
    }

    fn set_icon(st: &State) {
        let (icon, template) = icon(st.icon, st.frame);
        #[cfg(target_os = "macos")]
        let result = if template {
            st.tray.set_icon_templated(Some(icon))
        } else {
            st.tray.set_icon(Some(icon))
        };
        #[cfg(not(target_os = "macos"))]
        let result = {
            let _ = template;
            st.tray.set_icon(Some(icon))
        };
        if let Err(e) = result {
            tracing::warn!("cannot set the menu bar icon: {e}");
        }
    }

    /// Creates the menu bar item. Must run on the main thread, inside the event loop.
    pub fn install(tx: Sender<Input>) {
        event_loop::invoke(move || {
            let handler: Arc<dyn Fn(MenuEvent) + Send + Sync> =
                Arc::new(move |event: MenuEvent| {
                    if let Some(action) = MenuAction::from_id(&event.id.0) {
                        let _ = tx.send(Input::Menu(action));
                    }
                });
            MenuEvent::set_event_handler(Some(handler));
            let (first, _) = icon(IconState::Ready, 0);
            let builder = TrayIconBuilder::new()
                .with_menu(Box::new(Menu::new()))
                .with_tooltip("Hark");
            #[cfg(target_os = "macos")]
            let builder = builder.with_icon_templated(first);
            #[cfg(not(target_os = "macos"))]
            let builder = builder.with_icon(first);
            let tray = builder.build();
            match tray {
                Ok(tray) => STATE.with(|s| {
                    *s.borrow_mut() = Some(State {
                        tray,
                        model: None,
                        rows: Vec::new(),
                        icon: IconState::Ready,
                        frame: 0,
                        ripple: Timer::default(),
                    });
                }),
                Err(e) => tracing::error!("cannot create the menu bar item: {e}"),
            }
        });
    }

    fn rebuild(st: &mut State, model: &MenuModel) {
        let menu = Menu::new();
        st.rows.clear();
        for entry in &model.entries {
            match entry {
                Entry::Item {
                    action,
                    label,
                    enabled,
                } => {
                    let id = action.map_or("info", MenuAction::id);
                    let item = MenuItem::with_id(id, label, *enabled, None);
                    let _ = menu.append(&item);
                    st.rows.push(Some(item));
                }
                Entry::Separator => {
                    let _ = menu.append(&PredefinedMenuItem::separator());
                    st.rows.push(None);
                }
            }
        }
        st.tray.set_menu(Some(Box::new(menu)));
    }

    fn apply(model: MenuModel) {
        STATE.with(|s| {
            let mut guard = s.borrow_mut();
            let Some(st) = guard.as_mut() else { return };
            match &st.model {
                Some(old) if same_shape(old, &model) => {
                    // Updating rows in place keeps an open menu from flickering.
                    for (row, entry) in st.rows.iter().zip(&model.entries) {
                        if let (Some(item), Entry::Item { label, enabled, .. }) = (row, entry) {
                            item.set_text(label);
                            item.set_enabled(*enabled);
                        }
                    }
                }
                _ => rebuild(st, &model),
            }
            if st.icon != model.icon || st.model.is_none() {
                st.icon = model.icon;
                st.frame = 0;
                set_icon(st);
                if model.icon == IconState::Working {
                    st.ripple.start(TimerMode::Repeated, RIPPLE_EVERY, || {
                        STATE.with(|s| {
                            if let Some(st) = s.borrow_mut().as_mut() {
                                st.frame += 1;
                                set_icon(st);
                            }
                        });
                    });
                } else {
                    st.ripple.stop();
                }
            }
            st.model = Some(model);
        });
    }

    /// [`Tray`] that forwards to the main thread.
    pub struct MacTray;

    impl Tray for MacTray {
        fn update(&mut self, model: MenuModel) {
            event_loop::invoke(move || apply(model));
        }
    }
}
