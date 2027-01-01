//! Shows one frame of a scene in a window without the IDE, to look at while drawing code
//! changes: `cargo run -p gm_native --example show -- <scene> <tick> [dark]`.

use std::sync::Arc;

use gm_native::{Drawing, Fonts, Palette, paint};
use gm_scene::Scene;
use gpui::{
    AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _,
    TaskExt as _, Window, WindowBounds, WindowOptions, canvas, div, font, px, size,
};

struct Show {
    drawing: Arc<Drawing>,
    tick: i32,
    palette: Palette,
}

impl Render for Show {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (drawing, tick, palette) = (self.drawing.clone(), self.tick, self.palette);
        div().size_full().bg(palette.paper).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let fonts = Fonts {
                        interface: font("Lexend"),
                        code: font("DejaVu Sans Mono"),
                    };
                    let (frame, size) = (drawing.frame(tick), drawing.scene().canvas);
                    paint(&frame, size, &palette, &fonts, bounds, window, cx);
                },
            )
            .size_full(),
        )
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [file, tick, theme @ ..] = arguments.as_slice() else {
        return Err("usage: show <scene> <tick> [dark]".into());
    };
    let scene = Scene::from_json(&std::fs::read(file)?)?;
    let tick: i32 = tick.parse()?;
    let palette = if theme.is_empty() {
        Palette::light()
    } else {
        Palette::dark()
    };
    let drawing = Arc::new(Drawing::new(Arc::new(scene)));
    for missing in drawing.not_drawn() {
        eprintln!("{}: {}", missing.node, missing.reason);
    }
    gpui_platform::application().run(move |cx| {
        let lexend = include_bytes!("../../../brand/fonts/Lexend-Regular.ttf");
        if let Err(error) = cx.text_system().add_fonts(vec![lexend.into()]) {
            eprintln!("cannot load Lexend: {error}");
        }
        let bounds = Bounds::centered(None, size(px(1280.), px(720.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        cx.open_window(options, move |_, cx| {
            cx.new(|_| Show {
                drawing,
                tick,
                palette,
            })
        })
        .detach_and_log_err(cx);
    });
    Ok(())
}
