use std::time::Duration;

use a2m_connect::connect::{ConnectError, ProbeOutcome, launch_url, normalize_server_url, probe};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
    time::timeout,
};
use url::Url;

// Serve one response and return the actual request line. Await the task in each test
// so failures in the stub are reported and no detached server survives the test.
async fn server(status: &str) -> (Url, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let response = format!(
        "HTTP/1.1 {status}\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let task = tokio::spawn(async move {
        timeout(Duration::from_secs(10), async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                assert!(head.len() < 16 * 1024, "request head is too large");
                head.push(socket.read_u8().await.unwrap());
            }
            let head = String::from_utf8(head).unwrap();
            let line = head.lines().next().unwrap().to_owned();
            socket.write_all(response.as_bytes()).await.unwrap();
            line
        })
        .await
        .expect("stub request timed out")
    });
    (url, task)
}

#[test]
fn normalize_adds_http_scheme() {
    for input in ["mlk-server:3000", "  mlk-server:3000  "] {
        assert_eq!(
            normalize_server_url(input).unwrap().as_str(),
            "http://mlk-server:3000/"
        );
    }
}

#[test]
fn normalize_keeps_https_and_port() {
    for input in ["https://h:3443", "https://user:password@h:3443/x"] {
        assert_eq!(
            normalize_server_url(input).unwrap().as_str(),
            "https://h:3443/"
        );
    }
}

#[test]
fn normalize_drops_path_query_and_trailing_slash() {
    assert_eq!(
        normalize_server_url("https://h/x/?token=a#f")
            .unwrap()
            .as_str(),
        "https://h/"
    );
}

#[test]
fn normalize_rejects_garbage() {
    for input in ["", "   ", "http://", "ftp://h"] {
        assert_eq!(normalize_server_url(input), Err(ConnectError::InvalidUrl));
    }
}

#[test]
fn normalize_ignores_scheme_text_in_query() {
    assert_eq!(
        normalize_server_url("mlk-server:3000/?next=https://x")
            .unwrap()
            .as_str(),
        "http://mlk-server:3000/"
    );
}

#[test]
fn normalize_ignores_scheme_text_in_path_and_fragment() {
    for input in ["h:3000/a://b", "h:3000/#x://y"] {
        assert_eq!(
            normalize_server_url(input).unwrap().as_str(),
            "http://h:3000/"
        );
    }
}

#[test]
fn normalize_still_rejects_ftp() {
    assert_eq!(
        normalize_server_url("ftp://h"),
        Err(ConnectError::InvalidUrl)
    );
}

#[test]
fn launch_url_omits_empty_token() {
    let server = Url::parse("https://h/?token=old").unwrap();
    let url = launch_url(&server, "");
    assert_eq!(url.as_str(), "https://h/");
    assert_eq!(url.query(), None);
    assert_eq!(server.as_str(), "https://h/?token=old");
}

#[test]
fn launch_url_encodes_token() {
    let server = Url::parse("https://h/?token=old").unwrap();
    let url = launch_url(&server, "a b&c");
    assert_eq!(
        url.query_pairs().into_owned().collect::<Vec<_>>(),
        vec![("token".to_owned(), "a b&c".to_owned())]
    );
    assert_eq!(url.path(), "/");
    assert_eq!(server.as_str(), "https://h/?token=old");
}

#[tokio::test]
async fn probe_ok_on_302() {
    let (url, task) = server("302 Found").await;
    assert_eq!(probe(&url, "").await, Ok(ProbeOutcome::Authenticated));
    task.await.unwrap();
}

#[tokio::test]
async fn probe_ok_on_200() {
    let (url, task) = server("200 OK").await;
    assert_eq!(probe(&url, "").await, Ok(ProbeOutcome::Open));
    assert_eq!(task.await.unwrap(), "GET / HTTP/1.1");
}

#[tokio::test]
async fn probe_bad_token_on_401() {
    let (url, task) = server("401 Unauthorized").await;
    assert_eq!(probe(&url, "wrong").await, Err(ConnectError::BadToken));
    task.await.unwrap();
}

#[tokio::test]
async fn probe_host_not_allowed_on_403() {
    let (url, task) = server("403 Forbidden").await;
    assert_eq!(probe(&url, "").await, Err(ConnectError::HostNotAllowed));
    task.await.unwrap();
}

#[tokio::test]
async fn probe_unreachable_when_nothing_listens() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    drop(listener);
    let error = probe(&url, "sekret").await.unwrap_err();
    assert!(
        matches!(&error, ConnectError::Unreachable(message) if message.ends_with(&format!(" ({})", url.origin().ascii_serialization())))
    );
    let message = error.to_string();
    assert!(!message.contains("sekret"));
    assert!(!message.contains("token="));
    assert!(!message.contains('?'));
}

#[tokio::test]
async fn probe_unreachable_shows_only_origin() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let url = Url::parse(&format!(
        "{origin}/private-path?existing=private-query#private-fragment"
    ))
    .unwrap();
    drop(listener);
    let error = probe(&url, "sekret").await.unwrap_err();
    assert!(
        matches!(&error, ConnectError::Unreachable(message) if message.ends_with(&format!(" ({origin})")))
    );
    let message = error.to_string();
    assert!(!message.contains("sekret"));
    assert!(!message.contains("token="));
    assert!(!message.contains('?'));
    assert!(!message.contains("private-path"));
    assert!(!message.contains("private-query"));
    assert!(!message.contains("private-fragment"));
}

#[tokio::test]
async fn probe_unreachable_on_500() {
    let (url, task) = server("500 Internal Server Error").await;
    let error = probe(&url, "sekret").await.unwrap_err();
    assert!(matches!(&error, ConnectError::Unreachable(message) if message == "HTTP 500"));
    assert!(error.to_string() == "Cannot reach the server: HTTP 500");
    task.await.unwrap();
}

#[tokio::test]
async fn probe_unreachable_on_other_3xx() {
    let (url, task) = server("301 Moved Permanently").await;
    assert_eq!(
        probe(&url, "sekret").await,
        Err(ConnectError::Unreachable("HTTP 301".to_owned()))
    );
    task.await.unwrap();
}

#[tokio::test]
async fn probe_unreachable_on_204() {
    let (url, task) = server("204 No Content").await;
    assert_eq!(
        probe(&url, "sekret").await,
        Err(ConnectError::Unreachable("HTTP 204".to_owned()))
    );
    task.await.unwrap();
}

#[tokio::test]
async fn probe_sends_token_in_query() {
    let (url, task) = server("200 OK").await;
    assert_eq!(probe(&url, "sekret").await, Ok(ProbeOutcome::Open));
    assert_eq!(task.await.unwrap(), "GET /?token=sekret HTTP/1.1");
}

#[test]
fn normalize_strips_userinfo() {
    let url = normalize_server_url("http://user:pass@h:3000/x")
        .unwrap()
        .to_string();
    assert_eq!(url, "http://h:3000/");
    assert!(!url.contains("user"));
    assert!(!url.contains("pass"));
}

#[test]
fn normalize_accepts_ipv6_host() {
    assert_eq!(
        normalize_server_url("http://[::1]:3000").unwrap().as_str(),
        "http://[::1]:3000/"
    );
}

#[test]
fn normalize_adds_scheme_to_ipv6_host() {
    assert_eq!(
        normalize_server_url("[::1]:3000").unwrap().as_str(),
        "http://[::1]:3000/"
    );
}

#[test]
fn normalize_lowercases_scheme_and_host() {
    assert_eq!(
        normalize_server_url("HTTP://MLK-Server:3000")
            .unwrap()
            .as_str(),
        "http://mlk-server:3000/"
    );
}

#[test]
fn normalize_keeps_default_port_off() {
    assert_eq!(
        normalize_server_url("https://h:443").unwrap().as_str(),
        "https://h/"
    );
}

#[test]
fn launch_url_replaces_existing_query() {
    let mut server = Url::parse("http://h/").unwrap();
    server.set_query(Some("a=1"));
    assert_eq!(
        launch_url(&server, "t")
            .query_pairs()
            .into_owned()
            .collect::<Vec<_>>(),
        vec![("token".to_owned(), "t".to_owned())]
    );
}
