//! The macOS overlay: a borderless panel whose content is a tree of Core Animation layers.
//! Drawing through layers keeps the window's alpha, which softbuffer's CoreGraphics backend drops.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::Instant;

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};

use crate::layout::{Hit, Item, Plan, Pulse, RectItem, Rgba, TextItem};
use crate::placement;
use crate::platform;
use crate::surface::{Draw, Pointer, Surface};
use crate::text::{self, Weight};
use crate::tokens;
use crate::view::View;

pub mod ffi;
mod layers;

use ffi::{CgRect, Point};
use layers::{Layer, cg_rect, disable_actions};

const TEXT_SLACK: f32 = 4.0;

fn font(weight: Weight) -> *mut c_void {
    static FONTS: OnceLock<[usize; 3]> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        [Weight::Regular, Weight::Medium, Weight::SemiBold].map(|w| {
            let data = text::font_bytes(w);
            unsafe {
                let provider = ffi::CGDataProviderCreateWithData(
                    std::ptr::null_mut(),
                    data.as_ptr().cast(),
                    data.len(),
                    std::ptr::null(),
                );
                let font = ffi::CGFontCreateWithDataProvider(provider);
                ffi::CGDataProviderRelease(provider);
                font as usize
            }
        })
    });
    fonts[weight as usize] as *mut c_void
}

fn pulse_range(p: Pulse) -> (f64, f64, f64) {
    match p {
        Pulse::Dot => (0.35, 1.0, 0.0),
        Pulse::Dots(phase) => (
            0.25,
            1.0,
            f64::from(phase) * f64::from(tokens::PULSE_SECONDS),
        ),
    }
}

fn start_pulse(layer: &Layer, p: Pulse) {
    let (lo, hi, phase) = pulse_range(p);
    layer.animate_opacity(
        "pulse",
        lo,
        hi,
        f64::from(tokens::PULSE_SECONDS) / 2.0,
        true,
        phase,
    );
}

struct Node {
    item: Item,
    layer: Layer,
    height: f32,
}

fn same_kind(a: &Item, b: &Item) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// The layers of one overlay, diffed against the plan so a live caption touches only what moved.
struct Tree {
    root: Layer,
    nodes: Vec<Node>,
    scale: f64,
    hovered: Option<usize>,
}

impl Tree {
    fn new(root: Layer, scale: f64) -> Self {
        Self {
            root,
            nodes: Vec::new(),
            scale,
            hovered: None,
        }
    }

    fn rect_fill(&self, r: &RectItem) -> Rgba {
        match (r.hit, r.hover) {
            (Some(h), Some(c)) if self.hovered == Some(h) => c,
            _ => r.fill,
        }
    }

    fn style(&self, layer: &Layer, item: &Item, height: f32) {
        layer.set_scale(self.scale);
        match item {
            Item::Rect(r) => {
                layer.set_frame(cg_rect(r.rect, height));
                layer.set_fill(self.rect_fill(r));
                layer.set_radius(r.radius);
                layer.set_border(r.border);
            }
            Item::Text(t) => {
                let mut rect = t.rect;
                if !t.center {
                    rect.w += TEXT_SLACK;
                }
                layer.set_frame(cg_rect(rect, height));
                layer.set_text(&t.text, t.size, font(t.weight), t.color, t.center);
            }
            Item::Check(c) => {
                layer.set_frame(cg_rect(c.rect, height));
                layer.set_check(c.rect.w, c.color);
            }
        }
    }

    fn create(&self, item: &Item, height: f32, alpha: &dyn Fn(usize) -> f32) -> Layer {
        let layer = match item {
            Item::Rect(_) => Layer::plain(),
            Item::Text(_) => Layer::text(),
            Item::Check(_) => Layer::shape(),
        };
        self.style(&layer, item, height);
        match item {
            Item::Rect(RectItem { pulse: Some(p), .. })
            | Item::Text(TextItem { pulse: Some(p), .. }) => start_pulse(&layer, *p),
            Item::Text(TextItem { word: Some(i), .. }) if alpha(*i) < 1.0 => layer.animate_opacity(
                "fade-in",
                0.0,
                1.0,
                f64::from(tokens::WORD_FADE_SECONDS),
                false,
                0.0,
            ),
            _ => {}
        }
        self.root.add_sublayer(&layer);
        layer
    }

    fn update(&mut self, plan: &Plan, alpha: &dyn Fn(usize) -> f32) {
        disable_actions(|| {
            let mut keep = 0;
            while keep < plan.items.len()
                && self
                    .nodes
                    .get(keep)
                    .is_some_and(|n| same_kind(&n.item, &plan.items[keep]))
            {
                keep += 1;
            }
            for i in 0..keep {
                let node = &self.nodes[i];
                let item = &plan.items[i];
                if node.item != *item || node.height != plan.height {
                    self.style(&node.layer, item, plan.height);
                    if let (
                        Item::Rect(RectItem { pulse: a, .. }),
                        Item::Rect(RectItem { pulse: b, .. }),
                    )
                    | (
                        Item::Text(TextItem { pulse: a, .. }),
                        Item::Text(TextItem { pulse: b, .. }),
                    ) = (&node.item, item)
                        && a != b
                    {
                        node.layer.remove_animation("pulse");
                        if let Some(p) = b {
                            start_pulse(&node.layer, *p);
                        }
                    }
                    let node = &mut self.nodes[i];
                    node.item = item.clone();
                    node.height = plan.height;
                }
            }
            for stale in self.nodes.drain(keep..) {
                stale.layer.remove_from_superlayer();
            }
            for item in &plan.items[keep..] {
                let layer = self.create(item, plan.height, alpha);
                self.nodes.push(Node {
                    item: item.clone(),
                    layer,
                    height: plan.height,
                });
            }
        });
    }

    fn set_hover(&mut self, hovered: Option<usize>) {
        if self.hovered == hovered {
            return;
        }
        let before = self.hovered;
        self.hovered = hovered;
        disable_actions(|| {
            for node in &self.nodes {
                if let Item::Rect(r) = &node.item
                    && r.hit.is_some()
                    && (r.hit == before || r.hit == hovered)
                {
                    node.layer.set_fill(self.rect_fill(r));
                }
            }
        });
    }

    fn set_fading(&self, fading: bool) {
        disable_actions(|| {
            self.root.remove_animation("fade-out");
            if fading {
                self.root.set_opacity(0.0);
                self.root.animate_opacity(
                    "fade-out",
                    1.0,
                    0.0,
                    f64::from(tokens::FADE_OUT_SECONDS),
                    false,
                    0.0,
                );
            } else {
                self.root.set_opacity(1.0);
            }
        });
    }
}

extern "C" fn no(_this: &AnyObject, _sel: Sel) -> Bool {
    Bool::NO
}

extern "C" fn accepts_first_mouse(_this: &AnyObject, _sel: Sel, _event: &AnyObject) -> Bool {
    Bool::YES
}

extern "C" fn mouse(this: &AnyObject, sel: Sel, event: &AnyObject) {
    let kind = if sel == sel!(mouseDown:) {
        Pointer::Down
    } else if sel == sel!(mouseUp:) {
        Pointer::Up
    } else if sel == sel!(mouseExited:) {
        Pointer::Exit
    } else {
        Pointer::Move
    };
    let (x, y) = unsafe {
        let window_point: Point = msg_send![event, locationInWindow];
        let p: Point = msg_send![this, convertPoint: window_point, fromView: None::<&AnyObject>];
        let bounds: CgRect = msg_send![this, bounds];
        (p.x as f32, (bounds.size.h - p.y) as f32)
    };
    crate::overlay::pointer(kind, x, y);
}

fn view_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut builder =
            ClassBuilder::new(c"HarkOverlayView", class!(NSView)).expect("class name taken");
        unsafe {
            builder.add_method(sel!(isOpaque), no as extern "C" fn(_, _) -> _);
            builder.add_method(sel!(acceptsFirstResponder), no as extern "C" fn(_, _) -> _);
            builder.add_method(sel!(mouseDownCanMoveWindow), no as extern "C" fn(_, _) -> _);
            builder.add_method(
                sel!(acceptsFirstMouse:),
                accepts_first_mouse as extern "C" fn(_, _, _) -> _,
            );
            for s in [
                sel!(mouseDown:),
                sel!(mouseUp:),
                sel!(mouseMoved:),
                sel!(mouseExited:),
            ] {
                builder.add_method(s, mouse as extern "C" fn(_, _, _));
            }
        }
        builder.register()
    })
}

struct Live {
    panel: Retained<AnyObject>,
    _view: Retained<AnyObject>,
    tree: Tree,
    hits: Vec<Hit>,
    frame: (f64, f64, f64, f64),
    interactive: bool,
    down: Option<usize>,
}

/// The Core Animation overlay.
#[derive(Default)]
pub(crate) struct NativeSurface {
    live: Option<Live>,
}

fn cocoa_frame(d: &Draw<'_>) -> (f64, f64, f64, f64) {
    let (w, h) = (f64::from(d.plan.width), f64::from(d.plan.height));
    let (x, y) = platform::screen()
        .map(|s| placement::position(s, (d.plan.width, d.plan.height), d.cfg))
        .map_or((0.0, 0.0), |(x, y)| (f64::from(x), f64::from(y)));
    let primary = platform::mac::primary_height().unwrap_or(0.0);
    (x, primary - y - h, w, h)
}

fn create_live(d: &Draw<'_>, frame: (f64, f64, f64, f64)) -> Live {
    let interactive = d.plan.interactive();
    let rect = CgRect::new(frame.0, frame.1, frame.2, frame.3);
    unsafe {
        let panel = platform::mac::new_panel(rect, interactive);
        let alloc: Allocated<AnyObject> = msg_send![view_class(), alloc];
        let view: Retained<AnyObject> =
            msg_send![alloc, initWithFrame: CgRect::new(0.0, 0.0, frame.2, frame.3)];
        let root = Layer::plain();
        let _: () = msg_send![&*view, setLayer: root.object()];
        let _: () = msg_send![&*view, setWantsLayer: Bool::YES];
        let _: () = msg_send![&*panel, setContentView: &*view];
        let scale: f64 = msg_send![&*panel, backingScaleFactor];

        let area_alloc: Allocated<AnyObject> = msg_send![class!(NSTrackingArea), alloc];
        // mouseEnteredAndExited | mouseMoved | activeAlways | inVisibleRect
        let area: Retained<AnyObject> = msg_send![
            area_alloc,
            initWithRect: CgRect::new(0.0, 0.0, 0.0, 0.0),
            options: 0x1usize | 0x2 | 0x80 | 0x200,
            owner: &*view,
            userInfo: None::<&AnyObject>
        ];
        let _: () = msg_send![&*view, addTrackingArea: &*area];

        Live {
            panel,
            _view: view,
            tree: Tree::new(root, scale),
            hits: Vec::new(),
            frame,
            interactive,
            down: None,
        }
    }
}

impl Surface for NativeSurface {
    fn present(&mut self, d: &Draw<'_>) -> bool {
        let started = Instant::now();
        let frame = cocoa_frame(d);
        let created = self.live.is_none();
        let live = self.live.get_or_insert_with(|| create_live(d, frame));
        live.tree.update(d.plan, d.alpha);
        live.hits.clone_from(&d.plan.hits);
        let interactive = d.plan.interactive();
        unsafe {
            if live.frame != frame {
                let rect = CgRect::new(frame.0, frame.1, frame.2, frame.3);
                let _: () = msg_send![&*live.panel, setFrame: rect, display: Bool::NO];
                live.frame = frame;
            }
            if live.interactive != interactive {
                platform::mac::set_interactive(&live.panel, interactive);
                live.interactive = interactive;
            }
            if created {
                let _: () = msg_send![&*live.panel, orderFrontRegardless];
            }
        }
        tracing::debug!(
            "overlay present: {} layers in {:?}{}",
            live.tree.nodes.len(),
            started.elapsed(),
            if created { " (new window)" } else { "" }
        );
        true
    }

    fn set_fading(&mut self, fading: bool) {
        if let Some(live) = &self.live {
            live.tree.set_fading(fading);
        }
    }

    fn dismiss(&mut self) -> Option<Box<dyn FnOnce()>> {
        let live = self.live.take()?;
        Some(Box::new(move || {
            unsafe {
                let _: () = msg_send![&*live.panel, orderOut: None::<&AnyObject>];
                let _: () = msg_send![&*live.panel, setContentView: None::<&AnyObject>];
                let _: () = msg_send![&*live.panel, close];
            }
            drop(live);
        }))
    }

    fn animates_words(&self) -> bool {
        true
    }

    fn pointer(&mut self, event: Pointer, x: f32, y: f32) -> Option<usize> {
        let live = self.live.as_mut()?;
        let over = live.hits.iter().position(|h| {
            x >= h.rect.x && x < h.rect.x + h.rect.w && y >= h.rect.y && y < h.rect.y + h.rect.h
        });
        match event {
            Pointer::Move => live.tree.set_hover(over),
            Pointer::Exit => live.tree.set_hover(None),
            Pointer::Down => live.down = over,
            Pointer::Up => {
                let pressed = live.down.take();
                if pressed.is_some() && pressed == over {
                    return pressed;
                }
            }
        }
        None
    }
}

/// Draws `view` into a detached layer tree and reads the pixels back, for the demo and tests.
pub fn snapshot(
    view: &View,
    cfg: &hark_config::Captions,
    showing_original: bool,
    scale: f32,
) -> Option<crate::Frame> {
    use crate::model;
    use crate::text::InterMeasure;

    let vm = model::build(view, cfg, showing_original, &InterMeasure);
    let plan = crate::layout::layout(&vm, cfg, &InterMeasure);
    let (pw, ph) = (
        (plan.width * scale).ceil() as usize,
        (plan.height * scale).ceil() as usize,
    );
    if pw == 0 || ph == 0 {
        return None;
    }
    let root = Layer::plain();
    root.set_frame(CgRect::new(
        0.0,
        0.0,
        f64::from(plan.width),
        f64::from(plan.height),
    ));
    let mut tree = Tree::new(root, f64::from(scale));
    tree.update(&plan, &|_| 1.0);

    let mut data = vec![0u8; pw * ph * 4];
    unsafe {
        let space = ffi::CGColorSpaceCreateDeviceRGB();
        // premultiplied alpha, last
        let ctx = ffi::CGBitmapContextCreate(data.as_mut_ptr().cast(), pw, ph, 8, pw * 4, space, 1);
        ffi::CGColorSpaceRelease(space);
        if ctx.is_null() {
            return None;
        }
        ffi::CGContextScaleCTM(ctx, f64::from(scale), f64::from(scale));
        let _: () = msg_send![tree.root.object(), renderInContext: ctx];
        ffi::CGContextRelease(ctx);
    }
    for px in data.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        if a > 0 && a < 255 {
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Some(crate::Frame {
        width: pw as u32,
        height: ph as u32,
        rgba: data,
    })
}
