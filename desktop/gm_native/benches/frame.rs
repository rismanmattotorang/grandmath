//! Time to draw one frame, for `GM-PERF-1`. Opens a window and plays a scene in which
//! all 2,000 nodes move.
//!
//! The reported time is the work of one frame on the main thread: evaluating the scene,
//! building the picture, and handing it to the graphics driver. It leaves out the wait for
//! the display, and the graphics card's own work, which GPUI does not report.
#![allow(
    clippy::expect_used,
    reason = "a benchmark may stop at the first fault"
)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use gm_native::{Drawing, Fonts, Palette, paint};
use gm_scene::Scene;
use gpui::profiler::{FrameEvent, FrameTimingCollector, set_trace_enabled};
use gpui::{
    AppContext as _, Bounds, Context, IntoElement, Render, Styled as _, TaskExt as _, Window,
    WindowBounds, WindowOptions, canvas, font, px, size,
};
use serde_json::{Value, json};

const NODES: usize = 2_000;
const COLUMNS: usize = 50;
const WARM_UP: usize = 60;
const MEASURED: usize = 600;
const DURATION: u64 = 4_000;

/// Of every 20 nodes: 11 rectangles, 4 circles, 2 paths, 1 arrow, 1 text, 1 formula.
fn node(index: usize) -> Value {
    let (x, y) = (
        (index % COLUMNS) * 19_000 + 20_000,
        (index / COLUMNS) * 15_000,
    );
    let id = format!("n{index}");
    match index % 20 {
        0..=10 => json!({"id": id, "kind": "rect", "x": x, "y": y, "w": 14000, "h": 10000,
            "fill": "teal", "stroke": "ink", "strokeWidth": 1000}),
        11..=14 => json!({"id": id, "kind": "circle", "x": x, "y": y, "r": 5000,
            "fill": "accent", "stroke": "ink", "strokeWidth": 1000}),
        15 | 16 => json!({"id": id, "kind": "path", "x": x, "y": y, "strokeWidth": 1000,
            "points": [[0, 0], [5000, 9000], [10000, 2000], [14000, 9000]], "stroke": "rust"}),
        17 => json!({"id": id, "kind": "arrow", "from": format!("n{}", index - 17),
            "to": format!("n{}", index - 5), "stroke": "ink", "strokeWidth": 1000}),
        18 => json!({"id": id, "kind": "text", "x": x, "y": y, "text": "gcd", "size": 9000}),
        _ => json!({"id": id, "kind": "math", "x": x, "y": y, "text": "a^2+b", "size": 9000}),
    }
}

fn scene() -> Scene {
    let nodes: Vec<Value> = (0..NODES).map(node).collect();
    let tracks: Vec<Value> = nodes
        .iter()
        .map(|node| match node["x"].as_i64() {
            Some(x) => json!({"node": node["id"], "prop": "x", "keys": [
                {"t": 0, "v": x - 15_000}, {"t": DURATION / 2, "v": x + 15_000, "ease": "smooth"},
                {"t": DURATION, "v": x - 15_000, "ease": "smooth"}]}),
            None => json!({"node": node["id"], "prop": "draw", "keys": [
                {"t": 0, "v": 200}, {"t": DURATION, "v": 1000}]}),
        })
        .collect();
    let scene = json!({
        "format": "grandmath.scene", "version": 1, "id": "frame-bench", "title": "Frame bench",
        "canvas": {"w": 1_000_000, "h": 600_000}, "duration": DURATION,
        "source": {"origin": "hand", "status": "illustration"},
        "nodes": nodes, "tracks": tracks,
        "steps": [{"t": 0, "title": "Move"}],
    });
    Scene::from_json(scene.to_string().as_bytes()).expect("the bench scene is valid")
}

struct Player {
    drawing: Arc<Drawing>,
    started: Instant,
    timings: FrameTimingCollector,
    drawn: Option<Duration>,
    /// For each frame: the time to draw it, and the same with handing it to the driver.
    frames: Vec<(Duration, Duration)>,
}

impl Player {
    fn collect(&mut self) {
        for event in self.timings.collect_unseen() {
            match event {
                FrameEvent::Draw(draw) => self.drawn = Some(draw.draw_duration()),
                FrameEvent::Present(present) => {
                    if let Some(drawn) = self.drawn.take() {
                        self.frames
                            .push((drawn, drawn + present.present_duration()));
                    }
                }
            }
        }
    }
}

impl Render for Player {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.collect();
        if self.frames.len() >= WARM_UP + MEASURED {
            report(&self.frames[WARM_UP..], window);
            cx.quit();
        } else {
            window.request_animation_frame();
        }
        let drawing = self.drawing.clone();
        let tick = self.started.elapsed().as_millis() as u64 % DURATION;
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let tick = i32::try_from(tick).unwrap_or_default();
                let (frame, canvas) = (drawing.frame(tick), drawing.scene().canvas);
                assert!(frame.placed.len() >= NODES, "every node must be painted");
                let palette = Palette::light();
                let fonts = Fonts {
                    interface: font("Lexend"),
                    code: font("Lilex"),
                };
                paint(&frame, canvas, &palette, &fonts, bounds, window, cx);
            },
        )
        .size_full()
    }
}

fn report(frames: &[(Duration, Duration)], window: &Window) {
    if let Some(device) = window.gpu_specs() {
        println!("# {} {}", device.device_name, device.driver_info);
    }
    println!("part,nodes,frames,p50_ms,p95_ms,p99_ms,max_ms");
    for (part, mut times) in [
        (
            "draw",
            frames.iter().map(|frame| frame.0).collect::<Vec<_>>(),
        ),
        (
            "draw_and_submit",
            frames.iter().map(|frame| frame.1).collect(),
        ),
    ] {
        times.sort();
        // Nearest rank: the smallest time that covers the share.
        let at =
            |percent: usize| times[(times.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1e3;
        println!(
            "{part},{NODES},{},{:.2},{:.2},{:.2},{:.2}",
            times.len(),
            at(50),
            at(95),
            at(99),
            at(100)
        );
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        set_trace_enabled(true);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1280.), px(800.)),
                cx,
            ))),
            ..WindowOptions::default()
        };
        let player = Player {
            drawing: Arc::new(Drawing::new(Arc::new(scene()))),
            started: Instant::now(),
            timings: FrameTimingCollector::new(),
            drawn: None,
            frames: Vec::new(),
        };
        cx.open_window(options, |_, cx| cx.new(|_| player))
            .detach_and_log_err(cx);
        cx.activate(true);
    });
}
