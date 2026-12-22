//! Pure helpers for ntfy URLs and topic names.

use url::Url;

/// Accepts `ntfy.sh`, `https://ntfy.sh/`, `http://10.0.0.5:8080` and so on, without a trailing slash.
pub fn normalize_base_url(input: &str) -> Option<String> {
    let text = input.trim().trim_end_matches('/');
    // A bare scheme such as "https://" would otherwise become a host called "https".
    if text.ends_with(':') {
        return None;
    }
    let text = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    let url = Url::parse(&text).ok()?;
    let plain =
        url.query().is_none() && url.fragment().is_none() && url.username().is_empty() && url.password().is_none();
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none_or(str::is_empty) || !plain {
        return None;
    }
    Some(url.as_str().trim_end_matches('/').to_owned())
}

/// One stream for several topics: `/<t1>,<t2>/json?since=<unix time>`.
pub fn stream_url(base: &str, topics: &[String], since: Option<i64>) -> String {
    let mut url = format!("{base}/{}/json", topics.join(","));
    if let Some(since) = since {
        url.push_str(&format!("?since={since}"));
    }
    url
}

pub fn is_valid_topic(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Topics on ntfy.sh are public: anyone who knows the name can read them, so offer an unguessable one.
pub fn random_topic_name() -> String {
    format!("desktop-{}", &uuid::Uuid::new_v4().simple().to_string()[..16])
}

/// `ntfy://ntfy.sh/mytopic` to (`https://ntfy.sh`, `mytopic`). `?secure=false` selects plain HTTP, as in the
/// Android app's links.
pub fn parse_subscribe_url(link: &str) -> Option<(String, String)> {
    let url = Url::parse(link).ok().filter(|u| u.scheme() == "ntfy")?;
    let topic = url.path().trim_matches('/').to_owned();
    if !is_valid_topic(&topic) {
        return None;
    }
    let scheme = if url.query_pairs().any(|(k, v)| k == "secure" && v == "false") {
        "http"
    } else {
        "https"
    };
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    Some((
        normalize_base_url(&format!("{scheme}://{}{port}", url.host_str()?))?,
        topic,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_urls() {
        for (input, want) in [
            ("ntfy.sh", Some("https://ntfy.sh")),
            (" https://ntfy.sh/ ", Some("https://ntfy.sh")),
            ("http://10.0.0.5:8080", Some("http://10.0.0.5:8080")),
            ("https://example.com/ntfy/", Some("https://example.com/ntfy")),
            ("https://", None),
            ("", None),
            ("ftp://example.com", None),
            ("https://user:pw@example.com", None),
        ] {
            assert_eq!(normalize_base_url(input).as_deref(), want, "{input}");
        }
    }

    #[test]
    fn stream_urls() {
        let topics = ["a".to_owned(), "b".to_owned()];
        assert_eq!(stream_url("https://ntfy.sh", &topics, None), "https://ntfy.sh/a,b/json");
        assert_eq!(
            stream_url("https://ntfy.sh", &topics, Some(7)),
            "https://ntfy.sh/a,b/json?since=7"
        );
    }

    #[test]
    fn topics() {
        assert!(is_valid_topic("my-topic_1") && is_valid_topic(&random_topic_name()));
        assert!(
            !is_valid_topic("") && !is_valid_topic("a/b") && !is_valid_topic("a,b") && !is_valid_topic(&"a".repeat(65))
        );
    }

    #[test]
    fn subscribe_links() {
        let link = |s: &str| parse_subscribe_url(s);
        assert_eq!(
            link("ntfy://ntfy.sh/news"),
            Some(("https://ntfy.sh".into(), "news".into()))
        );
        assert_eq!(
            link("ntfy://10.0.0.5:8080/news?secure=false"),
            Some(("http://10.0.0.5:8080".into(), "news".into()))
        );
        assert_eq!(link("ntfy://ntfy.sh/"), None);
        assert_eq!(link("https://ntfy.sh/news"), None);
    }
}
