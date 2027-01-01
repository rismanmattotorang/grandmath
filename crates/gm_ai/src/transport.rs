//! Sends requests. It is a trait so that tests can answer without a network or a key.

use std::fmt;
use std::time::Duration;

use serde_json::Value;

use crate::LocalFuture;

/// A request to a provider. Its `Debug` form leaves out the headers, which hold the key.
pub struct HttpCall {
    pub url: &'static str,
    pub headers: Vec<(&'static str, String)>,
    pub body: Value,
}

impl fmt::Debug for HttpCall {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpCall")
            .field("url", &self.url)
            .field("body", &self.body)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HttpReply {
    pub status: u16,
    /// Seconds the provider asks to wait.
    pub retry_after: Option<u64>,
    pub body: String,
}

/// The provider could not be reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransportError(pub String);

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for TransportError {}

pub trait Transport: Send + Sync {
    /// Dropping the future ends the request.
    fn send<'a>(&'a self, call: &'a HttpCall)
    -> LocalFuture<'a, Result<HttpReply, TransportError>>;
}

/// The real network.
#[derive(Clone, Debug)]
pub struct Web {
    client: reqwest::Client,
}

impl Web {
    pub fn new() -> Result<Self, TransportError> {
        let client = reqwest::Client::builder()
            .https_only(true)
            // A redirect could carry the key to another address.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|error| TransportError(error.to_string()))?;
        Ok(Self { client })
    }
}

impl Transport for Web {
    fn send<'a>(
        &'a self,
        call: &'a HttpCall,
    ) -> LocalFuture<'a, Result<HttpReply, TransportError>> {
        Box::pin(async move {
            let failed = |error: reqwest::Error| TransportError(error.without_url().to_string());
            let mut request = self
                .client
                .post(call.url)
                .header("content-type", "application/json")
                .body(call.body.to_string());
            for (name, value) in &call.headers {
                let mut value = reqwest::header::HeaderValue::from_str(value)
                    .map_err(|_| TransportError("a header is not valid".into()))?;
                value.set_sensitive(true);
                request = request.header(*name, value);
            }
            let reply = request.send().await.map_err(failed)?;
            let status = reply.status().as_u16();
            let retry_after = reply
                .headers()
                .get("retry-after")
                .and_then(|value| value.to_str().ok()?.parse().ok());
            let body = reply.text().await.map_err(failed)?;
            Ok(HttpReply {
                status,
                retry_after,
                body,
            })
        })
    }
}
