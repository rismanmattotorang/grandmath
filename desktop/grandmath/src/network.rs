//! Keeps Zed's servers out of reach (`GM-SHELL-7`). Zed's crates can send usage data and
//! look for updates, and a settings file could turn that back on, so the refusal sits in
//! the one client that they all share.

use std::sync::Arc;

use futures::future::BoxFuture;
use http_client::{AsyncBody, HttpClient, Request, Response, Url, http::HeaderValue};

pub struct WithoutZed {
    inner: Arc<dyn HttpClient>,
}

impl WithoutZed {
    pub fn new(inner: impl HttpClient) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }
}

fn belongs_to_zed(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "zed.dev" || host.ends_with(".zed.dev")
}

impl HttpClient for WithoutZed {
    fn user_agent(&self) -> Option<&HeaderValue> {
        self.inner.user_agent()
    }

    fn proxy(&self) -> Option<&Url> {
        self.inner.proxy()
    }

    fn send(
        &self,
        request: Request<AsyncBody>,
    ) -> BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
        if request.uri().host().is_some_and(belongs_to_zed) {
            return Box::pin(async { anyhow::bail!("GrandMath does not contact Zed's servers") });
        }
        self.inner.send(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;

    struct AlwaysAnswers;

    impl HttpClient for AlwaysAnswers {
        fn user_agent(&self) -> Option<&HeaderValue> {
            None
        }

        fn proxy(&self) -> Option<&Url> {
            None
        }

        fn send(
            &self,
            _: Request<AsyncBody>,
        ) -> BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
            Box::pin(async { Ok(Response::new(AsyncBody::empty())) })
        }
    }

    #[test]
    fn refuses_zed_and_nothing_else() {
        let client = WithoutZed::new(AlwaysAnswers);
        let allowed = |uri: &str| block_on(client.get(uri, AsyncBody::empty(), false)).is_ok();
        for uri in [
            "https://zed.dev/",
            "https://api.zed.dev/telemetry/events",
            "https://CLOUD.zed.dev./x",
        ] {
            assert!(!allowed(uri), "{uri}");
        }
        for uri in [
            "https://api.anthropic.com/v1/messages",
            "https://notzed.dev/",
        ] {
            assert!(allowed(uri), "{uri}");
        }
    }
}
