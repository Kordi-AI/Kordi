//! Where an invitation page sends a visitor who has no Kordi yet.
//!
//! The pages have no scripts, so the device comes from the request's
//! `User-Agent`: a Mac gets the site's Mac download, an iPhone or iPad the
//! public TestFlight beta, and any other device the browser application.
//! iPadOS Safari reports a Mac, so a Mac page also carries the iPhone offer
//! and [`DEVICE_CSS`] shows whichever fits the screen's pointer.

use axum::http::{header::USER_AGENT, HeaderMap};

/// The public TestFlight beta; Kordi for iPhone has no App Store listing yet.
pub(in crate::auth::routes) const IPHONE_BETA_URL: &str =
    "https://testflight.apple.com/join/HDxCdemr";

/// Shows `.on-touch` on a touch screen and `.on-mouse` everywhere else.
pub(in crate::auth::routes) const DEVICE_CSS: &str = r#"
    @media (pointer: coarse) { .on-mouse { display: none !important; } }
    @media (pointer: fine), (pointer: none) { .on-touch { display: none !important; } }
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::auth::routes) enum Device {
    Mac,
    IPhone,
    Other,
}

impl Device {
    pub(in crate::auth::routes) fn from_headers(headers: &HeaderMap) -> Self {
        let agent = headers
            .get(USER_AGENT)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        if ["iPhone", "iPad", "iPod"]
            .iter()
            .any(|name| agent.contains(name))
        {
            Self::IPhone
        } else if agent.contains("Macintosh") {
            Self::Mac
        } else {
            Self::Other
        }
    }
}

/// The site's Mac download, which always leads to the current release.
pub(in crate::auth::routes) fn mac_download_url() -> String {
    format!("{}download/mac", super::homepage_url())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(agent: Option<&str>) -> Device {
        let mut headers = HeaderMap::new();
        if let Some(agent) = agent {
            headers.insert(USER_AGENT, agent.parse().unwrap());
        }
        Device::from_headers(&headers)
    }

    #[test]
    fn the_user_agent_names_the_device() {
        for (agent, expected) in [
            ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36", Device::Mac),
            ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15", Device::Mac),
            ("Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1", Device::IPhone),
            ("Mozilla/5.0 (iPad; CPU OS 15_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148", Device::IPhone),
            ("Mozilla/5.0 (iPod touch; CPU iPhone OS 15_0 like Mac OS X) AppleWebKit/605.1.15", Device::IPhone),
            ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36", Device::Other),
            ("Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36", Device::Other),
            ("Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0", Device::Other),
            ("", Device::Other),
        ] {
            assert_eq!(device(Some(agent)), expected, "{agent}");
        }
        assert_eq!(device(None), Device::Other);
    }

    #[test]
    fn the_mac_download_is_the_sites_stable_link() {
        assert_eq!(mac_download_url(), "https://kordi.ai/download/mac");
    }
}
