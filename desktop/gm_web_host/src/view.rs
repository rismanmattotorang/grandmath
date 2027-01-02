//! The webview as a part of a GPUI window.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{App, IntoElement, Window};
use wry::http::{Response, header};
use wry::{NewWindowResponse, WebView, WebViewBuilder};

use crate::{CONTENT_SECURITY_POLICY, FromStage, HostError, ToStage, has_pages, page, read};

const SCHEME: &str = "grandmath";
/// WebView2 serves a custom protocol below an address of this form.
const HOME: &str = if cfg!(target_os = "windows") {
    "http://grandmath.localhost/"
} else {
    "grandmath://localhost/"
};

/// One page with the React stage. Everything happens on the window's thread.
pub struct WebStage {
    view: Rc<WebView>,
    /// Messages wait here until the page can hear them.
    waiting: Rc<RefCell<Option<Vec<String>>>>,
    #[cfg(target_os = "macos")]
    native: gpui::NativeView,
}

impl WebStage {
    /// Opens the page. `hear` gets each message that the host knows.
    pub fn new(
        window: &mut Window,
        #[cfg_attr(target_os = "windows", allow(unused_variables))] cx: &mut App,
        hear: impl Fn(FromStage) + 'static,
    ) -> Result<Self, HostError> {
        if !has_pages() {
            return Err(HostError::NoPages);
        }
        let failed = |error: wry::Error| HostError::View(error.to_string());
        let builder = WebViewBuilder::new()
            .with_custom_protocol(SCHEME.into(), |_, request| serve(request.uri().path()))
            .with_url(format!("{HOME}stage.html"))
            .with_ipc_handler(move |request| {
                if let Some(message) = read(request.body()) {
                    hear(message);
                }
            })
            // The page is one address and opens nothing (`GM-WEB-1`).
            .with_navigation_handler(|address| address.starts_with(HOME))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_incognito(true)
            .with_devtools(cfg!(debug_assertions));
        let view = builder.build_as_child(window).map_err(failed)?;
        Ok(Self {
            #[cfg(target_os = "macos")]
            native: native(&view, window, cx)?,
            view: Rc::new(view),
            waiting: Rc::new(RefCell::new(Some(Vec::new()))),
        })
    }

    pub fn say(&self, message: &ToStage) -> Result<(), HostError> {
        let script = message
            .script()
            .map_err(|error| HostError::View(error.to_string()))?;
        if let Some(waiting) = self.waiting.borrow_mut().as_mut() {
            waiting.push(script);
            return Ok(());
        }
        self.run(&script)
    }

    /// The page said that it is ready.
    pub fn ready(&self) -> Result<(), HostError> {
        let waiting = self.waiting.borrow_mut().take();
        waiting
            .into_iter()
            .flatten()
            .try_for_each(|script| self.run(&script))
    }

    fn run(&self, script: &str) -> Result<(), HostError> {
        self.view
            .evaluate_script(script)
            .map_err(|error| HostError::View(error.to_string()))
    }

    /// The page as an element. GPUI draws its menus over it (`GM-WEB-3`).
    #[cfg(target_os = "macos")]
    pub fn element(&self) -> impl IntoElement + use<> {
        self.native.clone()
    }

    /// The page as an element. It covers what GPUI draws, so leave it out while a menu or a
    /// dialog is open (`GM-WEB-3`).
    #[cfg(target_os = "windows")]
    pub fn element(&self) -> impl IntoElement + use<> {
        windows::element(self.view.clone())
    }

    /// Takes the page off the window while its tab is not in front.
    pub fn hide(&self) {
        // GPUI hides a native view that is not painted.
        #[cfg(target_os = "windows")]
        let _ = self.view.set_visible(false);
    }
}

fn serve(path: &str) -> Response<Cow<'static, [u8]>> {
    let (status, media_type, body) = match page(path) {
        Some(page) => (200, page.media_type, page.body),
        None => (404, "text/plain", &b"not here"[..]),
    };
    let response = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, media_type)
        .header(header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Cow::Borrowed(body));
    response.unwrap_or_default()
}

/// Hands the view to GPUI, which then puts it between its own elements.
#[cfg(target_os = "macos")]
fn native(
    view: &WebView,
    window: &mut Window,
    cx: &mut App,
) -> Result<gpui::NativeView, HostError> {
    use std::ptr::NonNull;

    use wry::WebViewExtMacOS as _;

    let view = view.webview();
    // SAFETY: the object is a live `WKWebView`, which is an `NSView` and knows the message.
    // Windows and their views are used on the main thread only.
    let () = unsafe { objc2::msg_send![&*view, removeFromSuperview] };
    // SAFETY: the view is alive, is an `NSView`, and was just taken out of the window, so it
    // has no superview. `WebStage` never moves, resizes or hides it.
    unsafe { gpui::NativeView::new(NonNull::from(&*view).cast(), window, cx) }
        .map_err(|error| HostError::View(error.to_string()))
}

#[cfg(target_os = "windows")]
mod windows {
    use std::rc::Rc;

    use gpui::{IntoElement, Styled as _, canvas};
    use wry::dpi::{LogicalPosition, LogicalSize};
    use wry::{Rect, WebView};

    /// Keeps the webview where the element is.
    pub(super) fn element(view: Rc<WebView>) -> impl IntoElement {
        canvas(
            move |bounds, _, _| {
                let place = Rect {
                    position: LogicalPosition::new(
                        f32::from(bounds.origin.x),
                        f32::from(bounds.origin.y),
                    )
                    .into(),
                    size: LogicalSize::new(
                        f32::from(bounds.size.width),
                        f32::from(bounds.size.height),
                    )
                    .into(),
                };
                // A page that cannot be moved stays where it was.
                let _ = view.set_bounds(place);
                let _ = view.set_visible(true);
            },
            |_, (), _, _| {},
        )
        .size_full()
    }
}
