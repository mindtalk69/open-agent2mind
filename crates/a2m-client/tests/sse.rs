use std::{collections::BTreeMap, future::Future, time::Duration};

use a2m_api::{LiveMessage, LiveSource, LiveState};
use a2m_client::{Client, Config, LiveEvent, StreamStatus};
use a2m_model::{Applied, LiveStore};
use futures_util::{Stream, StreamExt, pin_mut};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::{Instant, timeout},
};

const SNAPSHOT: &str = include_str!("../../a2m-api/tests/fixtures/sse-initial-snapshot.json");
const PATCH: &str = include_str!("../../a2m-api/tests/fixtures/patch.json");
const CONNECTION: &str = include_str!("../../a2m-api/tests/fixtures/connection.json");
const STATE_PATCHES: &str = include_str!("../../a2m-api/tests/fixtures/state-patches.json");
const STATE_SNAPSHOT: &str = include_str!("../../a2m-api/tests/fixtures/state-snapshot.json");
const BOOT: &str = "00000000-0000-4000-8000-000000000001";

struct Request {
    line: String,
    headers: BTreeMap<String, String>,
    received_at: Instant,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    fn expect_route(&self, path: &str, since: Option<u64>) {
        let target = self.line.strip_prefix("GET ").expect("GET request");
        let target = target.strip_suffix(" HTTP/1.1").expect("HTTP/1.1 request");
        let url = reqwest::Url::parse(&format!("http://localhost{target}")).unwrap();
        assert_eq!(url.path(), path, "{}", self.line);
        let query: BTreeMap<_, _> = url.query_pairs().into_owned().collect();
        let mut expected = BTreeMap::from([("source".to_owned(), "dispatch".to_owned())]);
        if let Some(seq) = since {
            expected.insert("since".to_owned(), seq.to_string());
            expected.insert("boot".to_owned(), BOOT.to_owned());
        }
        assert_eq!(query, expected);
    }
}

struct FakeServer {
    listener: TcpListener,
    authorization: Option<String>,
}

impl FakeServer {
    async fn new(token: Option<&str>) -> (Self, Client) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::new(Config {
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            token: token.map(str::to_owned),
        })
        .unwrap();
        (
            Self {
                listener,
                authorization: token.map(|token| format!("Bearer {token}")),
            },
            client,
        )
    }

    // Each script owns the returned socket: dropping it ends a response, while keeping it
    // alive lets resync cancel an active SSE body. No detached server tasks survive a test.
    async fn accept(&self) -> (TcpStream, Request) {
        let (mut socket, _) = self.listener.accept().await.unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            assert!(head.len() < 16 * 1024, "request head is too large");
            head.push(socket.read_u8().await.unwrap());
        }
        let head = String::from_utf8(head).unwrap();
        let mut lines = head.split("\r\n");
        let request = Request {
            line: lines.next().unwrap().to_owned(),
            headers: lines
                .take_while(|line| !line.is_empty())
                .map(|line| {
                    let (name, value) = line.split_once(':').expect("header name and value");
                    (name.to_ascii_lowercase(), value.trim().to_owned())
                })
                .collect(),
            received_at: Instant::now(),
        };
        // Check every actual request, including rejected connects, polls and recovery.
        assert_eq!(
            request.header("authorization"),
            self.authorization.as_deref(),
            "{}",
            request.line
        );
        (socket, request)
    }

    async fn respond(&self, response: &str) -> (TcpStream, Request) {
        let (mut socket, request) = self.accept().await;
        socket.write_all(response.as_bytes()).await.unwrap();
        (socket, request)
    }
}

fn message(json: &str) -> LiveMessage {
    serde_json::from_str(json).unwrap()
}

fn snapshot(seq: u64) -> LiveMessage {
    let LiveMessage::Snapshot(mut message) = message(SNAPSHOT) else {
        panic!("snapshot fixture")
    };
    // The captured fixture is seq 4; keep both envelope and snapshot consistent.
    message.seq = seq;
    message.revision = seq;
    message.snapshot.seq = seq;
    message.snapshot.revision = seq;
    LiveMessage::Snapshot(message)
}

fn patch(seq: u64) -> LiveMessage {
    let LiveMessage::Patch(mut message) = message(PATCH) else {
        panic!("patch fixture")
    };
    message.seq = seq;
    message.revision = seq;
    LiveMessage::Patch(message)
}

fn response(status: &str, content_type: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nConnection: close\r\n\r\n{body}")
}

fn sse(messages: &[LiveMessage]) -> String {
    let mut body = String::from("retry: 10\n\n");
    for message in messages {
        let json = serde_json::to_value(message).unwrap();
        body.push_str(&format!(
            "id: {}\nevent: {}\ndata: {}\n\n",
            message.seq(),
            json["type"].as_str().unwrap(),
            json
        ));
    }
    response("200 OK", "text/event-stream", &body)
}

fn poll_response(fixture: &str) -> String {
    let json: serde_json::Value = serde_json::from_str(fixture).unwrap();
    response("200 OK", "application/json", &json.to_string())
}

async fn bounded(scenario: impl Future<Output = ()>) {
    timeout(Duration::from_secs(25), scenario)
        .await
        .expect("loopback scenario must finish within 25 seconds");
}

async fn expect(stream: &mut (impl Stream<Item = LiveEvent> + Unpin), event: LiveEvent) {
    assert_eq!(stream.next().await, Some(event));
}

async fn expect_status(stream: &mut (impl Stream<Item = LiveEvent> + Unpin), status: StreamStatus) {
    expect(stream, LiveEvent::Status(status)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn snapshot_then_patch() {
    bounded(async {
        let (server, client) = FakeServer::new(None).await;
        let (stream, _) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        tokio::join!(
            async {
                let (_socket, request) = server.respond(&sse(&[snapshot(1), patch(2)])).await;
                request.expect_route("/api/live/stream", None);
                assert_eq!(request.header("accept"), Some("text/event-stream"));
                assert_eq!(request.header("last-event-id"), None);
            },
            async {
                expect_status(&mut stream, StreamStatus::Connecting).await;
                expect_status(&mut stream, StreamStatus::Live).await;
                expect(&mut stream, LiveEvent::Message(snapshot(1))).await;
                expect(&mut stream, LiveEvent::Message(patch(2))).await;
            }
        );
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconnect_sends_last_event_id() {
    bounded(async {
        let (server, client) = FakeServer::new(None).await;
        let (stream, _) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        tokio::join!(
            async {
                let (socket, request) = server.respond(&sse(&[snapshot(1), patch(2)])).await;
                request.expect_route("/api/live/stream", None);
                assert_eq!(request.header("last-event-id"), None);
                let closed_at = Instant::now();
                drop(socket);
                let (_socket, request) = server.respond(&sse(&[message(CONNECTION)])).await;
                request.expect_route("/api/live/stream", None);
                assert_eq!(request.header("last-event-id"), Some("2"));
                let delay = request.received_at.duration_since(closed_at);
                assert!(delay >= Duration::from_millis(10), "retry delay: {delay:?}");
                assert!(delay < Duration::from_secs(1), "retry: 10 was not honored");
            },
            async {
                expect_status(&mut stream, StreamStatus::Connecting).await;
                expect_status(&mut stream, StreamStatus::Live).await;
                expect(&mut stream, LiveEvent::Message(snapshot(1))).await;
                expect(&mut stream, LiveEvent::Message(patch(2))).await;
                expect_status(&mut stream, StreamStatus::Reconnecting { attempt: 1 }).await;
                expect_status(&mut stream, StreamStatus::Live).await;
                expect(&mut stream, LiveEvent::Message(message(CONNECTION))).await;
            }
        );
    })
    .await;
}

async fn polling_round_trip(token: Option<&str>) {
    let (server, client) = FakeServer::new(token).await;
    let (stream, _) = client.live(LiveSource::Dispatch, None);
    pin_mut!(stream);
    tokio::join!(
        async {
            let (socket, request) = server.respond(&sse(&[snapshot(1)])).await;
            request.expect_route("/api/live/stream", None);
            assert_eq!(request.header("last-event-id"), None);
            let mut closed_at = Instant::now();
            drop(socket);
            for delay_ms in [10, 20, 40] {
                let (socket, request) = server
                    .respond(&response("503 Service Unavailable", "text/plain", ""))
                    .await;
                request.expect_route("/api/live/stream", None);
                assert_eq!(request.header("last-event-id"), Some("1"));
                let delay = request.received_at.duration_since(closed_at);
                assert!(
                    delay >= Duration::from_millis(delay_ms),
                    "backoff: {delay:?}"
                );
                assert!(delay < Duration::from_secs(1), "retry: 10 was not honored");
                closed_at = Instant::now();
                drop(socket);
            }

            let (socket, request) = server.respond(&poll_response(STATE_PATCHES)).await;
            request.expect_route("/api/live/state", Some(1));
            assert_eq!(request.header("last-event-id"), None);
            let first_poll_at = request.received_at;
            let mut previous_poll_at = first_poll_at;
            drop(socket);

            // The stream retry is due after ten real seconds. Serve all intervening polls,
            // checking that poll messages advance both the query cursor and resume header.
            let resumed = sse(&[snapshot(5)]);
            let polled = poll_response(STATE_SNAPSHOT);
            let mut since = 3;
            let mut polls = 0;
            loop {
                let (mut socket, request) = server.accept().await;
                let is_stream = request.line.starts_with("GET /api/live/stream?");
                let response = if is_stream {
                    request.expect_route("/api/live/stream", None);
                    assert_eq!(request.header("last-event-id"), Some("4"));
                    assert!(
                        request.received_at.duration_since(first_poll_at) >= Duration::from_secs(9)
                    );
                    assert!(polls > 0, "snapshot polling must precede stream recovery");
                    &resumed
                } else {
                    request.expect_route("/api/live/state", Some(since));
                    assert_eq!(request.header("last-event-id"), None);
                    assert!(
                        request.received_at.duration_since(previous_poll_at)
                            >= Duration::from_millis(1500)
                    );
                    previous_poll_at = request.received_at;
                    since = 4;
                    polls += 1;
                    &polled
                };
                socket.write_all(response.as_bytes()).await.unwrap();
                drop(socket);
                if is_stream {
                    break;
                }
            }
        },
        async {
            expect_status(&mut stream, StreamStatus::Connecting).await;
            expect_status(&mut stream, StreamStatus::Live).await;
            expect(&mut stream, LiveEvent::Message(snapshot(1))).await;
            for attempt in 1..=3 {
                expect_status(&mut stream, StreamStatus::Reconnecting { attempt }).await;
            }
            expect_status(&mut stream, StreamStatus::Polling).await;
            expect(&mut stream, LiveEvent::Message(patch(2))).await;
            expect(&mut stream, LiveEvent::Message(message(CONNECTION))).await;
            let LiveState::Snapshot { snapshot: expected } =
                serde_json::from_str(STATE_SNAPSHOT).unwrap()
            else {
                panic!("state snapshot fixture")
            };
            let mut snapshots = 0;
            loop {
                match stream.next().await {
                    Some(LiveEvent::Message(LiveMessage::Snapshot(actual))) => {
                        assert_eq!(actual.seq, expected.seq);
                        assert_eq!(actual.revision, expected.revision);
                        assert_eq!(actual.snapshot, *expected);
                        snapshots += 1;
                    }
                    Some(LiveEvent::Status(StreamStatus::Live)) => {
                        assert!(snapshots > 0, "polling must yield a snapshot");
                        break;
                    }
                    event => panic!("expected polled snapshot or recovered stream, got {event:?}"),
                }
            }
            expect(&mut stream, LiveEvent::Message(snapshot(5))).await;
        }
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn falls_back_to_polling_and_back() {
    bounded(polling_round_trip(None)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn resync_after_gap_gets_fresh_snapshot() {
    bounded(async {
        let (server, client) = FakeServer::new(None).await;
        let (stream, resync) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        tokio::join!(
            async {
                let (mut socket, request) = server.respond(&sse(&[snapshot(1), patch(3)])).await;
                request.expect_route("/api/live/stream", None);
                assert_eq!(request.header("last-event-id"), None);
                // Keep the body open; only resync should close this connection.
                assert_eq!(socket.read(&mut [0]).await.unwrap(), 0);
                let (_socket, request) = server.respond(&sse(&[snapshot(4)])).await;
                request.expect_route("/api/live/stream", None);
                assert_eq!(request.header("last-event-id"), None);
            },
            async {
                let mut store = LiveStore::new();
                expect_status(&mut stream, StreamStatus::Connecting).await;
                expect_status(&mut stream, StreamStatus::Live).await;
                let Some(LiveEvent::Message(initial)) = stream.next().await else {
                    panic!("initial snapshot")
                };
                assert_eq!(initial, snapshot(1));
                assert_eq!(store.apply(&initial), Applied::Replaced);
                let Some(LiveEvent::Message(gap)) = stream.next().await else {
                    panic!("patch with a sequence gap")
                };
                assert_eq!(gap, patch(3));
                assert_eq!(store.apply(&gap), Applied::ResyncNeeded);
                assert_eq!(store.seq(), 1);
                resync.resync();
                expect_status(&mut stream, StreamStatus::Connecting).await;
                expect_status(&mut stream, StreamStatus::Live).await;
                let Some(LiveEvent::Message(fresh)) = stream.next().await else {
                    panic!("fresh snapshot")
                };
                assert_eq!(fresh, snapshot(4));
                assert_eq!(store.apply(&fresh), Applied::Replaced);
                assert_eq!(store.seq(), 4);
                assert_eq!(store.boot_id(), Some(BOOT));
            }
        );
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bearer_token_sent() {
    bounded(async {
        for token in [Some("t"), None] {
            polling_round_trip(token).await;
        }
    })
    .await;
}
