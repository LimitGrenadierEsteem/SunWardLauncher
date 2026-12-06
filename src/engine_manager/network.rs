//! HTTPS transport and registry metadata.
use super::*;

pub(super) fn https(url: &str) -> Result<(), String> {
    let host = url
        .strip_prefix("https://")
        .and_then(|v| v.split(['/', '?', '#']).next())
        .filter(|h| !h.is_empty() && !h.contains('@'));
    if host.is_none() || url.contains(char::is_whitespace) || url.contains('\\') {
        return Err("Only HTTPS download URLs are accepted.".into());
    }
    Ok(())
}

/// Preserve the actual HTTP status instead of guessing from a translated error.
#[derive(Clone, Debug)]
pub struct HttpError {
    pub status: Option<u16>,
    pub message: String,
}

impl From<String> for HttpError {
    fn from(message: String) -> Self {
        Self {
            status: None,
            message,
        }
    }
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl HttpError {
    fn request(error: ureq::Error) -> Self {
        let status = match &error {
            ureq::Error::Status(code, _) => Some(*code),
            ureq::Error::Transport(_) => None,
        };
        Self {
            status,
            message: crate::update::explain(&error.to_string()),
        }
    }
}

fn get_status(url: &str, metadata: bool) -> Result<ureq::Response, HttpError> {
    https(url)?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    let mut request = agent.get(url).set(
        "User-Agent",
        concat!("Sunward-engine-manager/", env!("CARGO_PKG_VERSION")),
    );
    // Bound a complete metadata request so an offline registry scan can finish.
    // Large ZIP downloads retain their existing streaming timeout.
    if metadata {
        request = request
            .timeout(Duration::from_secs(15))
            .set("Accept", "application/vnd.github+json");
    }
    let response = request.call().map_err(HttpError::request)?;
    https(response.get_url())?;
    Ok(response)
}

pub(super) fn get(url: &str) -> Result<ureq::Response, String> {
    get_status(url, false).map_err(|e| e.to_string())
}

pub(crate) fn assets(repo: &str, json: &serde_json::Value) -> Vec<Asset> {
    let mut out = Vec::new();
    if let Some(releases) = json.as_array() {
        for release in releases.iter().take(10) {
            if release["draft"].as_bool() == Some(true) {
                continue;
            }
            let Some(tag) = release["tag_name"].as_str() else {
                continue;
            };
            let Some(list) = release["assets"].as_array() else {
                continue;
            };
            let sums = list
                .iter()
                .find(|a| {
                    a["name"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case("SHA256SUMS.txt"))
                })
                .and_then(|a| a["browser_download_url"].as_str())
                .filter(|u| https(u).is_ok())
                .map(str::to_owned);
            for item in list {
                let (Some(name), Some(url)) =
                    (item["name"].as_str(), item["browser_download_url"].as_str())
                else {
                    continue;
                };
                if !name.to_ascii_lowercase().ends_with(".zip")
                    || name.contains(['/', '\\', ':'])
                    || https(url).is_err()
                {
                    continue;
                }
                let digest = item["digest"]
                    .as_str()
                    .and_then(|d| d.strip_prefix("sha256:"))
                    .filter(|h| valid_hash(h))
                    .map(str::to_ascii_lowercase);
                out.push(Asset {
                    source: repo.into(),
                    tag: tag.into(),
                    name: name.into(),
                    url: url.into(),
                    digest,
                    sums: sums.clone(),
                    size: item["size"].as_u64().unwrap_or(0),
                    published: release["published_at"].as_str().unwrap_or("").to_owned(),
                    prerelease: release["prerelease"].as_bool().unwrap_or(false),
                });
                if out.len() >= 80 {
                    return out;
                }
            }
        }
    }
    out
}

pub(crate) fn json_with_status(url: &str) -> Result<serde_json::Value, HttpError> {
    let response = get_status(url, true)?;
    let mut body = Vec::new();
    response
        .into_reader()
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut body)
        .map_err(err)?;
    if body.len() > 4 * 1024 * 1024 {
        return Err("GitHub response too large.".to_owned().into());
    }
    serde_json::from_slice(&body).map_err(|e| err(e).into())
}

pub(crate) fn json(url: &str) -> Result<serde_json::Value, String> {
    json_with_status(url).map_err(|e| e.to_string())
}
