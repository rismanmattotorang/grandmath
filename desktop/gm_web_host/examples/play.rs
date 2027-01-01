//! Plays the first lesson in a real webview, and stops with an error if the page does not
//! come up, draw and report its time within a minute. For macOS and Windows.

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {
    println!("There is no webview inside a window on this system (GM-WEB-2).");
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn main() {
    shown::main();
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod shown {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use gm_scene::Scene;
    use gm_web_host::{FromStage, ToStage, WebStage};
    use gpui::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
        WindowOptions, div,
    };

    const LONGEST: Duration = Duration::from_secs(60);

    struct Shown {
        page: WebStage,
        scene: Scene,
        heard: Rc<RefCell<Vec<FromStage>>>,
        started: Instant,
    }

    impl Shown {
        fn hear(&self) -> Result<(), String> {
            let heard: Vec<FromStage> = self.heard.borrow_mut().drain(..).collect();
            for message in heard {
                match message {
                    FromStage::Ready => {
                        println!("ok: the page is ready");
                        let load = ToStage::Load {
                            scene: &self.scene,
                            parameters: &[],
                            keep: false,
                        };
                        self.page
                            .ready()
                            .and_then(|()| self.page.say(&load))
                            .and_then(|()| self.page.say(&ToStage::Play))
                            .map_err(|error| error.to_string())?;
                    }
                    FromStage::Tick { tick } if tick > 0 => {
                        println!("ok: the scene plays, at {tick}");
                        std::process::exit(0);
                    }
                    FromStage::Error { message } => return Err(message),
                    _ => {}
                }
            }
            if self.started.elapsed() > LONGEST {
                return Err("nothing played within a minute".into());
            }
            Ok(())
        }
    }

    impl Render for Shown {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            if let Err(why) = self.hear() {
                eprintln!("failed: {why}");
                std::process::exit(1);
            }
            window.request_animation_frame();
            div().size_full().child(self.page.element())
        }
    }

    fn failed(why: impl std::fmt::Display) -> ! {
        eprintln!("failed: {why}");
        std::process::exit(1)
    }

    pub fn main() {
        let text = include_bytes!("../../../spec/examples/euclid-gcd.scene.json");
        let scene = Scene::from_json(text).unwrap_or_else(|error| failed(error));
        gpui_platform::application().run(move |cx| {
            let opened = cx.open_window(WindowOptions::default(), |window, cx| {
                let heard = Rc::new(RefCell::new(Vec::new()));
                let hears = heard.clone();
                let page = WebStage::new(window, cx, move |message| {
                    hears.borrow_mut().push(message);
                })
                .unwrap_or_else(|error| failed(error));
                cx.new(|_| Shown {
                    page,
                    scene,
                    heard,
                    started: Instant::now(),
                })
            });
            cx.spawn(async move |_| {
                if let Err(error) = opened.await {
                    failed(error);
                }
            })
            .detach();
            cx.activate(true);
        });
    }
}
