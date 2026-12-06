//! The menu bar item: a native menu and the four icons. macOS only; elsewhere [`NullTray`].

use crate::menu::MenuModel;
use crate::ports::Tray;

/// A tray that shows nothing.
#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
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
    use tray_icon::menu::accelerator::Accelerator;
    use tray_icon::menu::{
        CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem,
        Submenu,
    };
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    use crate::icons;
    use crate::menu::{Entry, IconState, MenuAction, MenuModel, same_shape};
    use crate::ports::{Input, Tray};

    const RIPPLE_EVERY: Duration = Duration::from_millis(140);

    enum Row {
        Plain(MenuItem),
        Check(CheckMenuItem),
        Marked(IconMenuItem),
        Sub(Submenu, Vec<Row>),
        Gap,
    }

    struct State {
        tray: TrayIcon,
        model: Option<MenuModel>,
        rows: Vec<Row>,
        icon: IconState,
        frame: usize,
        ripple: Timer,
        #[cfg(windows)]
        light: bool,
    }

    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }

    fn icon(state: IconState, frame: usize) -> (Icon, bool) {
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut img = icons::render(state, frame);
        // The taskbar has no template tinting: a light glyph on a dark taskbar, dark on a light one.
        #[cfg(windows)]
        if img.template {
            let shade = if hark_platform::taskbar_is_light() {
                0
            } else {
                255
            };
            for px in img.rgba.chunks_mut(4) {
                px[..3].fill(shade);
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
                        #[cfg(windows)]
                        light: hark_platform::taskbar_is_light(),
                    });
                }),
                Err(e) => tracing::error!("cannot create the menu bar item: {e}"),
            }
        });
    }

    fn amber_dot() -> tray_icon::menu::Icon {
        const SIZE: u32 = 16;
        let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
        for y in 0..SIZE {
            for x in 0..SIZE {
                let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
                if dx * dx + dy * dy <= 4.5 * 4.5 {
                    let at = ((y * SIZE + x) * 4) as usize;
                    rgba[at..at + 4].copy_from_slice(&[255, 159, 10, 255]);
                }
            }
        }
        tray_icon::menu::Icon::from_rgba(rgba, SIZE, SIZE).expect("the dot is a valid RGBA buffer")
    }

    /// Config-style accelerators name the Mac keys; Windows menus show Ctrl and Alt.
    fn native_accel(a: &str) -> String {
        if cfg!(windows) {
            a.replace("cmd", "ctrl").replace("option", "alt")
        } else {
            a.to_owned()
        }
    }

    fn make_rows(entries: &[Entry], add: &dyn Fn(&dyn IsMenuItem)) -> Vec<Row> {
        entries
            .iter()
            .map(|entry| match entry {
                Entry::Separator => {
                    add(&PredefinedMenuItem::separator());
                    Row::Gap
                }
                Entry::Item {
                    action,
                    label,
                    enabled,
                    checked,
                    highlight,
                    accel,
                } => {
                    let id = action.map_or_else(|| "info".to_owned(), MenuAction::id);
                    let accel = accel
                        .as_deref()
                        .map(native_accel)
                        .and_then(|a| a.parse::<Accelerator>().ok());
                    match (checked, highlight) {
                        (Some(on), _) => {
                            let item = CheckMenuItem::with_id(id, label, *enabled, *on, accel);
                            add(&item);
                            Row::Check(item)
                        }
                        (None, true) => {
                            let item = IconMenuItem::with_id(
                                id,
                                label,
                                *enabled,
                                Some(amber_dot()),
                                accel,
                            );
                            add(&item);
                            Row::Marked(item)
                        }
                        (None, false) => {
                            let item = MenuItem::with_id(id, label, *enabled, accel);
                            add(&item);
                            Row::Plain(item)
                        }
                    }
                }
                Entry::Submenu {
                    label,
                    enabled,
                    items,
                } => {
                    let sub = Submenu::new(label, *enabled);
                    let rows = make_rows(items, &|item| {
                        let _ = sub.append(item);
                    });
                    add(&sub);
                    Row::Sub(sub, rows)
                }
            })
            .collect()
    }

    fn update_rows(rows: &[Row], entries: &[Entry]) {
        for (row, entry) in rows.iter().zip(entries) {
            match (row, entry) {
                (Row::Plain(i), Entry::Item { label, enabled, .. }) => {
                    i.set_text(label);
                    i.set_enabled(*enabled);
                }
                (
                    Row::Check(i),
                    Entry::Item {
                        label,
                        enabled,
                        checked,
                        ..
                    },
                ) => {
                    i.set_text(label);
                    i.set_enabled(*enabled);
                    i.set_checked(checked.unwrap_or(false));
                }
                (Row::Marked(i), Entry::Item { label, enabled, .. }) => {
                    i.set_text(label);
                    i.set_enabled(*enabled);
                }
                (
                    Row::Sub(sub, inner),
                    Entry::Submenu {
                        label,
                        enabled,
                        items,
                    },
                ) => {
                    sub.set_text(label);
                    sub.set_enabled(*enabled);
                    update_rows(inner, items);
                }
                _ => {}
            }
        }
    }

    fn rebuild(st: &mut State, model: &MenuModel) {
        let menu = Menu::new();
        st.rows = make_rows(&model.entries, &|item| {
            let _ = menu.append(item);
        });
        st.tray.set_menu(Some(Box::new(menu)));
    }

    fn apply(model: MenuModel) {
        STATE.with(|s| {
            let mut guard = s.borrow_mut();
            let Some(st) = guard.as_mut() else { return };
            match &st.model {
                Some(old) if same_shape(old, &model) => {
                    // Updating rows in place keeps an open menu from flickering.
                    update_rows(&st.rows, &model.entries);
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
            #[cfg(windows)]
            if st.light != hark_platform::taskbar_is_light() {
                st.light = !st.light;
                set_icon(st);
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
