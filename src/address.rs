//! Turns what the user typed in the address bar into a URL.

use std::path::Path;

use url::Url;

use crate::config::SEARCH_URL;

/// Returns `None` if there is nothing to open.
pub fn parse(input: &str) -> Option<Url> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }

    let path = Path::new(input);
    if path.is_absolute() && path.exists() {
        return Url::from_file_path(path).ok();
    }

    let has_scheme =
        input.contains("://") || input.starts_with("about:") || input.starts_with("data:");
    if has_scheme && let Ok(url) = Url::parse(input) {
        return Some(url);
    }

    if !input.contains(char::is_whitespace)
        && let Some(url) = parse_host(input)
    {
        return Some(url);
    }

    Some(search(input))
}

/// Handles addresses typed without a scheme, such as `example.com/page` or `localhost:3000`.
fn parse_host(input: &str) -> Option<Url> {
    let url = Url::parse(&format!("https://{input}")).ok()?;
    let host = url.host_str()?;
    let is_local = host == "localhost" || host == "127.0.0.1" || host == "[::1]";
    if is_local {
        return Url::parse(&format!("http://{input}")).ok();
    }
    // Look at the typed text: the URL parser turns a plain number like `42` into an IP address.
    let typed_host = input.split(['/', '?', '#']).next()?;
    let looks_like_host = typed_host.contains('.')
        && !typed_host.starts_with('.')
        && !typed_host.ends_with('.')
        && !typed_host.contains('@');
    looks_like_host.then_some(url)
}

fn search(query: &str) -> Url {
    Url::parse_with_params(SEARCH_URL, [("q", query)]).expect("SEARCH_URL must be a valid URL")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(input: &str) -> String {
        parse(input).unwrap().to_string()
    }

    #[test]
    fn empty_input_opens_nothing() {
        assert_eq!(parse("   "), None);
    }

    #[test]
    fn full_urls_are_kept() {
        assert_eq!(
            parsed("http://example.com/a?b=c"),
            "http://example.com/a?b=c"
        );
        assert_eq!(parsed("about:blank"), "about:blank");
    }

    #[test]
    fn bare_hosts_use_https() {
        assert_eq!(parsed(" example.com/page "), "https://example.com/page");
        assert_eq!(parsed("example.com:8443"), "https://example.com:8443/");
    }

    #[test]
    fn local_servers_use_http() {
        assert_eq!(parsed("localhost:3000/x"), "http://localhost:3000/x");
        assert_eq!(parsed("127.0.0.1"), "http://127.0.0.1/");
    }

    #[test]
    fn everything_else_is_a_search() {
        for query in ["rust", "what is 1.5 + 2", "42", "me@example.com", "wait..."] {
            let url = parse(query).unwrap();
            assert!(url.as_str().starts_with(SEARCH_URL), "{query} became {url}");
            assert_eq!(url.query_pairs().next().unwrap().1, query);
        }
    }

    #[test]
    fn home_page_is_valid() {
        assert!(Url::parse(crate::config::HOME_PAGE).is_ok());
    }
}
