use serde::Deserialize;
use std::time::Duration;

const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/MuhamadYazri/Focus/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppUpdateInfo {
    pub version_name: String,
    pub release_name: String,
    pub changelog: String,
    pub download_url: String,
    pub html_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate { current_version: String },
    UpdateAvailable(AppUpdateInfo),
    Error(String),
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

pub fn current_app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Numeric segment semver comparison (matching Android UpdateChecker.isVersionNewer).
pub fn is_version_newer(latest: &str, current: &str) -> bool {
    let parse_parts = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches(['v', 'V'])
            .split(['-', '+'])
            .next()
            .unwrap_or("")
            .split('.')
            .filter_map(|seg| seg.trim().parse::<u64>().ok())
            .collect()
    };
    let latest_parts = parse_parts(latest);
    let current_parts = parse_parts(current);
    let len = latest_parts.len().max(current_parts.len());
    for i in 0..len {
        let l = latest_parts.get(i).copied().unwrap_or(0);
        let c = current_parts.get(i).copied().unwrap_or(0);
        if l > c {
            return true;
        }
        if l < c {
            return false;
        }
    }
    false
}

fn pick_desktop_asset_url(assets: &[GithubAsset], fallback_html_url: &str) -> String {
    let preferred_exts = [".appimage", ".deb", ".tar.gz"];
    for ext in preferred_exts {
        if let Some(asset) = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(ext))
        {
            return asset.browser_download_url.clone();
        }
    }
    fallback_html_url.to_string()
}

pub async fn check_latest_release() -> Result<Option<AppUpdateInfo>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let resp = client
        .get(GITHUB_LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github.v3+json")
        .header("User-Agent", "Focus-App-Desktop")
        .send()
        .await
        .map_err(|e| format!("Network error: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub HTTP {}", resp.status().as_u16()));
    }

    let release: GithubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Parse error: {}", e))?;

    let latest_ver = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if !is_version_newer(&latest_ver, current_app_version()) {
        return Ok(None);
    }

    let download_url = pick_desktop_asset_url(&release.assets, &release.html_url);
    Ok(Some(AppUpdateInfo {
        version_name: latest_ver.clone(),
        release_name: release
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| format!("v{}", latest_ver)),
        changelog: release.body.unwrap_or_default(),
        download_url,
        html_url: release.html_url,
    }))
}

pub fn open_url_in_browser(url: &str) {
    let url = url.trim().to_string();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    std::thread::spawn(move || {
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&url).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_version_newer() {
        assert!(is_version_newer("1.0.3", "1.0.2"));
        assert!(is_version_newer("v1.1.0", "1.0.9"));
        assert!(is_version_newer("2.0.0", "1.9.9"));
        assert!(is_version_newer("1.0.2.1", "1.0.2"));
        assert!(!is_version_newer("1.0.2", "1.0.2"));
        assert!(!is_version_newer("v1.0.2", "1.0.2"));
        assert!(!is_version_newer("1.0.1", "1.0.2"));
        assert!(!is_version_newer("0.9.9", "1.0.0"));
    }

    #[test]
    fn test_pick_desktop_asset_url_prefers_appimage_then_deb_then_tar_then_html() {
        let html = "https://github.com/MuhamadYazri/Focus/releases/tag/v1.0.3";
        let assets = vec![
            GithubAsset {
                name: "Focus-1.0.3.tar.gz".to_string(),
                browser_download_url: "https://example.com/focus.tar.gz".to_string(),
            },
            GithubAsset {
                name: "Focus-1.0.3.deb".to_string(),
                browser_download_url: "https://example.com/focus.deb".to_string(),
            },
            GithubAsset {
                name: "Focus-1.0.3.AppImage".to_string(),
                browser_download_url: "https://example.com/focus.AppImage".to_string(),
            },
        ];
        assert_eq!(
            pick_desktop_asset_url(&assets, html),
            "https://example.com/focus.AppImage"
        );
        assert_eq!(pick_desktop_asset_url(&[], html), html);
    }
}
