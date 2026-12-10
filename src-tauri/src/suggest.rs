//! Live search suggestions. Only used when the user turns the setting on:
//! it sends what they type to DuckDuckGo's suggestion endpoint.

use std::time::Duration;

pub async fn live(query: &str) -> Vec<String> {
    let url = format!("https://duckduckgo.com/ac/?type=list&q={}", encode(query));
    let fetch = async {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(2)).build().ok()?;
        let body: serde_json::Value = client.get(url).send().await.ok()?.json().await.ok()?;
        // type=list format: ["query", ["s1", "s2", ...]]
        let list = body.get(1)?.as_array()?;
        Some(list.iter().filter_map(|v| v.as_str().map(String::from)).take(4).collect::<Vec<_>>())
    };
    fetch.await.unwrap_or_default()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
