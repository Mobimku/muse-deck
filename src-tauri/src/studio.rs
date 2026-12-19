//! Studio pages: an account row whose home is the owner's Muse Studio
//! dashboard instead of muse.ai. It is an ordinary account view in
//! every other respect (own isolated profile, the shared forwarder as
//! proxy, zero IPC, fail-closed with the route), so none of the
//! account invariants change. Only the home URL and the hosts the
//! view may navigate to differ.

use url::Url;

/// Cloudflare Access hosts the sign-in for a protected dashboard on
/// `<team>.cloudflareaccess.com`; the view must be able to follow
/// that redirect and come back.
const ACCESS_DOMAIN: &str = "cloudflareaccess.com";

/// Validate what the user typed and reduce it to the site root.
/// Only `https` with a real host is accepted: the address is stored in
/// plain state, so credentials in the URL are refused rather than kept.
pub fn normalize_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter the address of your Muse Studio dashboard.".to_string());
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let url = Url::parse(&with_scheme)
        .map_err(|_| "That does not look like a web address.".to_string())?;
    if url.scheme() != "https" {
        return Err("The Studio address must start with https://.".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Remove the user name and password from the address.".to_string());
    }
    let host = url
        .host_str()
        .filter(|h| h.contains('.'))
        .ok_or_else(|| "That does not look like a web address.".to_string())?;
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    Ok(format!("https://{}{port}/", host.to_ascii_lowercase()))
}

/// Whether a Studio view may load `url`: the Studio site itself or its
/// Cloudflare Access sign-in. Identity providers are covered by the
/// shared account allowlist.
pub fn host_allowed(url: &Url, studio_home: &str) -> bool {
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    let home = Url::parse(studio_home).ok();
    let home_host = home.as_ref().and_then(|u| u.host_str());
    home_host == Some(host.as_str())
        || host == ACCESS_DOMAIN
        || host.ends_with(&format!(".{ACCESS_DOMAIN}"))
}

/// True while the last page seen was the Access sign-in, not Studio.
pub fn on_sign_in_page(last_url: &str) -> bool {
    Url::parse(last_url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .map(|h| h == ACCESS_DOMAIN || h.ends_with(&format!(".{ACCESS_DOMAIN}")))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_keeps_only_the_https_origin() {
        assert_eq!(
            normalize_url(" Studio-Dash.example.workers.dev/#/chat ").unwrap(),
            "https://studio-dash.example.workers.dev/"
        );
        assert_eq!(
            normalize_url("https://studio.example.com:8443/api/x?y=1").unwrap(),
            "https://studio.example.com:8443/"
        );
    }

    #[test]
    fn normalize_refuses_unsafe_addresses() {
        for bad in [
            "",
            "http://studio.example.com",
            "https://user:pass@studio.example.com",
            "https://localhost",
            "file:///etc/passwd",
            "javascript:alert(1)",
        ] {
            assert!(normalize_url(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn host_allowed_covers_studio_and_access_only() {
        let home = "https://studio.example.com/";
        let ok = |u: &str| host_allowed(&Url::parse(u).unwrap(), home);
        assert!(ok("https://studio.example.com/#/kanban"));
        assert!(ok(
            "https://team.cloudflareaccess.com/cdn-cgi/access/login/x"
        ));
        assert!(!ok("http://studio.example.com/"));
        assert!(!ok("https://evil.example.com/"));
        assert!(!ok("https://studio.example.com.evil.net/"));
        assert!(!ok("https://notcloudflareaccess.com/"));
    }

    #[test]
    fn sign_in_page_is_the_access_host() {
        assert!(on_sign_in_page(
            "https://team.cloudflareaccess.com/cdn-cgi/access/login/x"
        ));
        assert!(!on_sign_in_page("https://studio.example.com/#/home"));
        assert!(!on_sign_in_page("not a url"));
    }
}
