//! The React stage for the desktop app (`SPECS.md`, section 6.2). The pages are inside the
//! program. On macOS and Windows a webview shows them as a part of the window; on Linux
//! Studio opens in the browser, served to this computer only.
//!
//! What a page says is untrusted: it is read as one of a few messages or ignored.

mod files;
mod message;
mod serve;

pub use files::{CONTENT_SECURITY_POLICY, Page, has_pages, page};
pub use message::{FromStage, ToStage, read};
pub use serve::{Served, serve};

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod view;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use view::WebStage;

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("this build has no web pages; run `npm run build` before building the app")]
    NoPages,
    #[error("the web pages could not be served: {0}")]
    Serve(#[from] std::io::Error),
    #[error("the web view did not start: {0}")]
    View(String),
}
