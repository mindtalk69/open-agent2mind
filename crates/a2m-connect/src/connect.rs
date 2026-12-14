//! Server URL normalization, token-bearing launch URLs, and a Tauri-free connection probe.

use std::time::Duration;

use url::Url;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ConnectError {
    #[error("Enter a server address like http://host:7317")]
    InvalidUrl,
    #[error("Cannot reach the server: {0}")]
    Unreachable(String),
    #[error("The token was rejected")]
    BadToken,
    #[error("The server refused this host. Set A2M_TOKEN on the server to allow remote access")]
    HostNotAllowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOutcome {
    Authenticated,
    Open,
}

/// Accept an HTTP(S) server address and retain only its scheme, host, and port.
pub fn normalize_server_url(input: &str) -> Result<Url, ConnectError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ConnectError::InvalidUrl);
    }

    let has_scheme = input.split_once("://").is_some_and(|(scheme, _)| {
        let mut bytes = scheme.bytes();
        bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'))
    });
    let address = if has_scheme {
        input.to_owned()
    } else {
        format!("http://{input}")
    };
    let mut server = Url::parse(&address).map_err(|_| ConnectError::InvalidUrl)?;
    if !matches!(server.scheme(), "http" | "https") || server.host().is_none() {
        return Err(ConnectError::InvalidUrl);
    }

    server
        .set_username("")
        .map_err(|_| ConnectError::InvalidUrl)?;
    server
        .set_password(None)
        .map_err(|_| ConnectError::InvalidUrl)?;
    server.set_path("/");
    server.set_query(None);
    server.set_fragment(None);
    Ok(server)
}

/// Replace any existing query with the supplied token, omitting an empty token.
pub fn launch_url(server: &Url, token: &str) -> Url {
    let mut url = server.clone();
    url.set_query(None);
    if !token.is_empty() {
        url.query_pairs_mut().append_pair("token", token);
    }
    url
}

/// Check the server's login response without following its redirect or exposing the token.
pub async fn probe(server: &Url, token: &str) -> Result<ProbeOutcome, ConnectError> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|error| unreachable(error, server))?;
    let response = client
        .get(launch_url(server, token))
        .send()
        .await
        .map_err(|error| unreachable(error, server))?;

    match response.status().as_u16() {
        302 => Ok(ProbeOutcome::Authenticated),
        200 => Ok(ProbeOutcome::Open),
        401 => Err(ConnectError::BadToken),
        403 => Err(ConnectError::HostNotAllowed),
        status => Err(ConnectError::Unreachable(format!("HTTP {status}"))),
    }
}

fn unreachable(error: reqwest::Error, server: &Url) -> ConnectError {
    // Request errors can include the full URL, including the login token.
    ConnectError::Unreachable(format!(
        "{} ({})",
        error.without_url(),
        server.origin().ascii_serialization()
    ))
}
