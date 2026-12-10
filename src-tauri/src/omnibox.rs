use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SearchEngine {
    #[default]
    DuckDuckGo,
    Brave,
    Startpage,
    Google,
    Bing,
    Custom(String),
}

impl SearchEngine {
    pub fn search_url(&self, q: &str) -> String {
        let q = encode(q);
        match self {
            SearchEngine::DuckDuckGo => format!("https://duckduckgo.com/?q={q}"),
            SearchEngine::Brave => format!("https://search.brave.com/search?q={q}"),
            SearchEngine::Startpage => format!("https://www.startpage.com/do/search?q={q}"),
            SearchEngine::Google => format!("https://www.google.com/search?q={q}"),
            SearchEngine::Bing => format!("https://www.bing.com/search?q={q}"),
            SearchEngine::Custom(template) => template.replace("%s", &q),
        }
    }

    /// Human name shown in the address bar ("Search DuckDuckGo for ...").
    pub fn display_name(&self) -> &str {
        match self {
            SearchEngine::DuckDuckGo => "DuckDuckGo",
            SearchEngine::Brave => "Brave Search",
            SearchEngine::Startpage => "Startpage",
            SearchEngine::Google => "Google",
            SearchEngine::Bing => "Bing",
            SearchEngine::Custom(_) => "your search engine",
        }
    }
}

/// Percent-encodes everything except RFC 3986 unreserved characters.
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

const SCHEMES: [&str; 4] = ["http://", "https://", "file://", "about:"];

/// Turns what the user typed into the address bar into a URL to load.
pub fn resolve_input(input: &str, engine: &SearchEngine) -> String {
    let input = input.trim();
    let lower = input.to_ascii_lowercase();
    if SCHEMES.iter().any(|s| lower.starts_with(s)) {
        if lower.starts_with("about:") {
            return input.to_string();
        }
        if let Ok(url) = url::Url::parse(input) {
            return url.to_string();
        }
    }
    if input.is_empty() || input.chars().any(char::is_whitespace) {
        return engine.search_url(input);
    }
    let host_port = input.split(['/', '?', '#']).next().unwrap_or("");
    let host = match host_port.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => host_port,
    };
    let host_lower = host.to_ascii_lowercase();
    let scheme = if host_lower == "localhost"
        || host.parse::<std::net::Ipv4Addr>().is_ok()
        || host_lower.ends_with(".local")
    {
        "http"
    } else if looks_like_domain(host) {
        "https"
    } else {
        return engine.search_url(input);
    };
    match url::Url::parse(&format!("{scheme}://{input}")) {
        Ok(url) => url.to_string(),
        Err(_) => engine.search_url(input),
    }
}

fn looks_like_domain(host: &str) -> bool {
    let mut labels = host.split('.');
    let Some(tld) = labels.next_back() else { return false };
    host.contains('.')
        && tld.len() >= 2
        && tld.chars().all(|c| c.is_alphabetic())
        && host.split('.').all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_urls_and_searches() {
        let e = SearchEngine::DuckDuckGo;
        assert_eq!(resolve_input("example.com", &e), "https://example.com/");
        assert_eq!(resolve_input("http://example.com", &e), "http://example.com/");
        assert_eq!(resolve_input("localhost:3000", &e), "http://localhost:3000/");
        assert_eq!(resolve_input("192.168.1.1", &e), "http://192.168.1.1/");
        assert_eq!(resolve_input("foo.local", &e), "http://foo.local/");
        assert_eq!(resolve_input("about:blank", &e), "about:blank");
        assert_eq!(resolve_input("file:///C:/x.html", &e), "file:///C:/x.html");
        assert_eq!(resolve_input("rust lang 1.0", &e), "https://duckduckgo.com/?q=rust%20lang%201.0");
        assert_eq!(resolve_input("  hello  ", &e), "https://duckduckgo.com/?q=hello");
        assert_eq!(resolve_input("what is a.b", &e), "https://duckduckgo.com/?q=what%20is%20a.b");
        assert_eq!(resolve_input("example.com/path?x=1", &e), "https://example.com/path?x=1");
    }

    #[test]
    fn custom_engine_substitutes_placeholder() {
        assert_eq!(
            SearchEngine::Custom("https://s.io/?q=%s".into()).search_url("a b"),
            "https://s.io/?q=a%20b"
        );
    }

    #[test]
    fn engines_have_expected_urls() {
        assert_eq!(SearchEngine::Brave.search_url("x"), "https://search.brave.com/search?q=x");
        assert_eq!(SearchEngine::Google.search_url("a&b"), "https://www.google.com/search?q=a%26b");
    }
}
