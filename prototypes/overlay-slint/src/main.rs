mod log;
mod platform;
mod words;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, RenderingState, SharedString, Timer, TimerMode};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use platform::FnEvent;

slint::include_modules!();

const WORD_INTERVAL: Duration = Duration::from_millis(240);
const DEMO_DURATION: Duration = Duration::from_secs(6);

struct Config {
    keep_window: bool,
    renderer: &'static str,
}

struct Session {
    started: Instant,
    shown: usize,
    _ticker: Timer,
}

struct App {
    config: Config,
    ui: Option<Overlay>,
    session: Option<Session>,
    demo_stop: Timer,
    frame_hook: bool,
    pending_trigger: Rc<Cell<Option<Instant>>>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
}

fn parse_config() -> Config {
    let args: Vec<String> = std::env::args().collect();
    let renderer = match args.iter().position(|a| a == "--renderer") {
        Some(i) if args.get(i + 1).map(String::as_str) == Some("software") => "software",
        _ => "femtovg",
    };
    Config {
        keep_window: args.iter().any(|a| a == "--keep-window"),
        renderer,
    }
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn build_overlay(pending: Rc<Cell<Option<Instant>>>) -> (Overlay, bool) {
    let ui = Overlay::new().expect("create overlay window");
    let frame_pending = pending.clone();
    let installed = ui.window().set_rendering_notifier(move |state, _| {
        if let RenderingState::AfterRendering = state
            && let Some(t0) = frame_pending.take()
        {
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            log::line(&format!("fn-down -> first frame visible: {ms:.1} ms"));
            log::line(&format!("fn-down -> first word drawn: {ms:.1} ms"));
        }
    });
    (ui, installed.is_ok())
}

fn render_words(ui: &Overlay, started: Instant, shown: usize) {
    let all: Vec<&str> = words::DEMO.split(' ').collect();
    let lines = words::visible_lines(&all[..shown.min(all.len())]);
    let secs = started.elapsed().as_secs();
    ui.set_chip_text(SharedString::from(format!(
        "Listening {}:{:02} \u{b7} release fn to finish",
        secs / 60,
        secs % 60
    )));
    let first = lines.first().cloned().unwrap_or_default();
    let second = lines.get(1).cloned();
    ui.set_has1(!lines.is_empty());
    ui.set_has2(second.is_some());
    ui.set_head1(first.head.into());
    ui.set_tail1(first.tail.into());
    let second = second.unwrap_or_default();
    ui.set_head2(second.head.into());
    ui.set_tail2(second.tail.into());
}

fn show_overlay(trigger: Instant) {
    with_app(|app| {
        if app.session.is_some() {
            return;
        }
        let ui = match app.ui.take() {
            Some(ui) => ui,
            None => {
                let (ui, hooked) = build_overlay(app.pending_trigger.clone());
                app.frame_hook = hooked;
                ui
            }
        };
        app.pending_trigger.set(Some(trigger));
        let started = Instant::now();
        render_words(&ui, started, 1);
        if let Err(e) = ui.show() {
            log::line(&format!("show failed: {e}"));
            return;
        }
        if !platform::configure_overlay(&ui.window().window_handle()) {
            log::line("could not configure the NSWindow");
        }

        let ticker = Timer::default();
        ticker.start(TimerMode::Repeated, WORD_INTERVAL, || {
            with_app(|app| {
                let (Some(ui), Some(session)) = (&app.ui, &mut app.session) else {
                    return;
                };
                session.shown += 1;
                render_words(ui, session.started, session.shown);
            });
        });
        app.ui = Some(ui);
        app.session = Some(Session {
            started,
            shown: 1,
            _ticker: ticker,
        });

        let pending = app.pending_trigger.clone();
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(t0) = pending.take() {
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                log::line(&format!(
                    "fn-down -> first frame (approx, next loop turn): {ms:.1} ms"
                ));
            }
        });
    });
}

fn hide_overlay() {
    with_app(|app| {
        app.demo_stop.stop();
        if app.session.take().is_none() {
            return;
        }
        if let Some(ui) = app.ui.take() {
            let _ = ui.hide();
            if app.config.keep_window {
                app.ui = Some(ui);
            }
        }
    });
}

fn start_demo() {
    show_overlay(Instant::now());
    with_app(|app| {
        app.demo_stop
            .start(TimerMode::SingleShot, DEMO_DURATION, hide_overlay)
    });
}

fn waveform_icon() -> Icon {
    const SIZE: u32 = 36;
    const HEIGHTS: [u32; 7] = [8, 16, 26, 32, 22, 12, 6];
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for (i, h) in HEIGHTS.iter().enumerate() {
        let x0 = 3 + i as u32 * 5;
        for x in x0..x0 + 3 {
            for y in (SIZE - h) / 2..(SIZE + h) / 2 {
                let at = ((y * SIZE + x) * 4) as usize;
                rgba[at..at + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE).expect("icon")
}

fn install_tray(renderer: &str) {
    let demo = MenuItem::new("Show captions (demo)", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let title = MenuItem::new(format!("Hark prototype (Slint, {renderer})"), false, None);
    let menu = Menu::new();
    menu.append_items(&[&title, &PredefinedMenuItem::separator(), &demo, &quit])
        .expect("menu");

    let demo_id: MenuId = demo.id().clone();
    let quit_id: MenuId = quit.id().clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let demo_id = demo_id.clone();
        let quit_id = quit_id.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if event.id == demo_id {
                start_demo();
            } else if event.id == quit_id {
                let _ = slint::quit_event_loop();
            }
        });
    }));

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon(waveform_icon())
        .with_icon_as_template(true)
        .with_tooltip("Hark prototype")
        .build()
        .expect("tray icon");
    TRAY.with(|t| *t.borrow_mut() = Some(tray));
}

fn main() {
    let config = parse_config();
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name(config.renderer.into())
        .select()
        .expect("select slint backend");

    log::line(&format!(
        "overlay-slint starting (renderer={}, keep_window={})",
        config.renderer, config.keep_window
    ));
    let renderer = config.renderer;
    APP.with(|cell| {
        *cell.borrow_mut() = Some(App {
            config,
            ui: None,
            session: None,
            demo_stop: Timer::default(),
            frame_hook: false,
            pending_trigger: Rc::new(Cell::new(None)),
        });
    });

    Timer::single_shot(Duration::ZERO, move || {
        platform::set_accessory_policy();
        install_tray(renderer);
        let tap = platform::install_fn_tap(|event| {
            let t0 = Instant::now();
            let _ = slint::invoke_from_event_loop(move || match event {
                FnEvent::Down => show_overlay(t0),
                FnEvent::Up => hide_overlay(),
            });
        });
        match tap {
            Ok(()) => log::line("fn key tap installed"),
            Err(e) => log::line(&format!("ERROR: {e}")),
        }
    });

    slint::run_event_loop_until_quit().expect("event loop");
}
