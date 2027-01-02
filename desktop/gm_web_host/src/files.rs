//! The pages and the rule that closes them to everything else.

include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// A page may load its own files and nothing more (`GM-WEB-1`). KaTeX and React set
/// styles on elements, and Studio's core is WebAssembly.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data: blob:; connect-src 'self'; \
worker-src 'self' blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub media_type: &'static str,
    pub body: &'static [u8],
}

pub fn has_pages() -> bool {
    !FILES.is_empty()
}

/// The file at a path such as `/assets/stage.js`. Only names in the table exist, so no path
/// leads out of it.
pub fn page(path: &str) -> Option<Page> {
    let name = path.trim_start_matches('/');
    let at = FILES
        .binary_search_by(|(known, _)| (*known).cmp(name))
        .ok()?;
    let (name, body) = FILES.get(at)?;
    Some(Page {
        media_type: media_type(name),
        body,
    })
}

fn media_type(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_of_the_table_are_served() {
        for path in ["/../Cargo.toml", "/..%2f..", "/etc/passwd", "//", ""] {
            assert_eq!(page(path), None, "{path}");
        }
        if has_pages() {
            let stage = page("/stage.html").unwrap();
            assert_eq!(stage.media_type, "text/html; charset=utf-8");
            assert!(FILES.is_sorted_by_key(|(name, _)| *name));
        }
    }

    #[test]
    fn no_font_of_the_pages_is_missing() {
        for (name, body) in FILES.iter().filter(|(name, _)| name.ends_with(".css")) {
            let text = std::str::from_utf8(body).unwrap();
            for part in text.split("url(").skip(1) {
                let address = part.split(')').next().unwrap().trim_matches('"');
                let old_copy = address.contains("KaTeX_") && !address.ends_with(".woff2");
                let file = address.trim_start_matches("./");
                assert!(
                    old_copy || page(&format!("/assets/{file}")).is_some(),
                    "{name} needs {address}"
                );
            }
        }
    }

    #[test]
    fn a_page_reaches_nothing_but_its_own_files() {
        assert!(CONTENT_SECURITY_POLICY.starts_with("default-src 'none'"));
        assert!(!CONTENT_SECURITY_POLICY.contains("http"));
        assert!(!CONTENT_SECURITY_POLICY.contains('*'));
    }
}
