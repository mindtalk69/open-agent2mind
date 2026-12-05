use std::{sync::Arc, time::Duration};

use a2m_api::{LiveMessage, LiveSource, LiveState, Route, SnapshotMessage};
use futures_core::Stream;
use futures_util::{
    StreamExt,
    future::{Either, select},
    pin_mut,
};
use tokio::sync::Notify;
use tokio::time::{Instant, sleep, sleep_until, timeout};

use crate::{Client, Error, REQUEST_TIMEOUT, checked_response, sse};

/// A decoded wire message or a change in the transport used to obtain it.
// The public contract carries LiveMessage directly rather than adding another box.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum LiveEvent {
    Message(LiveMessage),
    Status(StreamStatus),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamStatus {
    Connecting,
    Live,
    Reconnecting { attempt: u32 },
    Polling,
}

/// Cheap to clone; Send + Sync. Requests a fresh snapshot from its associated live feed.
#[derive(Clone)]
pub struct ResyncHandle {
    notify: Arc<Notify>,
}

impl ResyncHandle {
    /// Drop the resume cursor and fetch a fresh snapshot. The current session is closed,
    /// its last id and bootId are cleared, and the next request carries no Last-Event-ID
    /// (stream) or since/boot (poll). The stream emits Status(Connecting) and, on success,
    /// a Snapshot message. Call when the store reports that a resync is needed.
    pub fn resync(&self) {
        self.notify.notify_one();
    }
}

const POLL_INTERVAL: Duration = Duration::from_millis(1500);
const STREAM_RETRY_INTERVAL: Duration = Duration::from_secs(10);
const IDLE_TIMEOUT: Duration = Duration::from_secs(45);

impl Client {
    /// Follow a feed until dropped. Dropping the stream cancels its requests and timers.
    ///
    /// Transport and decode failures trigger recovery; the stream reports recovery through
    /// statuses, since its public item type is deliberately not a `Result`.
    pub fn live(
        &self,
        source: LiveSource,
        run: Option<String>,
    ) -> (impl Stream<Item = LiveEvent>, ResyncHandle) {
        let notify = Arc::new(Notify::new());
        let handle = ResyncHandle {
            notify: notify.clone(),
        };
        let stream = async_stream::stream! {
            let mut polling = false;
            loop {
                // A session owns all cursor, parser, request and timer state. Dropping it
                // cancels recovery as well as reads, and discards any buffered messages.
                let session = self.live_session(source, run.clone(), polling);
                pin_mut!(session);
                loop {
                    let event = {
                        let resync = notify.notified();
                        let next = session.next();
                        pin_mut!(resync, next);
                        // Poll notification first so a pending resync precedes buffered data.
                        match select(resync, next).await {
                            Either::Left(_) => break,
                            Either::Right((event, _)) => event,
                        }
                    };
                    let Some(event) = event else { return };
                    match event {
                        LiveEvent::Status(StreamStatus::Polling) => polling = true,
                        LiveEvent::Status(StreamStatus::Live) => polling = false,
                        _ => {}
                    }
                    yield event;
                }
            }
        };
        (stream, handle)
    }

    fn live_session(
        &self,
        source: LiveSource,
        run: Option<String>,
        polling: bool,
    ) -> impl Stream<Item = LiveEvent> {
        async_stream::stream! {
            let mut cursor = Cursor::default();
            let mut retry_ms = 1500;
            let mut failed_connects = if polling { 3_u32 } else { 0 };
            let mut attempt = 0_u32;
            yield LiveEvent::Status(StreamStatus::Connecting);

            loop {
                let response = if failed_connects >= 3 {
                    yield LiveEvent::Status(StreamStatus::Polling);
                    let mut next_poll = Instant::now();
                    let mut next_retry = Instant::now() + STREAM_RETRY_INTERVAL;
                    let mut connecting = None;
                    loop {
                        // Keep an in-flight reconnect across poll completions. Construct it at
                        // the retry deadline so Last-Event-ID includes the latest polled seq.
                        let outcome = {
                            let stream_step = async {
                                match &mut connecting {
                                    Some(request) => Some(request.await),
                                    None => {
                                        sleep_until(next_retry).await;
                                        None
                                    }
                                }
                            };
                            let poll = async {
                                sleep_until(next_poll).await;
                                self.get::<LiveState>(&Route::LiveState {
                                    source,
                                    run: run.clone(),
                                    since: cursor.since(),
                                    boot: cursor.boot.clone(),
                                }).await
                            };
                            pin_mut!(stream_step, poll);
                            match select(stream_step, poll).await {
                                Either::Left((result, _)) => Either::Left(result),
                                Either::Right((result, _)) => Either::Right(result),
                            }
                        };
                        match outcome {
                            Either::Left(None) => {
                                next_retry = Instant::now() + STREAM_RETRY_INTERVAL;
                                connecting = Some(Box::pin(self.open_stream(
                                    source, run.clone(), cursor.last_id.clone(),
                                )));
                            }
                            Either::Left(Some(Ok(response))) => break Ok(response),
                            Either::Left(Some(Err(_))) => connecting = None,
                            Either::Right(result) => {
                                next_poll = Instant::now() + POLL_INTERVAL;
                                if let Ok(state) = result {
                                    for message in polling_messages(state) {
                                        let id = match message {
                                            LiveMessage::Heartbeat(_) => None,
                                            _ => Some(message.seq().to_string()),
                                        };
                                        cursor.observe(&message, id);
                                        yield LiveEvent::Message(message);
                                    }
                                }
                            }
                        }
                    }
                } else {
                    self.open_stream(source, run.clone(), cursor.last_id.clone()).await
                };

                match response {
                    Ok(response) => {
                        let mut decoded = false;
                        yield LiveEvent::Status(StreamStatus::Live);
                        let mut parser = sse::Parser::default();
                        let chunks = response.bytes_stream();
                        pin_mut!(chunks);
                        'read: while let Ok(Some(chunk)) = timeout(IDLE_TIMEOUT, chunks.next()).await {
                            let Ok(chunk) = chunk else { break };
                            for event in parser.push(&chunk) {
                                if let Some(retry) = event.retry {
                                    retry_ms = retry;
                                }
                                if event.data.is_empty() {
                                    cursor.set_id(event.id);
                                    continue;
                                }
                                let Ok(message) = serde_json::from_str::<LiveMessage>(&event.data) else {
                                    // Never advance the cursor past an undecodable message.
                                    break 'read;
                                };
                                if !decoded {
                                    failed_connects = 0;
                                    attempt = 0;
                                    decoded = true;
                                }
                                cursor.observe(&message, event.id);
                                yield LiveEvent::Message(message);
                            }
                        }
                        if !decoded {
                            failed_connects = failed_connects.saturating_add(1);
                        }
                    }
                    Err(_) => failed_connects = failed_connects.saturating_add(1),
                }

                if failed_connects < 3 {
                    attempt = attempt.saturating_add(1);
                    yield LiveEvent::Status(StreamStatus::Reconnecting { attempt });
                    sleep(backoff(retry_ms, attempt)).await;
                }
            }
        }
    }

    async fn open_stream(
        &self,
        source: LiveSource,
        run: Option<String>,
        last_id: Option<String>,
    ) -> Result<reqwest::Response, Error> {
        let request = self.stream_request(source, run, last_id);
        // Bound the handshake without imposing a total lifetime on the SSE body.
        let response = timeout(REQUEST_TIMEOUT, request.send())
            .await
            .map_err(|_| Error::ConnectTimeout)??;
        let response = checked_response(response)?;
        let is_sse = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .and_then(|h| h.split(';').next())
            .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/event-stream"));
        if !is_sse {
            return Err(Error::InvalidStream);
        }
        Ok(response)
    }

    fn stream_request(
        &self,
        source: LiveSource,
        run: Option<String>,
        last_id: Option<String>,
    ) -> reqwest::RequestBuilder {
        let mut request = self
            .request(&Route::LiveStream { source, run })
            .header(reqwest::header::ACCEPT, "text/event-stream");
        if let Some(id) = last_id {
            request = request.header("Last-Event-ID", id);
        }
        request
    }
}

#[derive(Default)]
struct Cursor {
    last_id: Option<String>,
    boot: Option<String>,
}

impl Cursor {
    fn set_id(&mut self, id: Option<String>) {
        if let Some(id) = id {
            self.last_id = (!id.is_empty()).then_some(id);
        }
    }

    fn since(&self) -> Option<u64> {
        self.last_id.as_ref()?.parse().ok()
    }

    fn observe(&mut self, message: &LiveMessage, id: Option<String>) {
        let boot = match message {
            LiveMessage::Snapshot(m) => &m.snapshot.boot_id,
            LiveMessage::Patch(m) => &m.boot_id,
            LiveMessage::Connection(m) => &m.boot_id,
            LiveMessage::Heartbeat(_) => return,
        };
        self.set_id(id);
        self.boot = Some(boot.clone());
    }
}

fn polling_messages(state: LiveState) -> Vec<LiveMessage> {
    match state {
        LiveState::Patches { messages, .. } => messages,
        LiveState::Snapshot { snapshot } => {
            vec![LiveMessage::Snapshot(Box::new(SnapshotMessage {
                seq: snapshot.seq,
                revision: snapshot.revision,
                reason: snapshot.reason.clone(),
                at: None,
                snapshot: *snapshot,
            }))]
        }
    }
}

fn backoff(retry_ms: u64, attempt: u32) -> Duration {
    let multiplier = 1_u64 << attempt.saturating_sub(1).min(63);
    Duration::from_millis(retry_ms.saturating_mul(multiplier).min(30_000))
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::FutureExt;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    async fn loopback() -> (TcpListener, Client) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::new(crate::Config {
            base_url: format!("http://{}", listener.local_addr().unwrap()),
            token: None,
        })
        .unwrap();
        (listener, client)
    }

    async fn respond(listener: &TcpListener, response: &str) -> (TcpStream, String) {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(socket.read_u8().await.unwrap());
        }
        socket.write_all(response.as_bytes()).await.unwrap();
        (socket, String::from_utf8(request).unwrap())
    }

    fn snapshot_frame(id: u64) -> String {
        let mut snapshot = message(include_str!(
            "../../a2m-api/tests/fixtures/sse-initial-snapshot.json"
        ));
        if let LiveMessage::Snapshot(m) = &mut snapshot {
            m.seq = id;
            m.snapshot.seq = id;
        }
        format!(
            "id: {id}\ndata: {}\n\n",
            serde_json::to_string(&snapshot).unwrap()
        )
    }

    fn sse_response(frame: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{frame}"
        )
    }

    fn poll_response() -> String {
        let body = include_str!("../../a2m-api/tests/fixtures/state-snapshot.json");
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    async fn expect_status(
        stream: &mut (impl Stream<Item = LiveEvent> + Unpin),
        expected: StreamStatus,
    ) {
        assert_eq!(stream.next().await, Some(LiveEvent::Status(expected)));
    }

    #[tokio::test(start_paused = true)]
    async fn silent_stream_reconnects_after_idle_deadline() {
        // Real I/O must finish before advancing the virtual idle deadline.
        tokio::time::resume();
        let (listener, client) = loopback().await;
        let server = tokio::spawn(async move {
            let (_socket, _) = respond(&listener, &sse_response(&snapshot_frame(2))).await;
            std::future::pending::<()>().await;
        });
        let (stream, _) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        expect_status(&mut stream, StreamStatus::Connecting).await;
        expect_status(&mut stream, StreamStatus::Live).await;
        assert!(matches!(
            stream.next().await,
            Some(LiveEvent::Message(LiveMessage::Snapshot(_)))
        ));
        tokio::time::pause();
        let next = stream.next();
        pin_mut!(next);
        assert!(next.as_mut().now_or_never().is_none());
        tokio::time::advance(Duration::from_secs(44)).await;
        assert!(next.as_mut().now_or_never().is_none());
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(
            timeout(Duration::from_secs(1), next).await.unwrap(),
            Some(LiveEvent::Status(StreamStatus::Reconnecting { attempt: 1 }))
        );
        server.abort();
    }

    #[tokio::test]
    async fn three_empty_stream_sessions_fall_back_to_polling() {
        let (listener, client) = loopback().await;
        let server = tokio::spawn(async move {
            for _ in 0..3 {
                let (_socket, request) = respond(&listener, &sse_response("")).await;
                assert!(request.starts_with("GET /api/live/stream?"));
            }
            let (_socket, request) = respond(&listener, &poll_response()).await;
            assert!(request.starts_with("GET /api/live/state?"));
        });
        let (stream, _) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        timeout(Duration::from_secs(8), async {
            expect_status(&mut stream, StreamStatus::Connecting).await;
            for attempt in 1..=3 {
                expect_status(&mut stream, StreamStatus::Live).await;
                expect_status(
                    &mut stream,
                    if attempt == 3 {
                        StreamStatus::Polling
                    } else {
                        StreamStatus::Reconnecting { attempt }
                    },
                )
                .await;
            }
            assert!(matches!(
                stream.next().await,
                Some(LiveEvent::Message(LiveMessage::Snapshot(_)))
            ));
            server.await.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn resync_closes_stream_and_clears_resume_header() {
        let (listener, client) = loopback().await;
        let server = tokio::spawn(async move {
            let frames = snapshot_frame(2) + &snapshot_frame(3);
            let (mut socket, _) = respond(&listener, &sse_response(&frames)).await;
            // Resync must close the old body, even with a decoded event still buffered.
            assert_eq!(socket.read(&mut [0]).await.unwrap(), 0);
            let (_socket, request) = respond(&listener, &sse_response(&snapshot_frame(4))).await;
            assert!(!request.to_ascii_lowercase().contains("last-event-id:"));
        });
        let (stream, resync) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        expect_status(&mut stream, StreamStatus::Connecting).await;
        expect_status(&mut stream, StreamStatus::Live).await;
        assert!(matches!(stream.next().await, Some(LiveEvent::Message(m)) if m.seq() == 2));
        resync.clone().resync();
        timeout(Duration::from_millis(500), async {
            expect_status(&mut stream, StreamStatus::Connecting).await;
            expect_status(&mut stream, StreamStatus::Live).await;
            assert!(matches!(stream.next().await, Some(LiveEvent::Message(LiveMessage::Snapshot(m))) if m.seq == 4));
            server.await.unwrap();
        }).await.unwrap();
    }

    #[tokio::test]
    async fn resync_interrupts_backoff_and_clears_resume_header() {
        let (listener, client) = loopback().await;
        let server = tokio::spawn(async move {
            drop(respond(&listener, &sse_response(&snapshot_frame(2))).await);
            let (_socket, request) = respond(&listener, &sse_response(&snapshot_frame(4))).await;
            assert!(!request.to_ascii_lowercase().contains("last-event-id:"));
        });
        let (stream, resync) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        expect_status(&mut stream, StreamStatus::Connecting).await;
        expect_status(&mut stream, StreamStatus::Live).await;
        assert!(matches!(stream.next().await, Some(LiveEvent::Message(_))));
        expect_status(&mut stream, StreamStatus::Reconnecting { attempt: 1 }).await;
        // Start the backoff timer before requesting resync.
        assert!(stream.next().now_or_never().is_none());
        resync.resync();
        timeout(Duration::from_millis(500), async {
            expect_status(&mut stream, StreamStatus::Connecting).await;
            expect_status(&mut stream, StreamStatus::Live).await;
            assert!(matches!(
                stream.next().await,
                Some(LiveEvent::Message(LiveMessage::Snapshot(_)))
            ));
            server.await.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn resync_during_polling_clears_since_and_boot_without_waiting() {
        let (listener, client) = loopback().await;
        let server = tokio::spawn(async move {
            for _ in 0..3 {
                drop(respond(&listener, &sse_response("")).await);
            }
            drop(respond(&listener, &poll_response()).await);
            let (_socket, request) = respond(&listener, &poll_response()).await;
            assert!(request.starts_with("GET /api/live/state?source=dispatch HTTP/1.1\r\n"));
            assert!(!request.contains("since="));
            assert!(!request.contains("boot="));
        });
        let (stream, resync) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        timeout(Duration::from_secs(8), async {
            loop {
                if matches!(
                    stream.next().await,
                    Some(LiveEvent::Message(LiveMessage::Snapshot(_)))
                ) {
                    break;
                }
            }
        })
        .await
        .unwrap();
        // Begin the poll interval, then ensure resync interrupts it.
        assert!(stream.next().now_or_never().is_none());
        resync.resync();
        timeout(Duration::from_millis(500), async {
            expect_status(&mut stream, StreamStatus::Connecting).await;
            expect_status(&mut stream, StreamStatus::Polling).await;
            assert!(matches!(
                stream.next().await,
                Some(LiveEvent::Message(LiveMessage::Snapshot(_)))
            ));
            server.await.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn resync_cancels_an_in_flight_poll_and_clears_its_cursor() {
        let (listener, client) = loopback().await;
        let (requested, request_seen) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            for _ in 0..3 {
                drop(respond(&listener, &sse_response("")).await);
            }
            drop(respond(&listener, &poll_response()).await);
            // Leave this response body pending until the client cancels it.
            let (mut socket, request) = respond(
                &listener,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",
            )
            .await;
            assert!(request.contains("since=4"));
            assert!(request.contains("boot=00000000-0000-4000-8000-000000000001"));
            requested.send(()).unwrap();
            assert_eq!(socket.read(&mut [0]).await.unwrap(), 0);
            let (_socket, request) = respond(&listener, &poll_response()).await;
            assert!(request.starts_with("GET /api/live/state?source=dispatch HTTP/1.1\r\n"));
        });
        let (stream, resync) = client.live(LiveSource::Dispatch, None);
        pin_mut!(stream);
        timeout(Duration::from_secs(8), async {
            loop {
                if matches!(stream.next().await, Some(LiveEvent::Message(_))) {
                    break;
                }
            }
            let next = stream.next();
            pin_mut!(next);
            match select(request_seen, next).await {
                Either::Left((result, _)) => result.unwrap(),
                Either::Right(_) => panic!("poll must remain pending until resync"),
            }
        })
        .await
        .unwrap();
        resync.resync();
        timeout(Duration::from_millis(500), async {
            expect_status(&mut stream, StreamStatus::Connecting).await;
            expect_status(&mut stream, StreamStatus::Polling).await;
            assert!(matches!(
                stream.next().await,
                Some(LiveEvent::Message(LiveMessage::Snapshot(_)))
            ));
            server.await.unwrap();
        })
        .await
        .unwrap();
    }

    fn message(json: &str) -> LiveMessage {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn cursor_tracks_sse_id_and_boot_but_heartbeat_does_not_advance_it() {
        let mut cursor = Cursor::default();
        let patch = message(include_str!("../../a2m-api/tests/fixtures/patch.json"));
        cursor.observe(&patch, Some("12".into()));
        assert_eq!(cursor.last_id.as_deref(), Some("12"));
        assert_eq!(cursor.since(), Some(12));
        assert_eq!(
            cursor.boot.as_deref(),
            Some("00000000-0000-4000-8000-000000000001")
        );
        let heartbeat = message(include_str!("../../a2m-api/tests/fixtures/heartbeat.json"));
        cursor.observe(&heartbeat, None);
        assert_eq!(cursor.last_id.as_deref(), Some("12"));
        cursor.observe(&heartbeat, Some("999".into()));
        assert_eq!(cursor.last_id.as_deref(), Some("12"));
        cursor.observe(&patch, Some(String::new()));
        assert_eq!(cursor.last_id, None);
        assert_eq!(cursor.since(), None);
    }

    #[test]
    fn snapshot_and_connection_update_boot_id_without_reducing_state() {
        let mut cursor = Cursor::default();
        let mut snapshot = message(include_str!(
            "../../a2m-api/tests/fixtures/sse-initial-snapshot.json"
        ));
        if let LiveMessage::Snapshot(m) = &mut snapshot {
            m.snapshot.boot_id = "new-boot".into();
        }
        cursor.observe(&snapshot, Some("1".into()));
        assert_eq!(cursor.boot.as_deref(), Some("new-boot"));
        let connection = message(include_str!("../../a2m-api/tests/fixtures/connection.json"));
        cursor.observe(&connection, Some("3".into()));
        assert_eq!(
            cursor.boot.as_deref(),
            Some("00000000-0000-4000-8000-000000000001")
        );
        assert_eq!(cursor.since(), Some(3));
    }

    #[test]
    fn polling_snapshot_uses_snapshot_sequence_and_revision() {
        let state: LiveState = serde_json::from_str(include_str!(
            "../../a2m-api/tests/fixtures/state-snapshot.json"
        ))
        .unwrap();
        let messages = polling_messages(state);
        assert_eq!(messages.len(), 1);
        let LiveMessage::Snapshot(m) = &messages[0] else {
            panic!("expected snapshot")
        };
        assert_eq!(m.seq, m.snapshot.seq);
        assert_eq!(m.revision, m.snapshot.revision);
        let mut cursor = Cursor::default();
        cursor.observe(&messages[0], Some(messages[0].seq().to_string()));
        assert_eq!(cursor.since(), Some(m.seq));
        assert_eq!(cursor.boot.as_deref(), Some(m.snapshot.boot_id.as_str()));
    }

    #[test]
    fn polling_patches_preserve_each_message_in_order() {
        let state: LiveState = serde_json::from_str(include_str!(
            "../../a2m-api/tests/fixtures/state-patches.json"
        ))
        .unwrap();
        let messages = polling_messages(state);
        assert_eq!(
            messages.iter().map(LiveMessage::seq).collect::<Vec<_>>(),
            [2, 3]
        );
        assert!(matches!(messages[0], LiveMessage::Patch(_)));
        assert!(matches!(messages[1], LiveMessage::Connection(_)));
    }

    #[test]
    fn backoff_uses_server_retry_and_caps_at_thirty_seconds() {
        assert_eq!(backoff(1500, 1), Duration::from_millis(1500));
        assert_eq!(backoff(1500, 2), Duration::from_millis(3000));
        assert_eq!(backoff(1500, 3), Duration::from_millis(6000));
        assert_eq!(backoff(1500, 6), Duration::from_secs(30));
        assert_eq!(backoff(50, 2), Duration::from_millis(100));
        assert_eq!(backoff(u64::MAX, u32::MAX), Duration::from_secs(30));
    }

    #[test]
    fn stream_request_sends_resume_id_and_preserves_source_run_and_auth() {
        let client = Client::new(crate::Config {
            base_url: "http://localhost:3000".into(),
            token: Some("test-token".into()),
        })
        .unwrap();
        for last_id in [None, Some("42".to_owned())] {
            let request = client
                .stream_request(LiveSource::Orca, Some("run & one".into()), last_id.clone())
                .build()
                .unwrap();
            assert_eq!(request.method(), reqwest::Method::GET);
            assert_eq!(request.url().path(), "/api/live/stream");
            assert_eq!(
                request.headers()[reqwest::header::ACCEPT],
                "text/event-stream"
            );
            assert_eq!(
                request.headers()[reqwest::header::AUTHORIZATION],
                "Bearer test-token"
            );
            assert_eq!(
                request
                    .headers()
                    .get("Last-Event-ID")
                    .map(|id| id.to_str().unwrap()),
                last_id.as_deref()
            );
            assert_eq!(
                request.url().query_pairs().collect::<Vec<_>>(),
                vec![
                    ("source".into(), "orca".into()),
                    ("run".into(), "run & one".into())
                ]
            );
        }
    }

    #[tokio::test]
    async fn live_starts_with_connecting_before_any_network_request() {
        let client = Client::new(crate::Config {
            base_url: "http://localhost:1".into(),
            token: None,
        })
        .unwrap();
        let (stream, _) = client.live(LiveSource::Dispatch, None);
        futures_util::pin_mut!(stream);
        assert!(matches!(
            stream.next().await,
            Some(LiveEvent::Status(StreamStatus::Connecting))
        ));
    }
}
