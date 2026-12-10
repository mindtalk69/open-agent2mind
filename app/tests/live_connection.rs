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
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    rc::Rc,
    sync::{
        Arc, Mutex,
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

// Cancellation is normal for one connection; every other I/O error fails the test.
fn connection_io<T>(result: std::io::Result<T>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::BrokenPipe
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::ConnectionAborted
                    | std::io::ErrorKind::UnexpectedEof
            ) =>
        {
            None
        }
        Err(error) => panic!("fake server I/O failed: {error}"),
    }
}

fn connection_closed(socket: &TcpStream) -> bool {
    match socket.peek(&mut [0]) {
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
            ) =>
        {
            false
        }
        result => matches!(connection_io(result), None | Some(0)),
    }
}

#[derive(Clone)]
struct Reply {
    status: u16,
    body: String,
    stream: bool,
}

impl Reply {
    fn value(value: serde_json::Value) -> Self {
        Self {
            status: 200,
            body: value.to_string(),
            stream: false,
        }
    }

    fn write_to(&self, socket: &mut TcpStream) -> std::io::Result<()> {
        // Pending document sockets are nonblocking only while checking cancellation.
        socket.set_nonblocking(false)?;
        let headers = if self.stream {
            "Content-Type: text/event-stream\r\n".to_owned()
        } else {
            format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                self.body.len()
            )
        };
        write!(
            socket,
            "HTTP/1.1 {} Test\r\n{headers}Connection: close\r\n\r\n{}",
            self.status, self.body
        )
    }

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
    document_replies: Arc<Mutex<HashMap<String, Option<Reply>>>>,
    document_requests: Arc<Mutex<HashMap<String, usize>>>,
    document_responses: Arc<AtomicUsize>,
    closed_documents: Arc<AtomicUsize>,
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
        let document_replies = Arc::new(Mutex::new(HashMap::<String, Option<Reply>>::new()));
        let document_requests = Arc::new(Mutex::new(HashMap::<String, usize>::new()));
        let document_responses = Arc::new(AtomicUsize::new(0));
        let closed_documents = Arc::new(AtomicUsize::new(0));
        let documents = document_replies.clone();
        let counts = document_requests.clone();
        let responses = document_responses.clone();
        let cancelled = closed_documents.clone();
        let stop = stopped.clone();
        let closed = closed_streams.clone();
        let thread = thread::spawn(move || {
            let mut streams: Vec<TcpStream> = Vec::new();
            let mut pending_documents: Vec<(String, TcpStream)> = Vec::new();
            'server: while !stop.load(Ordering::SeqCst) {
                pending_documents.retain_mut(|(path, socket)| {
                    if connection_closed(socket) {
                        cancelled.fetch_add(1, Ordering::SeqCst);
                        return false;
                    }
                    let reply = documents
                        .lock()
                        .unwrap()
                        .get(path)
                        .cloned()
                        .unwrap_or_else(|| Some(Reply::value(serde_json::json!({"ok": false}))));
                    if let Some(reply) = reply {
                        if connection_io(reply.write_to(socket)).is_some() {
                            responses.fetch_add(1, Ordering::SeqCst);
                        } else {
                            cancelled.fetch_add(1, Ordering::SeqCst);
                        }
                        false
                    } else {
                        true
                    }
                });
                streams.retain_mut(|stream| {
                    if connection_closed(stream) {
                        closed.fetch_add(1, Ordering::SeqCst);
                        false
                    } else {
                        true
                    }
                });
                for message in stream_rx.try_iter() {
                    streams.retain_mut(|stream| {
                        // Use bounded blocking writes so write_all handles partial writes
                        // without losing a suffix on a nonblocking WouldBlock error.
                        stream.set_nonblocking(false).unwrap();
                        if connection_io(stream.write_all(message.as_bytes())).is_none() {
                            closed.fetch_add(1, Ordering::SeqCst);
                            return false;
                        }
                        stream.set_nonblocking(true).unwrap();
                        true
                    });
                }
                match listener.accept() {
                    Ok((mut socket, _)) => {
                        if close_connections {
                            drop(socket);
                            continue;
                        }
                        // Windows can inherit the listener's nonblocking mode.
                        socket.set_nonblocking(false).unwrap();
                        socket
                            .set_read_timeout(Some(Duration::from_secs(3)))
                            .unwrap();
                        socket
                            .set_write_timeout(Some(Duration::from_secs(3)))
                            .unwrap();
                        let mut request = Vec::new();
                        while !request.ends_with(b"\r\n\r\n") {
                            let mut byte = [0];
                            if connection_io(socket.read_exact(&mut byte)).is_none() {
                                continue 'server;
                            }
                            request.push(byte[0]);
                            assert!(request.len() < 16384);
                        }
                        let request = String::from_utf8(request).unwrap();
                        let path = request.split_whitespace().nth(1).unwrap();
                        if DOCUMENT_PATHS.contains(&path) {
                            assert!(
                                request
                                    .to_ascii_lowercase()
                                    .contains("authorization: bearer fake-test-token\r\n")
                            );
                            *counts.lock().unwrap().entry(path.to_owned()).or_default() += 1;
                            socket.set_nonblocking(true).unwrap();
                            pending_documents.push((path.to_owned(), socket));
                            continue;
                        }
                        request_tx.send(request).unwrap();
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
                        if connection_io(reply.write_to(&mut socket)).is_none() {
                            continue;
                        }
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
            document_replies,
            document_requests,
            document_responses,
            closed_documents,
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

    fn document_reply(&self, path: &str, reply: Option<Reply>) {
        assert!(DOCUMENT_PATHS.contains(&path));
        self.document_replies
            .lock()
            .unwrap()
            .insert(path.into(), reply);
    }

    fn document_count(&self, path: &str) -> usize {
        self.document_requests
            .lock()
            .unwrap()
            .get(path)
            .copied()
            .unwrap_or(0)
    }
}

const DOCUMENT_PATHS: [&str; 8] = [
    "/api/plans",
    "/api/assessments",
    "/api/coordination",
    "/api/notices",
    "/api/state",
    "/api/projects/audit",
    "/api/roles/orchestrator-profiles",
    "/api/roles",
];

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take()
            && let Err(panic) = thread.join()
            && !thread::panicking()
        {
            std::panic::resume_unwind(panic);
        }
    }
}

#[test]
fn fake_server_survives_an_incomplete_request() {
    let server = Server::new();
    let response = (|| -> std::io::Result<Vec<u8>> {
        let mut socket = TcpStream::connect(&server.address)?;
        socket.set_read_timeout(Some(Duration::from_secs(3)))?;
        socket.write_all(b"GET /api/ver")?;
        socket.shutdown(std::net::Shutdown::Write)?;
        assert_eq!(socket.read(&mut [0])?, 0);

        let mut socket = TcpStream::connect(&server.address)?;
        socket.set_read_timeout(Some(Duration::from_secs(3)))?;
        socket.write_all(
            b"GET /api/plans HTTP/1.1\r\nAuthorization: Bearer fake-test-token\r\n\r\n",
        )?;
        let mut response = Vec::new();
        socket.read_to_end(&mut response)?;
        Ok(response)
    })();
    // Join before asserting the response so a server failure is not a second panic.
    drop(server);
    let response = String::from_utf8(response.unwrap()).unwrap();
    assert!(response.starts_with("HTTP/1.1 200 Test\r\n"));
    assert!(response.ends_with("\r\n\r\n{\"ok\":false}"));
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

fn run_log_snapshot() -> serde_json::Value {
    let mut snapshot: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
    let mut task = snapshot["snapshot"]["tasks"][0].clone();
    task["id"] = "run-a".into();
    task["project"] = "project a".into();
    task["worktree"] = "tree-a".into();
    let mut other = task.clone();
    other["id"] = "run-b".into();
    other["project"] = "project-b".into();
    other["worktree"] = "tree-b".into();
    let mut no_worktree = task.clone();
    no_worktree["id"] = "no-worktree".into();
    no_worktree["worktree"] = serde_json::Value::Null;
    let mut no_project = task.clone();
    no_project["id"] = "no-project".into();
    no_project["project"] = serde_json::Value::Null;
    snapshot["snapshot"]["tasks"] = serde_json::json!([task, other, no_worktree, no_project]);
    snapshot
}

fn log_reply(offset: u64, size: u64, text: &str, reset: bool) -> Reply {
    Reply::value(serde_json::json!({"ok": true, "offset": offset,
        "size": size, "text": text, "reset": reset}))
}

fn drive_for(cx: &mut TestAppContext, duration: Duration) {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(5));
    }
}

#[gpui_kit::test]
fn selected_run_log_catches_up_polls_and_preserves_lines_on_errors(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    let state = connect(cx, &server);
    server.reply(Reply::stream(&[run_log_snapshot()]));
    wait_state(cx, &state, |s| s.runs().len() == 4);
    state.update(cx, |s, cx| s.select_run(Some("run-a"), cx));
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=0",
    );
    let catch_up_started = Instant::now();
    server.reply(log_reply(23, 40, "first\npar", false));
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=23",
    );
    assert!(catch_up_started.elapsed() < Duration::from_secs(1));
    server.reply(log_reply(40, 40, "tial\r\n", false));
    wait_state(cx, &state, |s| s.log("run-a") == ["first", "partial"]);
    assert!(state.read_with(cx, |s, _| s.log("run-b").is_empty()));

    let changes = Rc::new(Cell::new(0));
    let observed = changes.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&state, move |_, _: &StateEvent, _| {
            observed.set(observed.get() + 1)
        })
    });
    state.update(cx, |s, cx| s.select_run(Some("run-a"), cx));
    cx.run_until_parked();
    assert_eq!(changes.get(), 0);

    // All error forms keep the offset and last good lines. Normal polling must resume.
    for reply in [
        Reply::json(400),
        Reply::json(404),
        Reply::value(serde_json::json!({"ok": false})),
    ] {
        server.request(
            cx,
            "/api/runs/log?project=project+a&worktree=tree-a&offset=40",
        );
        server.reply(reply);
    }
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=40",
    );
    assert_eq!(
        state.read_with(cx, |s, _| s.log("run-a").to_vec()),
        ["first", "partial"]
    );
    assert_eq!(changes.get(), 0);
    server.reply(log_reply(44, 44, "new\n", false));
    wait_state(cx, &state, |s| {
        s.log("run-a") == ["first", "partial", "new"]
    });

    state.update(cx, |s, cx| s.select_run(Some("run-b"), cx));
    assert!(state.read_with(cx, |s, _| s.log("run-a").is_empty()
        && s.log("run-b").is_empty()));
    server.request(
        cx,
        "/api/runs/log?project=project-b&worktree=tree-b&offset=0",
    );
    server.reply(log_reply(5, 5, "beta\n", false));
    wait_state(cx, &state, |s| s.log("run-b") == ["beta"]);

    // Reconnecting discards both the selection and the retained log.
    let replacement = Server::new();
    state.update(cx, |s, cx| s.connect(replacement.config(), cx));
    assert!(state.read_with(cx, |s, _| s.log("run-b").is_empty()));
    replacement.request(cx, "/api/version");
    replacement.reply(Reply::json(200));
    replacement.request(cx, "/api/live/stream?source=dispatch");
    replacement.reply(Reply::stream(&[run_log_snapshot()]));
    wait_state(cx, &state, |s| s.runs().len() == 4);
    state.update(cx, |s, cx| s.select_run(Some("run-b"), cx));
    replacement.request(
        cx,
        "/api/runs/log?project=project-b&worktree=tree-b&offset=0",
    );
    replacement.reply(log_reply(0, 0, "", false));
}

#[gpui_kit::test]
fn absent_run_log_targets_make_no_requests(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    let state = connect(cx, &server);
    server.reply(Reply::stream(&[run_log_snapshot()]));
    wait_state(cx, &state, |s| s.runs().len() == 4);
    for id in [
        None,
        Some("no-worktree"),
        Some("no-project"),
        Some("missing"),
        None,
    ] {
        state.update(cx, |s, cx| s.select_run(id, cx));
        drive_for(cx, Duration::from_millis(1600));
        assert!(
            server.requests.try_recv().is_err(),
            "no log target for {id:?}"
        );
    }
}

#[gpui_kit::test]
fn selected_run_log_starts_when_live_patch_supplies_target(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    let state = connect(cx, &server);
    let mut snapshot = run_log_snapshot();
    snapshot["snapshot"]["tasks"][0]["project"] = serde_json::Value::Null;
    snapshot["snapshot"]["tasks"][0]["worktree"] = serde_json::Value::Null;
    server.reply(Reply::stream(&[snapshot.clone()]));
    wait_state(cx, &state, |s| s.runs().len() == 4);
    state.update(cx, |s, cx| s.select_run(Some("run-a"), cx));
    drive_for(cx, Duration::from_millis(1600));
    assert!(server.requests.try_recv().is_err());

    let mut task = snapshot["snapshot"]["tasks"][0].clone();
    task["project"] = "project a".into();
    task["worktree"] = "tree-a".into();
    let mut patch: serde_json::Value = serde_json::from_str(include_str!(
        "../../crates/a2m-api/tests/fixtures/patch.json"
    ))
    .unwrap();
    patch["seq"] = 5.into();
    patch["revision"] = 5.into();
    patch["tasks"] = serde_json::json!([task]);
    server
        .stream_messages
        .send(format!("data: {patch}\n\n"))
        .unwrap();
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=0",
    );
    server.reply(log_reply(9, 9, "first\npar", false));
    wait_state(cx, &state, |s| s.log("run-a") == ["first"]);

    // Further live updates with the same target retain lines, partial text and cursor.
    for seq in [6, 7] {
        patch["seq"] = seq.into();
        patch["revision"] = seq.into();
        server
            .stream_messages
            .send(format!("data: {patch}\n\n"))
            .unwrap();
        wait_state(cx, &state, |s| s.seq() == seq);
        assert_eq!(
            state.read_with(cx, |s, _| s.log("run-a").to_vec()),
            ["first"]
        );
    }
    let changes = Rc::new(Cell::new(0));
    let observed = changes.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&state, move |_, _: &StateEvent, _| {
            observed.set(observed.get() + 1)
        })
    });
    server
        .stream_messages
        .send(format!("data: {patch}\n\n"))
        .unwrap();
    state.update(cx, |s, cx| s.select_run(Some("run-a"), cx));
    drive_for(cx, Duration::from_millis(200));
    assert_eq!(changes.get(), 0);
    assert!(server.requests.try_recv().is_err());
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=9",
    );
    server.reply(log_reply(14, 14, "tial\n", false));
    wait_state(cx, &state, |s| s.log("run-a") == ["first", "partial"]);
}

#[gpui_kit::test]
fn selected_run_log_restarts_when_live_snapshot_changes_target(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    let state = connect(cx, &server);
    let mut snapshot = run_log_snapshot();
    server.reply(Reply::stream(&[snapshot.clone()]));
    wait_state(cx, &state, |s| s.runs().len() == 4);
    state.update(cx, |s, cx| s.select_run(Some("run-a"), cx));
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=0",
    );
    server.reply(log_reply(7, 7, "old\npar", false));
    wait_state(cx, &state, |s| s.log("run-a") == ["old"]);

    for (seq, field, value, path) in [
        (
            5,
            "project",
            "project-b",
            "/api/runs/log?project=project-b&worktree=tree-a&offset=0",
        ),
        (
            6,
            "worktree",
            "tree-b",
            "/api/runs/log?project=project-b&worktree=tree-b&offset=0",
        ),
    ] {
        snapshot["seq"] = seq.into();
        snapshot["revision"] = seq.into();
        snapshot["snapshot"]["seq"] = seq.into();
        snapshot["snapshot"]["revision"] = seq.into();
        snapshot["snapshot"]["tasks"][0][field] = value.into();
        server
            .stream_messages
            .send(format!("data: {snapshot}\n\n"))
            .unwrap();
        server.request(cx, path);
        assert!(state.read_with(cx, |s, _| s.log("run-a").is_empty()));
        server.reply(log_reply(9, 9, "new\npiece", false));
        wait_state(cx, &state, |s| s.log("run-a") == ["new"]);
    }
}

#[gpui_kit::test]
fn runs_view_selects_logs_and_cancels_an_old_inflight_request(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let server = Server::new();
    let state = connect(cx, &server);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| views::live::LiveView::new(&state, window, cx))
        })
        .unwrap()
    });
    let mut snapshot = run_log_snapshot();
    snapshot["snapshot"]["tasks"]
        .as_array_mut()
        .unwrap()
        .truncate(2);
    server.reply(Reply::stream(&[snapshot.clone()]));
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=0",
    );
    // The initial request remains unanswered while the table changes selection.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("run-b", cx);
    })
    .unwrap();
    server.reply(log_reply(6, 6, "stale\n", false));
    server.request(
        cx,
        "/api/runs/log?project=project-b&worktree=tree-b&offset=0",
    );
    assert!(state.read_with(cx, |s, _| s.log("run-a").is_empty()
        && s.log("run-b").is_empty()));
    server.reply(log_reply(5, 5, "beta\n", false));
    wait_state(cx, &state, |s| s.log("run-b") == ["beta"]);

    // Removing the selected row makes refresh select the remaining run from byte zero.
    snapshot["seq"] = 5.into();
    snapshot["revision"] = 5.into();
    snapshot["snapshot"]["seq"] = 5.into();
    snapshot["snapshot"]["revision"] = 5.into();
    snapshot["snapshot"]["tasks"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    server
        .stream_messages
        .send(format!("data: {snapshot}\n\n"))
        .unwrap();
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=0",
    );
    assert!(state.read_with(cx, |s, _| s.log("run-b").is_empty()));
    server.reply(log_reply(6, 6, "alpha\n", false));
    wait_state(cx, &state, |s| s.log("run-a") == ["alpha"]);
    // A refresh must preserve the selected run and its cursor.
    state.update(cx, |_, cx| cx.emit(StateEvent::Changed));
    server.request(
        cx,
        "/api/runs/log?project=project+a&worktree=tree-a&offset=6",
    );
    server.reply(log_reply(6, 6, "", false));
}

fn document_values() -> [serde_json::Value; 4] {
    use serde_json::json;
    [
        json!({"ok": true, "plans": [
            {"id": "z-plan", "revision": 3, "state": "ready", "stateLabel": "Ready",
             "tone": "good", "objective": "Server objective", "project": "project",
             "tasks": [{"id": "task", "state": "queued"}], "counts": {"queued": 1}},
            {"id": "a-plan", "revision": 1, "state": "draft", "stateLabel": "Draft", "tone": "quiet"}
        ]}),
        json!({"ok": true, "assessments": [
            {"id": "old", "state": "pending", "updatedAt": "2026-12-08T10:00:00Z"},
            {"id": "new", "state": "accepted", "project": "project", "revision": 3,
             "updatedAt": "2026-12-09T10:00:00Z", "stages": ["local", "verification"]}
        ]}),
        json!({"ok": true, "recent": [
            {"id": "detail", "at": "2026-12-09T10:00:00Z", "detail": "Server detail", "type": "ignored"},
            {"id": "empty", "at": "2026-12-09T09:00:00Z", "detail": "", "type": "fallback"},
            {"id": "missing", "at": "2026-12-09T08:00:00Z", "type": "missing detail"},
            {"at": "2026-12-09T07:00:00Z", "detail": "missing id"},
            {"id": "bad-at", "at": 42}, {"id": 42, "at": "invalid id"}
        ]}),
        json!({"ok": true, "notices": [
            {"id": "high", "at": "now", "severity": "high", "title": "Server title",
             "kind": "failure", "project": "project", "agent": "codex"},
            {"id": "dismissed", "at": "now", "severity": "high", "dismissed": true},
            {"id": "medium", "at": "now", "severity": "medium", "kind": "review", "project": "", "agent": "agy"},
            {"id": "unknown", "at": "now", "severity": "other", "kind": "update"},
            {"id": "id-title", "at": "now"}
        ]}),
    ]
}

fn serve_documents(server: &Server) {
    for (path, value) in DOCUMENT_PATHS.into_iter().zip(document_values()) {
        server.document_reply(path, Some(Reply::value(value)));
    }
    server.document_reply("/api/state", Some(Reply::value(fleet_value())));
    for path in &DOCUMENT_PATHS[5..] {
        server.document_reply(path, Some(Reply::value(serde_json::json!({"ok": false}))));
    }
}

fn fleet_value() -> serde_json::Value {
    serde_json::json!({
        "ok": true,
        "scan": {"agents": [
            {"id": "pi", "model": {"value": "server-model"}, "ready": true},
            {"id": "unconfigured", "model": null, "ready": false}
        ]},
        "strategy": {"agents": [{"id": "pi", "lane": "tests"}]},
        "providers": {"bindings": [{"agent": "pi", "provider": "native", "fallback": ["backup"]}]},
        "summary": {"drift": []}
    })
}

fn full_state_value() -> serde_json::Value {
    let mut response = fleet_value();
    response["scan"]["projects"] = serde_json::json!([{
        "name": "live-project", "hasFleet": true, "fleetAgents": ["pi"],
        "fleet": {"policy": {"orchestrator": "lead"}, "lanes": [{"agent": "pi"}]},
        "docs": {"fleet": true},
        "tooling": {"tokeneconomizer": {"agents": {"pi": true}}}
    }]);
    response["providers"]["providers"] = serde_json::json!([{
        "id": "native", "label": "Live provider", "models": ["server-model"],
        "validationStatus": "accepted"
    }]);
    response
}

#[gpui_kit::test]
fn one_state_response_populates_all_screens_and_unknowns(cx: &mut TestAppContext) {
    use gpui_kit::base::test_support::texts;
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let server = Server::new();
    server.document_reply("/api/state", Some(Reply::value(full_state_value())));
    let state = connect(cx, &server);
    server.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| {
        !state.providers().is_empty()
            && !state.projects().is_empty()
            && !state.project_tooling().is_empty()
            && !state.agent_tooling().is_empty()
            && state.fleet().len() == 2
    });
    assert_eq!(server.document_count("/api/state"), 1);
    state.read_with(cx, |state, _| {
        assert_eq!(state.providers()[0].label, "Live provider");
        assert_eq!(state.projects()[0].orchestrator, "lead");
        assert_eq!(state.project_tooling()[0].project, "live-project");
        assert_eq!(state.agent_tooling()[0].agent, "pi");
        assert!(state.agent_tooling()[0].registered);
    });
    let (projects, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| views::projects::ProjectsView::new(&state, window, cx))
        })
        .unwrap()
    });
    cx.update_window(projects, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("doc-live-project-I").label(),
            Some("Index unknown")
        );
        assert_eq!(
            window.find("doc-live-project-L").label(),
            Some("Log unknown")
        );
        let label = window.find("live-project").label().unwrap().to_owned();
        assert!(label.contains('—'));
        assert!(!label.contains("missing"));
        window.click("live-project", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(projects, |_, window, cx| {
        window.render_frame(cx);
        assert!(texts(window).iter().any(|text| text.visible()
            && text.text()
                == "Documents: Schema present · Index unknown · Log unknown · Glossary unknown"));
    })
    .unwrap();
    let (tooling, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| views::tooling::ToolingView::new(&state, window, cx))
        })
        .unwrap()
    });
    cx.update_window(tooling, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("tooling-project-live-project").label(),
            Some("live-project, —, —, —, —")
        );
        assert!(
            texts(window)
                .iter()
                .any(|text| text.visible() && text.text() == "Missing on 0 projects")
        );
    })
    .unwrap();
    let replacement = Server::new();
    for path in DOCUMENT_PATHS {
        replacement.document_reply(path, None);
    }
    state.update(cx, |state, cx| state.connect(replacement.config(), cx));
    state.read_with(cx, |state, _| {
        assert!(state.fleet().is_empty());
        assert!(state.providers().is_empty());
        assert!(state.projects().is_empty());
        assert!(state.project_tooling().is_empty());
        assert!(state.agent_tooling().is_empty());
    });
    replacement.request(cx, "/api/version");
    replacement.reply(Reply::json(200));
    replacement.request(cx, "/api/live/stream?source=dispatch");
    replacement.reply(Reply::stream(&[]));
}

fn documents_loaded(state: &AppState) -> bool {
    state.plans().len() == 2
        && state.assessments().len() == 2
        && state.coordination().len() == 3
        && state.notices().len() == 4
}

#[gpui_kit::test]
fn fleet_and_dashboard_follow_polled_state_and_late_fleet(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    serve_documents(&server);
    server.document_reply("/api/state", None);
    let state = connect(cx, &server);
    // Three failed stream opens activate the polling twin.
    for attempt in 0..3 {
        if attempt > 0 {
            server.request(cx, "/api/live/stream?source=dispatch");
        }
        server.reply(Reply::json(404));
    }
    server.request(cx, "/api/live/state?source=dispatch");
    let mut snapshot: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
    snapshot["snapshot"]["tasks"][0]["lifecycle"] = "running".into();
    snapshot["snapshot"]["counts"]["fleet"] = serde_json::json!({
        "running": 3, "queued": 2, "awaitingOrchestrator": 4, "awaitingHuman": 5,
        "completed": 99, "reassigned": 99
    });
    server.reply(Reply::value(
        serde_json::json!({"kind": "snapshot", "snapshot": snapshot["snapshot"]}),
    ));
    wait_state(cx, &state, |state| {
        state.seq() == 4 && documents_loaded(state)
    });
    state.read_with(cx, |state, _| {
        assert!(state.fleet().is_empty());
        assert_eq!(state.recent_dispatches()[0].lane, "");
        assert_eq!(
            state.summary(),
            state::Summary {
                running: 3,
                queued: 2,
                held: 9,
                merged_today: None,
                reassigned: None,
            }
        );
    });
    server.document_reply("/api/state", Some(Reply::value(fleet_value())));
    wait_state(cx, &state, |state| state.fleet().len() == 2);
    state.read_with(cx, |state, _| {
        assert_eq!(state.fleet()[0].agent, "pi");
        assert_eq!(state.fleet()[0].model, "server-model");
        assert_eq!(state.fleet()[0].lane, "tests");
        assert!(state.fleet()[0].busy);
        assert!(!state.fleet()[1].busy);
        assert!(
            state
                .fleet()
                .iter()
                .all(|row| row.command.is_none() && row.merged_7d.is_none())
        );
        assert_eq!(state.recent_dispatches()[0].lane, "tests");
        assert_eq!(
            state.recent_dispatches()[0].result,
            state::DispatchResult::Running
        );
        assert_eq!(state.summary().merged_today, None);
        assert_eq!(state.summary().reassigned, None);
    });
}

#[gpui_kit::test]
fn fleet_failure_does_not_break_plans_notices_or_dashboard(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    serve_documents(&server);
    server.document_reply("/api/state", Some(Reply::json(500)));
    let state = connect(cx, &server);
    let mut snapshot: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
    snapshot["snapshot"]["counts"]["fleet"]["running"] = 7.into();
    server.reply(Reply::stream(&[snapshot]));
    wait_state(cx, &state, |state| {
        state.seq() == 4 && documents_loaded(state)
    });
    state.read_with(cx, |state, _| {
        assert!(state.fleet().is_empty());
        assert!(state.providers().is_empty());
        assert!(state.projects().is_empty());
        assert!(state.project_tooling().is_empty());
        assert!(state.agent_tooling().is_empty());
        assert_eq!(state.summary().running, 7);
        assert_eq!(
            state.recent_dispatches()[0].result,
            state::DispatchResult::Merged
        );
        assert_eq!(state.recent_dispatches()[0].lane, "");
    });
}

#[gpui_kit::test]
fn sse_patches_refresh_busy_summary_and_dispatches(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    serve_documents(&server);
    let state = connect(cx, &server);
    let mut snapshot: serde_json::Value = serde_json::from_str(SNAPSHOT).unwrap();
    snapshot["snapshot"]["tasks"][0]["lifecycle"] = "running".into();
    snapshot["snapshot"]["counts"]["fleet"]["running"] = 1.into();
    server.reply(Reply::stream(&[snapshot]));
    wait_state(cx, &state, |state| {
        state.seq() == 4 && state.fleet().len() == 2
    });
    state.read_with(cx, |state, _| {
        assert!(state.fleet()[0].busy);
        assert_eq!(state.summary().running, 1);
        assert_eq!(
            state.recent_dispatches()[0].result,
            state::DispatchResult::Running
        );
    });
    let mut patch: serde_json::Value = serde_json::from_str(include_str!(
        "../../crates/a2m-api/tests/fixtures/patch.json"
    ))
    .unwrap();
    patch["seq"] = 5.into();
    patch["revision"] = 5.into();
    patch["tasks"][0]["lifecycle"] = "awaiting_review".into();
    patch["counts"]["fleet"] = serde_json::json!({"queued": 2, "awaitingHuman": 3});
    server
        .stream_messages
        .send(format!("data: {patch}\n\n"))
        .unwrap();
    wait_state(cx, &state, |state| state.seq() == 5);
    state.read_with(cx, |state, _| {
        assert!(!state.fleet()[0].busy);
        assert_eq!(
            state.summary(),
            state::Summary {
                running: 0,
                queued: 2,
                held: 3,
                merged_today: None,
                reassigned: None,
            }
        );
        assert_eq!(
            state.recent_dispatches()[0].result,
            state::DispatchResult::Review
        );
        assert_eq!(state.recent_dispatches()[0].lane, "tests");
    });
    patch["seq"] = 6.into();
    patch["revision"] = 6.into();
    patch["removed"] = serde_json::json!([patch["tasks"][0]["id"]]);
    patch["tasks"] = serde_json::json!([]);
    patch["counts"] = serde_json::Value::Null;
    server
        .stream_messages
        .send(format!("data: {patch}\n\n"))
        .unwrap();
    wait_state(cx, &state, |state| state.seq() == 6);
    state.read_with(cx, |state, _| {
        assert!(!state.fleet()[0].busy);
        assert!(state.recent_dispatches().is_empty());
        assert_eq!(state.summary(), state::Summary::default());
    });
}

#[gpui_kit::test]
fn documents_are_mapped_from_the_server(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    serve_documents(&server);
    let state = connect(cx, &server);
    server.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| {
        documents_loaded(state) && state.status() == ConnectionStatus::Live
    });
    state.read_with(cx, |state, _| {
        assert_eq!(state.summary().merged_today, None);
        assert_eq!(state.summary().reassigned, None);
        let [plans, assessments, _, _] = document_values();
        let plans: a2m_api::PlansResponse = serde_json::from_value(plans).unwrap();
        assert_eq!(state.plans(), a2m_model::plan_rows(&plans));
        for plan in &plans.plans {
            assert_eq!(state.plan(&plan.id), Some(plan));
        }
        assert_eq!(state.plan("missing"), None);
        assert_eq!(state.plans()[0].id, "a-plan");
        assert_eq!(state.plans()[1].counts, "queued: 1");
        assert_eq!(
            state.assessments(),
            a2m_model::assessment_rows(&serde_json::from_value(assessments).unwrap())
        );
        assert_eq!(state.assessments()[0].id, "new");
        assert_eq!(state.assessments()[0].stages, "local, verification");
        assert_eq!(
            state
                .coordination()
                .iter()
                .map(|entry| (entry.id.as_str(), entry.at.as_str(), entry.summary.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("detail", "2026-12-09T10:00:00Z", "Server detail"),
                ("empty", "2026-12-09T09:00:00Z", "fallback"),
                ("missing", "2026-12-09T08:00:00Z", "missing detail"),
            ]
        );
        assert_eq!(
            state
                .notices()
                .iter()
                .map(|notice| (
                    notice.id.as_str(),
                    notice.severity.clone(),
                    notice.title.as_str(),
                    notice.body.as_str()
                ))
                .collect::<Vec<_>>(),
            vec![
                (
                    "high",
                    state::NoticeSeverity::Danger,
                    "Server title",
                    "failure · project · codex"
                ),
                (
                    "medium",
                    state::NoticeSeverity::Warning,
                    "review",
                    "review · agy"
                ),
                ("unknown", state::NoticeSeverity::Info, "update", "update"),
                ("id-title", state::NoticeSeverity::Info, "id-title", ""),
            ]
        );
        assert!(state.notices().iter().all(|notice| notice.action.is_none()));
    });
}

#[gpui_kit::test]
fn slow_and_failed_documents_do_not_delay_other_routes_or_live_messages(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    serve_documents(&server);
    server.document_reply("/api/plans", None);
    server.document_reply("/api/assessments", Some(Reply::json(500)));
    let state = connect(cx, &server);
    server.reply(Reply::stream(&[serde_json::from_str(SNAPSHOT).unwrap()]));
    wait_state(cx, &state, |state| {
        state.status() == ConnectionStatus::Live
            && state.seq() == 4
            && state.coordination().len() == 3
            && state.notices().len() == 4
    });
    state.read_with(cx, |state, _| {
        assert!(state.plans().is_empty());
        assert!(state.assessments().is_empty());
    });
    server.document_reply(
        "/api/plans",
        Some(Reply::value(document_values()[0].clone())),
    );
    wait_state(cx, &state, |state| state.plans().len() == 2);
    state.read_with(cx, |state, _| {
        assert_eq!(state.status(), ConnectionStatus::Live);
        assert!(state.assessments().is_empty());
        assert_eq!(state.runs().len(), 1);
    });
}

#[gpui_kit::test]
fn unchanged_and_failed_refetches_preserve_data_without_notifications(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let unchanged = Server::new();
    let failing = Server::new();
    let changing = Server::new();
    serve_documents(&unchanged);
    serve_documents(&failing);
    serve_documents(&changing);
    for server in [&unchanged, &failing, &changing] {
        server.document_reply("/api/state", Some(Reply::value(full_state_value())));
        for (path, value) in DOCUMENT_PATHS[5..].iter().zip(joined_document_values()) {
            server.document_reply(path, Some(Reply::value(value)));
        }
    }
    let state = connect(cx, &unchanged);
    unchanged.reply(Reply::stream(&[]));
    let retained = connect(cx, &failing);
    failing.reply(Reply::stream(&[]));
    let refreshed = connect(cx, &changing);
    changing.reply(Reply::stream(&[]));
    for entity in [&state, &retained, &refreshed] {
        wait_state(cx, entity, |state| {
            documents_loaded(state)
                && (0..3).all(|route| joined_route_loaded(state, route))
                && state.fleet().len() == 2
                && state.providers().len() == 1
                && state.projects().len() == 1
                && state.project_tooling().len() == 1
                && state.agent_tooling().len() == 1
                && state.status() == ConnectionStatus::Live
        });
    }
    let events = Rc::new(Cell::new(0));
    let notifications = Rc::new(Cell::new(0));
    let mut subscriptions = Vec::new();
    for entity in [&state, &retained] {
        subscriptions.push(cx.update(|cx| {
            let events = events.clone();
            cx.subscribe(entity, move |_, _: &StateEvent, _| {
                events.set(events.get() + 1)
            })
        }));
        subscriptions.push(cx.update(|cx| {
            let notifications = notifications.clone();
            cx.observe(entity, move |_, _| {
                notifications.set(notifications.get() + 1)
            })
        }));
    }
    failing.document_reply("/api/plans", Some(Reply::json(500)));
    failing.document_reply(
        "/api/assessments",
        Some(Reply::value(serde_json::json!({"ok": false}))),
    );
    failing.document_reply(
        "/api/coordination",
        Some(Reply::value(serde_json::json!({"ok": false, "recent": []}))),
    );
    let mut bad_notices = Reply::json(200);
    bad_notices.body = "invalid JSON".into();
    failing.document_reply("/api/notices", Some(bad_notices));
    failing.document_reply(
        "/api/state",
        Some(Reply::value(
            serde_json::json!({"ok": false, "scan": {"agents": []}}),
        )),
    );
    for (path, status) in DOCUMENT_PATHS[5..].iter().zip([500, 404, 500]) {
        failing.document_reply(path, Some(Reply::json(status)));
    }
    let [mut plans, mut assessments, mut coordination, mut notices] = document_values();
    // Changes to plan details must notify even when the derived rows are identical.
    plans["plans"][0]["objective"] = "Updated objective".into();
    assessments["assessments"][1]["state"] = "rejected".into();
    coordination["recent"][0]["detail"] = "Updated detail".into();
    notices["notices"][0]["title"] = "Updated title".into();
    for (path, value) in DOCUMENT_PATHS
        .into_iter()
        .zip([plans, assessments, coordination, notices])
    {
        changing.document_reply(path, Some(Reply::value(value)));
    }

    let mut changed_state = full_state_value();
    changed_state["providers"]["providers"][0]["label"] = "Updated provider".into();
    changed_state["scan"]["projects"][0]["fleet"]["policy"]["orchestrator"] = "updated-lead".into();
    changed_state["scan"]["projects"][0]["tooling"]["rtk"] = true.into();
    changed_state["scan"]["projects"][0]["tooling"]["tokeneconomizer"]["agents"]["pi"] =
        false.into();
    changing.document_reply("/api/state", Some(Reply::value(changed_state)));
    let [mut audit, mut profiles, mut roles] = joined_document_values();
    audit["projects"]["live-project"]["summary"]["stale"] = 4.into();
    profiles["profiles"]["lead"]["model"] = "updated-model".into();
    roles["roles"] = serde_json::json!({"verifier": {"provider": "native"}});
    for (path, value) in DOCUMENT_PATHS[5..].iter().zip([audit, profiles, roles]) {
        changing.document_reply(path, Some(Reply::value(value)));
    }

    // Exercise the production 15-second cadence without a configurable public interval.
    let deadline = Instant::now() + Duration::from_secs(20);
    while [&unchanged, &failing, &changing]
        .iter()
        .any(|server| server.document_responses.load(Ordering::SeqCst) < DOCUMENT_PATHS.len() * 2)
    {
        cx.run_until_parked();
        assert!(Instant::now() < deadline, "document routes did not refresh");
        thread::sleep(Duration::from_millis(5));
    }
    wait_state(cx, &refreshed, |state| {
        state.plan("z-plan").unwrap().objective.as_deref() == Some("Updated objective")
            && state.assessments()[0].state == "rejected"
            && state.coordination()[0].summary == "Updated detail"
            && state.notices()[0].title == "Updated title"
            && state.providers()[0].label == "Updated provider"
            && state.projects()[0].orchestrator == "updated-lead"
            && state.project_tooling()[0].rtk == state::ToolState::Installed
            && !state.agent_tooling()[0].registered
            && state.projects()[0].stale_lanes == 4
            && state.orchestrator_profiles()[0].model == "updated-model"
            && state.orchestrator_profiles()[0].projects == 0
            && state.providers()[0]
                .bound_agents
                .contains(&("verifier".into(), "Role".into()))
    });
    // Drive delivery after every response was written, including unchanged/error responses
    // which deliberately provide no observable completion event on the entity.
    let settle = Instant::now() + Duration::from_millis(250);
    while Instant::now() < settle {
        cx.run_until_parked();
        thread::sleep(Duration::from_millis(5));
    }
    for entity in [&state, &retained] {
        entity.read_with(cx, |state, _| {
            assert!(documents_loaded(state));
            assert_eq!(state.fleet().len(), 2);
            assert_eq!(state.fleet()[0].model, "server-model");
            assert_eq!(state.providers()[0].label, "Live provider");
            assert!((0..3).all(|route| joined_route_loaded(state, route)));
            assert_eq!(state.orchestrator_profiles()[0].model, "live-model");
            assert_eq!(state.projects()[0].orchestrator, "lead");
            assert_eq!(state.project_tooling()[0].rtk, state::ToolState::Unknown);
            assert!(state.agent_tooling()[0].registered);
            assert_eq!(state.status(), ConnectionStatus::Live);
            assert_eq!(
                state.plan("z-plan").unwrap().objective.as_deref(),
                Some("Server objective")
            );
        });
    }
    assert_eq!(events.get(), 0);
    assert_eq!(notifications.get(), 0);
}

#[gpui_kit::test]
fn reconnect_and_drop_cancel_in_flight_document_requests(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let first = Server::new();
    let second = Server::new();
    for server in [&first, &second] {
        for path in DOCUMENT_PATHS {
            server.document_reply(path, None);
        }
    }
    let state = connect(cx, &first);
    first.reply(Reply::stream(&[]));
    drive_until(cx, || {
        DOCUMENT_PATHS
            .iter()
            .all(|path| first.document_count(path) == 1)
    });
    state.update(cx, |state, cx| state.connect(second.config(), cx));
    second.request(cx, "/api/version");
    second.reply(Reply::json(200));
    second.request(cx, "/api/live/stream?source=dispatch");
    second.reply(Reply::stream(&[]));
    drive_until(cx, || {
        first.closed_documents.load(Ordering::SeqCst) == DOCUMENT_PATHS.len()
    });
    serve_documents(&first);
    wait_state(cx, &state, |state| state.status() == ConnectionStatus::Live);
    drive_until(cx, || {
        DOCUMENT_PATHS
            .iter()
            .all(|path| second.document_count(path) == 1)
    });
    state.read_with(cx, |state, _| {
        assert!(state.plans().is_empty());
        assert!(state.assessments().is_empty());
        assert!(state.coordination().is_empty());
        assert!(state.notices().is_empty());
    });
    cx.update(|_| drop(state));
    drive_until(cx, || {
        second.closed_documents.load(Ordering::SeqCst) == DOCUMENT_PATHS.len()
    });
}

#[gpui_kit::test]
fn reconnect_discards_document_updates_already_queued_by_the_old_feed(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let first = Server::new();
    for path in DOCUMENT_PATHS {
        first.document_reply(path, None);
    }
    let state = connect(cx, &first);
    first.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| state.status() == ConnectionStatus::Live);
    drive_until(cx, || {
        DOCUMENT_PATHS
            .iter()
            .all(|path| first.document_count(path) == 1)
    });
    assert_eq!(cx.dispatcher.scheduler().pending_task_counts().0, 0);

    // Queue successful document responses without driving the GPUI receiver.
    serve_documents(&first);
    let deadline = Instant::now() + Duration::from_secs(8);
    while first.document_responses.load(Ordering::SeqCst) < DOCUMENT_PATHS.len()
        || cx.dispatcher.scheduler().pending_task_counts().0 == 0
    {
        assert!(
            Instant::now() < deadline,
            "old documents did not queue an update"
        );
        thread::sleep(Duration::from_millis(5));
    }
    state.read_with(cx, |state, _| {
        assert!(state.plans().is_empty());
        assert!(state.assessments().is_empty());
        assert!(state.coordination().is_empty());
        assert!(state.notices().is_empty());
    });
    let second = Server::new();
    state.update(cx, |state, cx| state.connect(second.config(), cx));
    // Every subsequent change must belong to the empty replacement connection.
    let _events = cx.update(|cx| {
        cx.subscribe(&state, |state, _: &StateEvent, cx| {
            let state = state.read(cx);
            assert!(state.plans().is_empty());
            assert_eq!(state.plan("z-plan"), None);
            assert!(state.assessments().is_empty());
            assert!(state.coordination().is_empty());
            assert!(state.notices().is_empty());
        })
    });
    second.request(cx, "/api/version");
    second.reply(Reply::json(200));
    second.request(cx, "/api/live/stream?source=dispatch");
    second.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| state.status() == ConnectionStatus::Live);
    drive_until(cx, || first.closed_streams.load(Ordering::SeqCst) == 1);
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
        for path in DOCUMENT_PATHS {
            assert_eq!(server.document_count(path), 0);
        }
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
        assert!(state.recent_dispatches().is_empty());
        assert_eq!(state.summary(), state::Summary::default());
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
    state.read_with(cx, |state, _| {
        assert!(state.fleet().is_empty());
        assert!(state.recent_dispatches().is_empty());
        assert_eq!(state.summary(), state::Summary::default());
    });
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

fn joined_document_values() -> [serde_json::Value; 3] {
    use serde_json::json;
    [
        json!({"ok": true, "projects": {"live-project": {"summary": {"stale": 3}}}}),
        json!({"ok": true, "profiles": {"lead": {"agent": "claude", "model": "live-model"}}, "default": "lead"}),
        json!({"ok": true, "roles": {"reviewer": {"provider": "native"}}}),
    ]
}

fn serve_joined_documents(server: &Server) {
    serve_documents(server);
    let mut response = full_state_value();
    response["scan"]["projects"][0]["fleet"]["policy"] = serde_json::json!({});
    server.document_reply("/api/state", Some(Reply::value(response)));
    for (path, value) in DOCUMENT_PATHS[5..].iter().zip(joined_document_values()) {
        server.document_reply(path, Some(Reply::value(value)));
    }
}

fn joined_route_loaded(state: &AppState, route: usize) -> bool {
    match route {
        0 => state.projects().first().is_some_and(|p| p.stale_lanes == 3),
        1 => state
            .orchestrator_profiles()
            .first()
            .is_some_and(|p| p.projects == 1),
        _ => state
            .providers()
            .first()
            .is_some_and(|p| p.bound_agents.contains(&("reviewer".into(), "Role".into()))),
    }
}

#[gpui_kit::test]
fn settings_audit_and_roles_populate_live_screens(cx: &mut TestAppContext) {
    use gpui_kit::base::test_support::texts;
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    cx.update(theme::apply);
    let server = Server::new();
    serve_joined_documents(&server);
    let state = connect(cx, &server);
    server.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| {
        (0..3).all(|route| joined_route_loaded(state, route))
    });
    state.read_with(cx, |state, _| {
        assert_eq!(state.projects()[0].orchestrator, "lead");
        let profile = &state.orchestrator_profiles()[0];
        assert_eq!(profile.runtime, "claude");
        assert_eq!(profile.model, "live-model");
        assert!(profile.is_default);
        assert!(profile.role_check.is_empty());
        assert!(state.orchestrator_rules().is_empty());
    });
    for path in &DOCUMENT_PATHS[5..] {
        assert_eq!(server.document_count(path), 1);
    }
    let (handle, _) = cx.update(|cx| {
        gpui_kit::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| views::Shell::new(state.clone(), window, cx))
        })
        .unwrap()
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-settings", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("orchestrator-profile-lead").label(),
            Some("lead (default), claude, live-model, —, 1")
        );
        assert!(
            texts(window)
                .iter()
                .any(|t| t.visible() && t.text() == "No routing rules")
        );
        window.click("nav-projects", cx);
        window.render_frame(cx);
        assert!(
            window
                .find("live-project")
                .label()
                .unwrap()
                .contains("3 stale")
        );
        window.click("nav-providers", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("provider-bound-agent-native-reviewer").label(),
            Some("reviewer · Role")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn failed_join_routes_leave_other_documents_and_live_feed_working(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    for failed in 0..3 {
        for status in [500, 404] {
            let server = Server::new();
            serve_joined_documents(&server);
            server.document_reply(DOCUMENT_PATHS[5 + failed], Some(Reply::json(status)));
            let state = connect(cx, &server);
            server.reply(Reply::stream(&[serde_json::from_str(SNAPSHOT).unwrap()]));
            wait_state(cx, &state, |state| {
                state.seq() == 4
                    && documents_loaded(state)
                    && state.fleet().len() == 2
                    && state.project_tooling().len() == 1
                    && (0..3)
                        .filter(|route| *route != failed)
                        .all(|route| joined_route_loaded(state, route))
            });
            state.read_with(cx, |state, _| {
                assert_eq!(state.status(), ConnectionStatus::Live);
                assert!(!joined_route_loaded(state, failed));
                match failed {
                    0 => assert_eq!(state.projects()[0].stale_lanes, 0),
                    1 => {
                        assert!(state.orchestrator_profiles().is_empty());
                        assert!(state.projects()[0].orchestrator.is_empty());
                    }
                    _ => assert_eq!(
                        state.providers()[0].bound_agents,
                        vec![("pi".into(), "Default".into())]
                    ),
                }
            });
        }
    }
}

#[gpui_kit::test]
fn slow_join_routes_do_not_hold_up_other_documents(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    for slow in 0..3 {
        let server = Server::new();
        serve_joined_documents(&server);
        let path = DOCUMENT_PATHS[5 + slow];
        server.document_reply(path, None);
        let state = connect(cx, &server);
        server.reply(Reply::stream(&[serde_json::from_str(SNAPSHOT).unwrap()]));
        wait_state(cx, &state, |state| {
            documents_loaded(state)
                && state.seq() == 4
                && (0..3)
                    .filter(|route| *route != slow)
                    .all(|route| joined_route_loaded(state, route))
        });
        state.read_with(cx, |state, _| assert!(!joined_route_loaded(state, slow)));
        server.document_reply(
            path,
            Some(Reply::value(joined_document_values()[slow].clone())),
        );
        wait_state(cx, &state, |state| {
            (0..3).all(|route| joined_route_loaded(state, route))
        });
    }
}

#[gpui_kit::test]
fn loading_ends_with_the_first_state_document_and_resets_on_connect(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let server = Server::new();
    serve_documents(&server);
    let state = cx.new(|cx| AppState::disconnected(server.address.clone(), cx));
    state.update(cx, |state, cx| state.connect(server.config(), cx));
    // Connecting with no state document yet: the wait is visible.
    state.read_with(cx, |state, _| assert!(state.is_loading()));

    server.request(cx, "/api/version");
    server.reply(Reply::json(200));
    server.request(cx, "/api/live/stream?source=dispatch");
    server.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| {
        state.status() == ConnectionStatus::Live && !state.is_loading()
    });

    // connect() again resets the wait until the new server returns the state.
    let replacement = Server::new();
    state.update(cx, |state, cx| state.connect(replacement.config(), cx));
    state.read_with(cx, |state, _| assert!(state.is_loading()));
    serve_documents(&replacement);
    replacement.request(cx, "/api/version");
    replacement.reply(Reply::json(200));
    replacement.request(cx, "/api/live/stream?source=dispatch");
    replacement.reply(Reply::stream(&[]));
    wait_state(cx, &state, |state| {
        state.status() == ConnectionStatus::Live && !state.is_loading()
    });
}
