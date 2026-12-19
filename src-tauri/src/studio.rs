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

/// Exact hosts of the "Cloudflare" sign-in method of Access: the
/// account login the Access page links to, and the challenge frame
/// that login embeds. Found by running it: without them the sign-in
/// button did nothing, because the link was sent to the system
/// browser, where the session cannot reach this view.
/// `github.com` is one of the sign-in choices that login offers and
/// is not in the shared account allowlist.
const CLOUDFLARE_LOGIN_HOSTS: &[&str] = &[
    "dash.cloudflare.com",
    "challenges.cloudflare.com",
    "github.com",
];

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

/// Whether a Studio view may load `url`: the Studio site itself, its
/// Cloudflare Access sign-in, or the Cloudflare account login behind
/// it. Google, Apple, Microsoft and Facebook sign-in are covered by
/// the shared account allowlist; other identity providers are not
/// allowed yet.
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
        || CLOUDFLARE_LOGIN_HOSTS.contains(&host.as_str())
}

/// True when the last page seen was the dashboard itself. Any other
/// host is a step of the sign-in (Access, the Cloudflare login, an
/// identity provider), so the row must not claim to be signed in.
pub fn on_dashboard(last_url: &str, studio_home: &str) -> bool {
    let host = |u: &str| {
        Url::parse(u)
            .ok()
            .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
    };
    match (host(last_url), host(studio_home)) {
        (Some(last), Some(home)) => last == home,
        _ => false,
    }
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
        assert!(ok("https://dash.cloudflare.com/oauth2/auth?client_id=x"));
        assert!(ok("https://challenges.cloudflare.com/turnstile/v0/api.js"));
        assert!(!ok("https://evil.dash.cloudflare.com/"));
        assert!(ok("https://github.com/login/oauth/authorize"));
        assert!(!ok("https://www.cloudflare.com/"));
        assert!(!ok("http://studio.example.com/"));
        assert!(!ok("https://evil.example.com/"));
        assert!(!ok("https://studio.example.com.evil.net/"));
        assert!(!ok("https://notcloudflareaccess.com/"));
    }

    #[test]
    fn signed_in_only_on_the_dashboard_host() {
        let home = "https://studio.example.com/";
        assert!(on_dashboard("https://studio.example.com/#/home", home));
        assert!(!on_dashboard(
            "https://team.cloudflareaccess.com/cdn-cgi/access/login/x",
            home
        ));
        assert!(!on_dashboard("https://dash.cloudflare.com/login", home));
        assert!(!on_dashboard("not a url", home));
    }
}
