#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;
#[path = "../src/views/mod.rs"]
mod views;

use std::{
    cell::Cell,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use a2m_client::Config;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, px, size};
use state::{AppState, ConnectionStatus, StateEvent};

const SNAPSHOT: &str =
    include_str!("../../crates/a2m-api/tests/fixtures/sse-initial-snapshot.json");

struct Reply {
    status: u16,
    body: String,
    stream: bool,
}

impl Reply {
    fn json(status: u16) -> Self {
        Self {
            status,
            body: "{}".into(),
            stream: false,
        }
    }

    fn stream(messages: &[serde_json::Value]) -> Self {
        Self {
            status: 200,
            body: messages
                .iter()
                .map(|message| format!("data: {message}\n\n"))
                .collect(),
            stream: true,
        }
    }
}

// A loopback server whose replies are controlled by the test. Open SSE sockets stay alive
// until the peer cancels or the server is dropped. Every wait has a real-time bound.
struct Server {
    address: String,
    requests: mpsc::Receiver<String>,
    replies: mpsc::Sender<Reply>,
    stream_messages: mpsc::Sender<String>,
    stopped: Arc<AtomicBool>,
    closed_streams: Arc<AtomicUsize>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Server {
    fn new() -> Self {
        Self::start(false)
    }

    fn closing_connections() -> Self {
        Self::start(true)
    }

    fn start(close_connections: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let (request_tx, requests) = mpsc::channel();
        let (replies, reply_rx) = mpsc::channel::<Reply>();
        let (stream_messages, stream_rx) = mpsc::channel::<String>();
        let stopped = Arc::new(AtomicBool::new(false));
        let closed_streams = Arc::new(AtomicUsize::new(0));
        let stop = stopped.clone();
        let closed = closed_streams.clone();
        let thread = thread::spawn(move || {
            let mut streams: Vec<TcpStream> = Vec::new();
            while !stop.load(Ordering::SeqCst) {
                streams.retain_mut(|stream| match stream.read(&mut [0]) {
                    Ok(0) => {
                        closed.fetch_add(1, Ordering::SeqCst);
                        false
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => true,
                    _ => false,
                });
                for message in stream_rx.try_iter() {
                    for stream in &mut streams {
                        stream.write_all(message.as_bytes()).unwrap();
                    }
                }
                match listener.accept() {
                    Ok((mut socket, _)) => {
                        if close_connections {
                            drop(socket);
                            continue;
                        }
                        socket
                            .set_read_timeout(Some(Duration::from_secs(3)))
                            .unwrap();
                        let mut request = Vec::new();
                        while !request.ends_with(b"\r\n\r\n") {
                            let mut byte = [0];
                            socket.read_exact(&mut byte).unwrap();
                            request.push(byte[0]);
                            assert!(request.len() < 16384);
                        }
                        request_tx
                            .send(String::from_utf8(request).unwrap())
                            .unwrap();
                        let reply = loop {
                            if stop.load(Ordering::SeqCst) {
                                return;
                            }
                            match reply_rx.recv_timeout(Duration::from_millis(5)) {
                                Ok(reply) => break reply,
                                Err(mpsc::RecvTimeoutError::Timeout) => {}
                                Err(_) => return,
                            }
                        };
                        let headers = if reply.stream {
                            "Content-Type: text/event-stream\r\n".to_owned()
                        } else {
                            format!(
                                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                                reply.body.len()
                            )
                        };
                        write!(
                            socket,
                            "HTTP/1.1 {} Test\r\n{headers}Connection: close\r\n\r\n{}",
                            reply.status, reply.body
                        )
                        .unwrap();
                        if reply.stream {
                            socket.set_nonblocking(true).unwrap();
                            streams.push(socket);
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5))
                    }
                    Err(error) => panic!("accept failed: {error}"),
                }
            }
        });
        Self {
            address,
            requests,
            replies,
            stream_messages,
            stopped,
            closed_streams,
            thread: Some(thread),
        }
    }

    fn config(&self) -> Config {
        Config {
            base_url: format!("http://{}", self.address),
            token: Some("fake-test-token".into()),
        }
    }

    fn request(&self, cx: &mut TestAppContext, path: &str) {
        let mut request = None;
        drive_until(cx, || {
            request = self.requests.try_recv().ok();
            request.is_some()
        });
        let request = request.unwrap();
        assert!(request.starts_with(&format!("GET {path} HTTP/1.1\r\n")));
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer fake-test-token\r\n")
        );
    }

    fn reply(&self, reply: Reply) {
        self.replies.send(reply).unwrap();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.thread.take().unwrap().join().unwrap();
    }
}

fn drive_until(cx: &mut TestAppContext, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        cx.run_until_parked();
        if condition() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for the live feed"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn wait_state(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
    condition: impl Fn(&AppState) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        cx.run_until_parked();
        if state.read_with(cx, |state, _| condition(state)) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for app state");
        thread::sleep(Duration::from_millis(5));
    }
}

fn connect(cx: &mut TestAppContext, server: &Server) -> Entity<AppState> {
    let state = cx.new(|cx| AppState::disconnected(server.address.clone(), cx));
    state.update(cx, |state, cx| state.connect(server.config(), cx));
    server.request(cx, "/api/version");
    server.reply(Reply::json(200));
    server.request(cx, "/api/live/stream?source=dispatch");
    state
}

#[gpui_kit::test]
fn disconnected_has_no_sample_data(cx: &mut TestAppContext) {
    let state = cx.new(|cx| AppState::disconnected("localhost:9000".into(), cx));
    state.read_with(cx, |state, _| {
        assert_eq!(state.status(), ConnectionStatus::Offline);
        assert_eq!(state.server_label(), "localhost:9000");
        assert!(state.runs().is_empty());
        assert_eq!(state.seq(), 0);
        assert_eq!(state.last_sync_at(), None);
        assert!(state.fleet().is_empty());
        assert!(state.providers().is_empty());
        assert!(state.projects().is_empty());
        assert!(state.project_tooling().is_empty());
        assert!(state.agent_tooling().is_empty());
        assert!(state.orchestrator_profiles().is_empty());
        assert!(state.orchestrator_rules().is_empty());
        assert!(state.notices().is_empty());
        assert!(state.recent_dispatches().is_empty());
        assert!(state.plans().is_empty());
        assert!(state.assessments().is_empty());
        assert!(state.coordination().is_empty());
        assert!(state.log("any").is_empty());
    });
}

#[gpui_kit::test]
fn snapshot_is_live_and_survives_server_closing(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    let state = connect(cx, &server);
    server.reply(Reply::stream(&[serde_json::from_str(SNAPSHOT).unwrap()]));
    wait_state(cx, &state, |state| {
        state.status() == ConnectionStatus::Live && state.runs().len() == 1
    });
    let before = state.read_with(cx, |state, _| {
        assert!(state.fleet().is_empty());
        assert!(state.plans().is_empty());
        assert!(state.assessments().is_empty());
        assert!(state.coordination().is_empty());
        assert!(state.log("any").is_empty());
        (
            state.runs()[0].clone(),
            state.seq(),
            state.last_sync_at().map(str::to_owned),
        )
    });
    drop(server);
    wait_state(cx, &state, |state| {
        matches!(state.status(), ConnectionStatus::Reconnecting { .. })
    });
    state.read_with(cx, |state, _| {
        assert_eq!(
            (
                state.runs()[0].clone(),
                state.seq(),
                state.last_sync_at().map(str::to_owned)
            ),
            before
        );
    });
}

#[gpui_kit::test]
fn failed_stream_reopen_reports_reconnecting_and_keeps_snapshot(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    let state = connect(cx, &server);
    server.reply(Reply::stream(&[serde_json::from_str(SNAPSHOT).unwrap()]));
    wait_state(cx, &state, |state| {
        state.status() == ConnectionStatus::Live && state.runs().len() == 1
    });
    let before = state.read_with(cx, |state, _| {
        (
            state.runs().into_iter().cloned().collect::<Vec<_>>(),
            state.seq(),
            state.last_sync_at().map(str::to_owned),
        )
    });

    drop(server);
    // Attempt 1 follows EOF; attempt 2 proves reopening the stream also failed.
    wait_state(
        cx,
        &state,
        |state| matches!(state.status(), ConnectionStatus::Reconnecting { attempt } if attempt >= 2),
    );
    state.read_with(cx, |state, _| {
        assert!(
            matches!(state.status(), ConnectionStatus::Reconnecting { attempt } if attempt >= 1)
        );
        assert_eq!(
            (
                state.runs().into_iter().cloned().collect::<Vec<_>>(),
                state.seq(),
                state.last_sync_at().map(str::to_owned),
            ),
            before
        );
    });
}

#[gpui_kit::test]
fn auth_failures_do_not_retry(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let servers: Vec<_> = [401, 403]
        .into_iter()
        .map(|code| {
            let server = Server::new();
            let state = cx.new(|cx| AppState::disconnected(server.address.clone(), cx));
            state.update(cx, |state, cx| state.connect(server.config(), cx));
            server.request(cx, "/api/version");
            server.reply(Reply::json(code));
            wait_state(cx, &state, |state| {
                state.status() == ConnectionStatus::AuthFailed
            });
            (server, state)
        })
        .collect();
    let deadline = Instant::now() + Duration::from_millis(5200);
    while Instant::now() < deadline {
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(5));
    }
    for (server, state) in servers {
        assert!(
            server.requests.try_recv().is_err(),
            "auth failure must not retry"
        );
        state.read_with(cx, |state, _| {
            assert_eq!(state.status(), ConnectionStatus::AuthFailed);
            assert!(state.runs().is_empty());
        });
    }
}

#[gpui_kit::test]
fn unreachable_is_offline_and_invalid_config_is_safe(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::closing_connections();
    for url in [server.config().base_url, "not a url".into()] {
        let state = cx.new(|cx| AppState::disconnected(String::new(), cx));
        state.update(cx, |state, cx| {
            state.connect(
                Config {
                    base_url: url,
                    token: None,
                },
                cx,
            )
        });
        wait_state(cx, &state, |state| {
            state.status() == ConnectionStatus::Offline
        });
        state.read_with(cx, |state, _| assert!(state.runs().is_empty()));
    }
}

#[gpui_kit::test]
fn version_failure_retries_after_five_seconds(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    let state = cx.new(|cx| AppState::disconnected(server.address.clone(), cx));
    state.update(cx, |state, cx| state.connect(server.config(), cx));
    server.request(cx, "/api/version");
    let failed_at = Instant::now();
    server.reply(Reply::json(503));
    wait_state(cx, &state, |state| {
        state.status() == ConnectionStatus::Offline
    });
    server.request(cx, "/api/version");
    assert!(failed_at.elapsed() >= Duration::from_secs(5));
    server.reply(Reply::json(200));
    server.request(cx, "/api/live/stream?source=dispatch");
    server.reply(Reply::stream(&[serde_json::from_str(SNAPSHOT).unwrap()]));
    wait_state(cx, &state, |state| {
        state.status() == ConnectionStatus::Live && !state.runs().is_empty()
    });
}

#[gpui_kit::test]
fn sequence_gap_resyncs_and_duplicate_data_does_not_notify(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    let state = connect(cx, &server);
    let events = Rc::new(Cell::new(0));
    let notifications = Rc::new(Cell::new(0));
    let _events = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, _: &StateEvent, _| {
            events.set(events.get() + 1)
        })
    });
    let _observer = cx.update(|cx| {
        let notifications = notifications.clone();
        cx.observe(&state, move |_, _| {
            notifications.set(notifications.get() + 1)
        })
    });
    let snapshot: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
    let mut gap: serde_json::Value = serde_json::from_str(include_str!(
        "../../crates/a2m-api/tests/fixtures/patch.json"
    ))
    .unwrap();
    gap["seq"] = 6.into();
    server.reply(Reply::stream(&[snapshot.clone(), snapshot, gap]));
    server.request(cx, "/api/live/stream?source=dispatch");
    // Live, the snapshot and the resync's Connecting each change the entity once.
    drive_until(cx, || events.get() >= 3 && notifications.get() >= 3);
    assert_eq!(events.get(), 3);
    assert_eq!(notifications.get(), 3);
    state.read_with(cx, |state, _| assert_eq!(state.seq(), 4));
    let mut fresh: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
    fresh["seq"] = 7.into();
    fresh["snapshot"]["seq"] = 7.into();
    server.reply(Reply::stream(&[fresh]));
    wait_state(cx, &state, |state| {
        state.seq() == 7 && state.status() == ConnectionStatus::Live
    });
}

#[gpui_kit::test]
fn reconnect_discards_an_update_already_queued_by_the_old_feed(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let first = Server::new();
    let state = connect(cx, &first);
    first.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| state.status() == ConnectionStatus::Live);
    assert_eq!(cx.dispatcher.scheduler().pending_task_counts().0, 0);

    // With the receiver parked, only this snapshot can wake it. Wait for the
    // wake without driving GPUI, so the old update is queued but not applied.
    let snapshot: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
    first
        .stream_messages
        .send(format!("data: {snapshot}\n\n"))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while cx.dispatcher.scheduler().pending_task_counts().0 == 0 {
        assert!(
            Instant::now() < deadline,
            "old feed did not queue an update"
        );
        thread::sleep(Duration::from_millis(5));
    }
    state.read_with(cx, |state, _| {
        assert_eq!(state.status(), ConnectionStatus::Live);
        assert_eq!(state.seq(), 0);
        assert!(state.runs().is_empty());
    });

    let second = Server::new();
    state.update(cx, |state, cx| state.connect(second.config(), cx));
    // Check every subsequent change, including while the replacement connects,
    // so a stale update cannot be hidden by a later replacement snapshot.
    let _events = cx.update(|cx| {
        cx.subscribe(&state, |state, _: &StateEvent, cx| {
            let state = state.read(cx);
            assert_eq!(state.seq(), 0);
            assert!(state.runs().is_empty());
            assert_eq!(state.last_sync_at(), None);
        })
    });
    second.request(cx, "/api/version");
    second.reply(Reply::json(200));
    second.request(cx, "/api/live/stream?source=dispatch");
    second.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| state.status() == ConnectionStatus::Live);
    drive_until(cx, || first.closed_streams.load(Ordering::SeqCst) == 1);
    state.read_with(cx, |state, _| {
        assert_eq!(state.seq(), 0);
        assert!(state.runs().is_empty());
        assert_eq!(state.last_sync_at(), None);
        assert_eq!(state.server_label(), second.address);
    });
}

#[gpui_kit::test]
fn reconnect_replaces_feed_clears_samples_and_drop_cancels(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let first = Server::new();
    let state = cx.new(AppState::sample);
    state.update(cx, |state, cx| state.connect(first.config(), cx));
    state.read_with(cx, |state, _| {
        assert!(state.runs().is_empty());
        assert!(state.fleet().is_empty());
        assert!(state.plans().is_empty());
        assert!(state.log("any").is_empty());
    });
    first.request(cx, "/api/version");
    first.reply(Reply::json(200));
    first.request(cx, "/api/live/stream?source=dispatch");
    first.reply(Reply::stream(&[serde_json::from_str(SNAPSHOT).unwrap()]));
    wait_state(cx, &state, |state| state.seq() == 4);
    let second = Server::new();
    state.update(cx, |state, cx| state.connect(second.config(), cx));
    drive_until(cx, || first.closed_streams.load(Ordering::SeqCst) == 1);
    second.request(cx, "/api/version");
    second.reply(Reply::json(200));
    second.request(cx, "/api/live/stream?source=dispatch");
    second.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| state.status() == ConnectionStatus::Live);
    state.read_with(cx, |state, _| {
        assert!(state.runs().is_empty());
        assert_eq!(state.server_label(), second.address);
    });
    // App updates flush released entities and drop their retained tasks.
    cx.update(|_| drop(state));
    drive_until(cx, || second.closed_streams.load(Ordering::SeqCst) == 1);
}

#[gpui_kit::test]
fn disconnected_shell_renders_all_destinations_at_minimum_size(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    cx.update(views::bind_keys);
    let state = cx.new(|cx| AppState::disconnected("localhost:9000".into(), cx));
    let (handle, _) = cx.update(|cx| {
        let mut options = views::window_options(cx);
        options.window_bounds = Some(gpui_kit::WindowBounds::Windowed(
            gpui_kit::Bounds::centered(None, size(px(800.), px(600.)), cx),
        ));
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| views::Shell::new(state.clone(), window, cx))
        })
        .unwrap()
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for name in [
            "dashboard",
            "fleet",
            "providers",
            "projects",
            "tooling",
            "architecture",
            "runs",
            "plans",
            "assessments",
            "coordination",
            "settings",
        ] {
            window.click(format!("nav-{name}"), cx);
            assert!(window.find(format!("view-{name}")).visible());
        }
    })
    .unwrap();
}
