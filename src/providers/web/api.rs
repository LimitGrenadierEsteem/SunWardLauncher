//! Future service transport. The default composition never constructs an HTTP agent.
use std::{io::Read, time::Duration};

pub const MAX_BODY: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebError {
    Disabled, InvalidRequest, Transport, HttpStatus(u16), TooLarge,
    InvalidResponse, CacheUnavailable, Conflict, LocalChanged, ConsentRequired,
}
impl std::fmt::Display for WebError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HttpStatus(code) => write!(f, "Service HTTP status {code}"),
            other => write!(f, "Service {other:?}"),
        }
    }
}
impl std::error::Error for WebError {}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Method { Get, Post, Put }

/// Deliberately not Debug: future request bodies may contain private data.
pub struct Request<'a> {
    pub method: Method,
    pub path: &'a str,
    pub json: Option<&'a [u8]>,
}
pub trait WebApiProvider: Send + Sync {
    fn configured(&self) -> bool;
    fn execute(&self, request: Request<'_>) -> Result<Vec<u8>, WebError>;
}

pub struct DisabledApi;
impl WebApiProvider for DisabledApi {
    fn configured(&self) -> bool { false }
    fn execute(&self, _: Request<'_>) -> Result<Vec<u8>, WebError> { Err(WebError::Disabled) }
}

/// Explicit, trusted composition only. Not populated from catalogs or settings.
/// HTTPS origins have no userinfo, path, query, fragment or redirect target.
fn origin(value: &str) -> Result<String, WebError> {
    let host_port = value.strip_prefix("https://").ok_or(WebError::InvalidRequest)?;
    let host_port = host_port.strip_suffix('/').unwrap_or(host_port);
    if host_port.is_empty() || host_port.len() > 260 || !host_port.is_ascii() {
        return Err(WebError::InvalidRequest);
    }
    let (host, port) = match host_port.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (host_port, None),
    };
    if host.len() > 253 || host.split('.').any(|label| {
        label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-')
            || !label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) || port.is_some_and(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())
        || p.parse::<u16>().ok().is_none_or(|n| n == 0)) {
        return Err(WebError::InvalidRequest);
    }
    Ok(format!("https://{host_port}"))
}
fn valid_path(path: &str) -> bool {
    path.len() <= 512 && path.strip_prefix('/').is_some_and(|rest| {
        !rest.is_empty() && rest.split('/').all(|segment| {
            !segment.is_empty() && segment != "." && segment != ".."
                && segment.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b'.'))
        })
    })
}

pub struct HttpsApi { origin: String, agent: ureq::Agent }
impl HttpsApi {
    /// Future trusted adapter must explicitly call this with its real origin.
    /// No implicit endpoints, credentials, background retries or redirects.
    pub fn new(base: &str) -> Result<Self, WebError> {
        Ok(Self {
            origin: origin(base)?,
            agent: ureq::AgentBuilder::new()
                .redirects(0)
                .timeout_connect(Duration::from_secs(5))
                .timeout_read(Duration::from_secs(10))
                .timeout_write(Duration::from_secs(10))
                .timeout(Duration::from_secs(15))
                .build(),
        })
    }
}
impl WebApiProvider for HttpsApi {
    fn configured(&self) -> bool { true }
    fn execute(&self, request: Request<'_>) -> Result<Vec<u8>, WebError> {
        if !valid_path(request.path) || (request.method == Method::Get && request.json.is_some()) {
            return Err(WebError::InvalidRequest);
        }
        if request.json.is_some_and(|b| b.len() > MAX_BODY) { return Err(WebError::TooLarge); }
        if request.json.is_some_and(|b| serde_json::from_slice::<serde_json::Value>(b).is_err()) {
            return Err(WebError::InvalidRequest);
        }
        let url = format!("{}{}", self.origin, request.path);
        let method = match request.method { Method::Get => "GET", Method::Post => "POST", Method::Put => "PUT" };
        let request_builder = self.agent.request(method, &url).set("Accept", "application/json");
        let response = match request.json {
            Some(body) => request_builder.set("Content-Type", "application/json").send_bytes(body),
            None => request_builder.call(),
        }.map_err(|e| match e {
            ureq::Error::Status(code, _) => WebError::HttpStatus(code),
            ureq::Error::Transport(_) => WebError::Transport,
        })?;
        if !(200..300).contains(&response.status()) { return Err(WebError::HttpStatus(response.status())); }
        let mut bytes = Vec::new();
        response.into_reader().take(MAX_BODY as u64 + 1).read_to_end(&mut bytes).map_err(|_| WebError::Transport)?;
        if bytes.len() > MAX_BODY { return Err(WebError::TooLarge); }
        Ok(bytes)
    }
}

/// Domain adapters own the eventual protocol mapping and DTO validation.
pub fn decode_json<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, WebError> {
    if bytes.len() > MAX_BODY { return Err(WebError::TooLarge); }
    serde_json::from_slice(bytes).map_err(|_| WebError::InvalidResponse)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_transport_never_attempts_a_request() {
        let api = DisabledApi;
        assert!(!api.configured());
        assert_eq!(api.execute(Request { method: Method::Get, path: "/test", json: None }), Err(WebError::Disabled));
    }
    #[test]
    fn strict_origin_and_route_validation_without_network() {
        assert_eq!(origin("https://service.example:443/").unwrap(), "https://service.example:443");
        for bad in ["http://service.example", "https://user@service.example", "https://a.example/path",
                    "https://a.example?x=1", "https://a.example#x", "https://a.example:0",
                    "https://a.example:65536", "https://a.example\\evil", "https://a..example", "https://"] {
            assert_eq!(origin(bad), Err(WebError::InvalidRequest), "{bad}");
        }
        assert!(valid_path("/v1/content"));
        for bad in ["https://other.example/x","//other.example/x","/../x","/a/./b","/a/%2e%2e/b","/a?x=1","/a\\b","/"] {
            assert!(!valid_path(bad), "{bad}");
        }
        let api = HttpsApi::new("https://service.example").unwrap();
        assert_eq!(api.execute(Request { method: Method::Get, path: "//other.example", json: None }), Err(WebError::InvalidRequest));
        assert_eq!(api.execute(Request { method: Method::Post, path: "/test", json: Some(&vec![0; MAX_BODY+1]) }), Err(WebError::TooLarge));
        assert!(decode_json::<serde_json::Value>(b"{}").is_ok());
        assert_eq!(decode_json::<serde_json::Value>(b"bad"), Err(WebError::InvalidResponse));
    }
}
