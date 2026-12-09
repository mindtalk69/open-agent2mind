//! HTTP + SSE client for agent2mind (Phase-1 task T1). Read-only: GET routes only (PRD R8).

mod live;
pub mod sse;
pub use live::{LiveEvent, ResyncHandle, StreamStatus};

use std::time::Duration;

use a2m_api::Route;
use serde::de::DeserializeOwned;

/// Connection settings. The optional token is sent only as a Bearer header.
pub struct Config {
    pub base_url: String,
    pub token: Option<String>,
}

/// A read-only client. All HTTP access goes through the private GET request builder.
pub struct Client {
    http: reqwest::Client,
    base_url: reqwest::Url,
    token: Option<String>,
    // Private so loopback tests can use short deadlines without public configuration.
    json_timeout: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HTTP transport failed: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("HTTP request returned status {code}")]
    HttpStatus { code: u16 },
    #[error("JSON decoding failed: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("invalid client configuration: {0}")]
    InvalidConfig(&'static str),
    #[error("stream connection timed out")]
    ConnectTimeout,
    #[error("expected a text/event-stream response")]
    InvalidStream,
}

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const JSON_TIMEOUT: Duration = Duration::from_secs(45);

impl Client {
    pub fn new(cfg: Config) -> Result<Client, Error> {
        let mut base_url = reqwest::Url::parse(&cfg.base_url)
            .map_err(|_| Error::InvalidConfig("base_url must be an absolute HTTP(S) URL"))?;
        if !matches!(base_url.scheme(), "http" | "https") || base_url.host_str().is_none() {
            return Err(Error::InvalidConfig(
                "base_url must be an absolute HTTP(S) URL",
            ));
        }
        if !base_url.username().is_empty() || base_url.password().is_some() {
            return Err(Error::InvalidConfig(
                "base_url must not contain credentials; configure token instead",
            ));
        }
        base_url.set_query(None);
        base_url.set_fragment(None);
        let client = Client {
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(REQUEST_TIMEOUT)
                .build()?,
            base_url,
            token: cfg.token,
            json_timeout: JSON_TIMEOUT,
        };
        // Validate header values now, rather than failing on every later request.
        client.request(&Route::State).build()?;
        Ok(client)
    }

    pub async fn get<T: DeserializeOwned>(&self, route: &Route) -> Result<T, Error> {
        let response = self
            .request(route)
            .timeout(self.json_timeout)
            .send()
            .await?;
        let response = checked_response(response)?;
        let body = response.bytes().await?;
        Ok(serde_json::from_slice(&body)?)
    }

    fn request(&self, route: &Route) -> reqwest::RequestBuilder {
        let (path, query) = route.path_and_query();
        let mut url = self.base_url.clone();
        {
            let mut segments = url
                .path_segments_mut()
                .expect("HTTP(S) URL supports path segments");
            segments.pop_if_empty();
            match route {
                Route::Plan { id } => {
                    segments.extend(["api", "plans", id]);
                }
                Route::ProjectFleet { name } => {
                    segments.extend(["api", "projects", name, "fleet"]);
                }
                _ => {
                    segments.extend(path.trim_start_matches('/').split('/'));
                }
            }
        }
        let request = self.http.get(url).query(&query);
        match &self.token {
            Some(token) => request.bearer_auth(token),
            None => request,
        }
    }
}

fn checked_response(response: reqwest::Response) -> Result<reqwest::Response, Error> {
    if response.status().is_success() {
        Ok(response)
    } else {
        Err(Error::HttpStatus {
            code: response.status().as_u16(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use a2m_api::{LiveSource, Route};

    fn client(token: Option<&str>) -> Client {
        Client::new(Config {
            base_url: "http://localhost:3000/".into(),
            token: token.map(str::to_owned),
        })
        .unwrap()
    }

    async fn delayed_json(
        json_timeout: Duration,
        delay_body: bool,
    ) -> Result<serde_json::Value, Error> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut client = Client::new(Config {
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            token: None,
        })
        .unwrap();
        client.json_timeout = json_timeout;
        let server = async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            assert!(request.starts_with(b"GET /api/assessments HTTP/1.1\r\n"));
            let headers = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n";
            if delay_body {
                socket.write_all(headers).await.unwrap();
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            // The client may have closed the connection after its deadline.
            if !delay_body && socket.write_all(headers).await.is_err() {
                return;
            }
            let _ = socket.write_all(br#"{"ok":true}"#).await;
        };
        tokio::time::timeout(Duration::from_secs(5), async {
            let (result, ()) =
                tokio::join!(client.get::<serde_json::Value>(&Route::Assessments), server);
            result
        })
        .await
        .expect("loopback JSON request should finish")
    }

    #[tokio::test]
    async fn delayed_json_within_deadline_succeeds() {
        for delay_body in [false, true] {
            let response = delayed_json(Duration::from_secs(3), delay_body)
                .await
                .unwrap();
            assert_eq!(response, serde_json::json!({"ok": true}));
        }
    }

    #[tokio::test]
    async fn delayed_json_past_deadline_returns_transport_timeout() {
        for delay_body in [false, true] {
            let error = delayed_json(Duration::from_millis(200), delay_body)
                .await
                .unwrap_err();
            assert!(matches!(error, Error::Transport(error) if error.is_timeout()));
        }
    }

    #[tokio::test]
    async fn redirects_return_an_error_without_a_second_request() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::new(Config {
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            token: None,
        })
        .unwrap();
        let server = tokio::spawn(async move {
            let mut requests = 0;
            while let Ok(Ok((mut socket, _))) =
                tokio::time::timeout(Duration::from_millis(200), listener.accept()).await
            {
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                }
                requests += 1;
                let response = if requests == 1 {
                    "HTTP/1.1 302 Found\r\nLocation: /outside-allowlist\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"
                };
                socket.write_all(response.as_bytes()).await.unwrap();
            }
            requests
        });
        let result = client.get::<serde_json::Value>(&Route::State).await;
        let requests = server.await.unwrap();
        assert!(matches!(result, Err(Error::HttpStatus { code: 302 })));
        assert_eq!(requests, 1);
    }

    #[test]
    fn bearer_header_is_present_only_when_configured() {
        for token in [None, Some("test-token")] {
            let request = client(token).request(&Route::State).build().unwrap();
            assert_eq!(
                request
                    .headers()
                    .get(reqwest::header::AUTHORIZATION)
                    .map(|h| h.to_str().unwrap()),
                token.map(|_| "Bearer test-token")
            );
        }
    }

    #[test]
    fn query_values_are_encoded_and_round_trip() {
        let request = client(None)
            .request(&Route::LiveState {
                source: LiveSource::Orca,
                run: Some("run & other=bad/+?日本語".into()),
                since: Some(42),
                boot: Some("boot&since=0".into()),
            })
            .build()
            .unwrap();
        assert_eq!(request.url().path(), "/api/live/state");
        assert_eq!(
            request.url().query_pairs().collect::<Vec<_>>(),
            vec![
                ("source".into(), "orca".into()),
                ("run".into(), "run & other=bad/+?日本語".into()),
                ("since".into(), "42".into()),
                ("boot".into(), "boot&since=0".into()),
            ]
        );
    }

    #[test]
    fn every_route_builds_a_get_request() {
        let client = client(None);
        let routes = [
            Route::State,
            Route::LiveStream {
                source: LiveSource::Dispatch,
                run: None,
            },
            Route::LiveState {
                source: LiveSource::Dispatch,
                run: None,
                since: None,
                boot: None,
            },
            Route::Plans,
            Route::Plan { id: "p1".into() },
            Route::Assessments,
            Route::Coordination,
            Route::CoordinationInbox { limit: Some(10) },
            Route::Notices,
            Route::RunsLog {
                project: "project".into(),
                worktree: "tree".into(),
                offset: 5,
            },
            Route::OrcaOutput {
                dispatch: "dispatch".into(),
                cursor: Some("cursor".into()),
            },
            Route::ProjectFleet {
                name: "project".into(),
            },
            Route::Version,
            Route::ProjectsAudit,
            Route::OrchestratorProfiles,
            Route::Roles,
        ];
        for route in routes {
            let request = client.request(&route).build().unwrap();
            assert_eq!(request.method(), reqwest::Method::GET);
            assert_eq!(request.url().path(), route.path_and_query().0);
        }
    }

    #[test]
    fn invalid_configuration_is_rejected() {
        for base_url in [
            "not a url",
            "file:///tmp/state",
            "http://user:password@localhost",
            "http://user@localhost",
        ] {
            assert!(
                Client::new(Config {
                    base_url: base_url.into(),
                    token: None
                })
                .is_err()
            );
        }
        assert!(
            Client::new(Config {
                base_url: "http://localhost".into(),
                token: Some("bad\r\nheader".into())
            })
            .is_err()
        );
    }

    #[test]
    fn base_path_is_preserved_without_stale_query_or_fragment() {
        let client = Client::new(Config {
            base_url: "http://localhost/prefix/?stale=1#fragment".into(),
            token: None,
        })
        .unwrap();
        let request = client.request(&Route::Version).build().unwrap();
        assert_eq!(
            request.url().as_str(),
            "http://localhost/prefix/api/version"
        );
    }
}
