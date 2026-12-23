//! One-shot requests: publishing, action buttons and connection tests.

use std::time::Duration;

use reqwest::header::HeaderValue;
use reqwest::{Client, Method, RequestBuilder, Response};
use serde::Deserialize;

use crate::config::Auth;
use crate::message::Action;

const TIMEOUT: Duration = Duration::from_secs(20);

/// What a server's sign-in sends.
#[derive(Clone, PartialEq, Eq)]
pub enum Login {
    Basic { username: String, password: String },
    Token(String),
}

impl Login {
    pub fn new(auth: Auth, username: &str, secret: &str) -> Option<Self> {
        match auth {
            _ if secret.is_empty() => None,
            Auth::None => None,
            Auth::Basic => Some(Self::Basic {
                username: username.to_owned(),
                password: secret.to_owned(),
            }),
            Auth::Token => Some(Self::Token(secret.to_owned())),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Http { status: u16, message: Option<String> },
    Network(String),
    InvalidAction,
    InvalidHeader,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http {
                status: status @ (401 | 403),
                ..
            } => write!(f, "Not authorized ({status}). Check the server's sign-in."),
            Self::Http { status: 404, .. } => f.write_str("Not found (404). Check the server address."),
            Self::Http { status: 429, .. } => f.write_str("Rate limited by the server (429)."),
            Self::Http {
                status,
                message: Some(message),
            } => write!(f, "{message} ({status})"),
            Self::Http { status, message: None } => write!(f, "The server answered HTTP {status}."),
            Self::Network(message) => f.write_str(message),
            Self::InvalidAction => f.write_str("The action has no valid address."),
            Self::InvalidHeader => f.write_str("The title and tags must each fit on one line."),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(err: reqwest::Error) -> Self {
        // reqwest's own text repeats the URL, topic names included.
        let mut cause: &dyn std::error::Error = &err;
        while let Some(source) = cause.source() {
            cause = source;
        }
        Self::Network(if err.is_timeout() {
            "Timed out".into()
        } else if err.is_connect() {
            format!("Can't connect: {cause}")
        } else if err.is_builder() {
            "The address is not valid".into()
        } else {
            format!("Connection lost: {cause}")
        })
    }
}

/// Turns a non-2xx answer into an error with ntfy's own message, `{"code":40101,"error":"unauthorized"}`.
pub(crate) async fn check(mut response: Response) -> Result<Response, Error> {
    if response.status().is_success() {
        return Ok(response);
    }
    #[derive(Deserialize)]
    struct Body {
        error: Option<String>,
    }
    let status = response.status().as_u16();
    let mut body = Vec::new();
    while let Ok(Some(chunk)) = response.chunk().await {
        body.extend_from_slice(&chunk);
        if body.len() > 4096 {
            break;
        }
    }
    Err(Error::Http {
        status,
        message: serde_json::from_slice::<Body>(&body).ok().and_then(|b| b.error),
    })
}

pub(crate) fn authorized(request: RequestBuilder, login: Option<&Login>) -> RequestBuilder {
    match login {
        Some(Login::Basic { username, password }) => request.basic_auth(username, Some(password)),
        Some(Login::Token(token)) => request.bearer_auth(token),
        None => request,
    }
}

/// A message to publish.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outgoing {
    pub text: String,
    pub title: Option<String>,
    /// 1 to 5.
    pub priority: Option<u8>,
    pub tags: Option<String>,
    /// What clicking the message opens.
    pub click: Option<String>,
}

pub async fn publish(
    client: &Client,
    base: &str,
    topic: &str,
    message: Outgoing,
    login: Option<&Login>,
) -> Result<(), Error> {
    let mut request = client.post(format!("{base}/{topic}")).timeout(TIMEOUT);
    let priority = message.priority.map(|p| p.to_string());
    for (name, value) in [
        ("X-Title", message.title),
        ("X-Priority", priority),
        ("X-Tags", message.tags),
        ("X-Click", message.click),
    ] {
        if let Some(value) = value {
            // From bytes: ntfy reads UTF-8 here, which reqwest refuses in a string.
            let value = HeaderValue::from_bytes(value.as_bytes()).map_err(|_| Error::InvalidHeader)?;
            request = request.header(name, value);
        }
    }
    let request = request.body(message.text);
    check(authorized(request, login).send().await?).await.map(drop)
}

/// Runs an `http` action button. Never sends the server's credentials: the action can point anywhere and carries
/// its own headers.
pub async fn perform(client: &Client, action: &Action) -> Result<(), Error> {
    let url = action.url.as_deref().ok_or(Error::InvalidAction)?;
    let method = action.method.as_deref().unwrap_or("POST").to_uppercase();
    let method = Method::from_bytes(method.as_bytes()).map_err(|_| Error::InvalidAction)?;
    let mut request = client.request(method, url).timeout(TIMEOUT);
    for (name, value) in &action.headers {
        request = request.header(name, value);
    }
    if let Some(body) = &action.body {
        request = request.body(body.clone());
    }
    check(request.send().await?).await.map(drop)
}

/// Checks the server answers and, with credentials, that they work.
pub async fn test_connection(client: &Client, base: &str, login: Option<&Login>) -> Result<(), Error> {
    check(client.get(format!("{base}/v1/health")).timeout(TIMEOUT).send().await?).await?;
    if login.is_some() {
        let account = client.get(format!("{base}/v1/account")).timeout(TIMEOUT);
        check(authorized(account, login).send().await?).await?;
    }
    Ok(())
}
