use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

struct Gateway {
    addresses: Vec<SocketAddr>,
}

impl Gateway {
    fn from_env() -> Option<Self> {
        let url = match std::env::var("A2M_A2A_URL") {
            Ok(url) => url,
            Err(_) => {
                println!("skipping A2A conformance check: A2M_A2A_URL is unset");
                return None;
            }
        };

        let authority = url
            .strip_prefix("http://")
            .expect("A2M_A2A_URL must use plain http://")
            .split('/')
            .next()
            .expect("A2M_A2A_URL must contain a host");
        let (host, port) = if let Some(bracketed_host) = authority.strip_prefix('[') {
            let (host, port) = bracketed_host
                .split_once("]:")
                .expect("IPv6 A2M_A2A_URL must include a port");
            (host, port)
        } else {
            authority
                .rsplit_once(':')
                .expect("A2M_A2A_URL must include a port")
        };
        let port = port
            .parse::<u16>()
            .expect("A2M_A2A_URL port must be a number");
        let addresses: Vec<_> = (host, port)
            .to_socket_addrs()
            .expect("A2M_A2A_URL host must resolve")
            .filter(|address| address.ip().is_loopback())
            .collect();
        assert!(
            !addresses.is_empty(),
            "A2M_A2A_URL must resolve to a loopback address"
        );

        Some(Self { addresses })
    }

    fn post(&self, body: &str, version: Option<&str>) -> (Vec<u8>, Value) {
        let mut last_error = None;
        let mut stream = self
            .addresses
            .iter()
            .find_map(
                |address| match TcpStream::connect_timeout(address, Duration::from_secs(5)) {
                    Ok(stream) => Some(stream),
                    Err(error) => {
                        last_error = Some(error);
                        None
                    }
                },
            )
            .unwrap_or_else(|| panic!("could not connect to A2A gateway: {last_error:?}"));
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("set read timeout");
        stream
            .set_write_timeout(Some(Duration::from_secs(10)))
            .expect("set write timeout");

        let address = stream.peer_addr().expect("gateway peer address");
        let host = if address.is_ipv6() {
            format!("[{}]:{}", address.ip(), address.port())
        } else {
            format!("{}:{}", address.ip(), address.port())
        };
        let mut request = format!(
            "POST /rpc HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
            body.len()
        );
        if let Some(version) = version {
            request.push_str(&format!("A2A-Version: {version}\r\n"));
        }
        request.push_str("\r\n");
        request.push_str(body);
        stream
            .write_all(request.as_bytes())
            .expect("write A2A request");

        let mut response = Vec::new();
        stream
            .read_to_end(&mut response)
            .expect("read A2A response");
        let header_end = response
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("A2A gateway response must contain HTTP headers");
        let body = response[header_end + 4..].to_vec();
        let value = serde_json::from_slice(&body)
            .unwrap_or_else(|error| panic!("A2A response body is not JSON: {error}"));
        (body, value)
    }
}

fn get_task(tenant: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "GetTask",
        "params": {
            "tenant": tenant,
            "id": "no-such-task"
        }
    })
    .to_string()
}

fn assert_error<'a>(response: &'a Value, code: i64, message: Option<&str>) -> &'a Value {
    let error = response
        .get("error")
        .unwrap_or_else(|| panic!("expected JSON-RPC error response, got {response}"));
    assert_eq!(error["code"], code, "{response}");
    if let Some(message) = message {
        assert_eq!(error["message"], message, "{response}");
    }
    error
}

fn assert_a2a_error(error: &Value, reason: &str) {
    let details = error["data"]
        .as_array()
        .unwrap_or_else(|| panic!("A2A error must carry ErrorInfo data: {error}"));
    assert_eq!(details.len(), 1, "{error}");
    assert_eq!(
        details[0]["@type"], "type.googleapis.com/google.rpc.ErrorInfo",
        "{error}"
    );
    assert_eq!(details[0]["reason"], reason, "{error}");
    assert_eq!(details[0]["domain"], "a2a-protocol.org", "{error}");
    assert!(
        !details[0].as_object().unwrap().contains_key("metadata"),
        "A2A ErrorInfo must not carry metadata: {error}"
    );
}

fn expect_require_version() -> bool {
    match std::env::var("A2M_A2A_EXPECT_REQUIRE").as_deref() {
        Ok("on") => true,
        Ok("off") | Err(_) => false,
        Ok(value) => panic!("A2M_A2A_EXPECT_REQUIRE must be 'on' or 'off', got {value}"),
    }
}

#[test]
fn rejects_unsupported_a2a_version() {
    let Some(gateway) = Gateway::from_env() else {
        return;
    };
    let (_, response) = gateway.post(&get_task("no-such-project"), Some("0.3"));
    let error = assert_error(&response, -32009, Some("Version not supported"));
    assert_a2a_error(error, "VERSION_NOT_SUPPORTED");
}

#[test]
fn supported_version_reports_unknown_task_with_error_info() {
    let Some(gateway) = Gateway::from_env() else {
        return;
    };
    let (_, response) = gateway.post(&get_task("no-such-project"), Some("1.0"));
    let error = assert_error(&response, -32001, None);
    assert_a2a_error(error, "TASK_NOT_FOUND");
}

#[test]
fn missing_version_obeys_gateway_mode() {
    let Some(gateway) = Gateway::from_env() else {
        return;
    };
    let (_, response) = gateway.post(&get_task("no-such-project"), None);
    if expect_require_version() {
        let error = assert_error(&response, -32009, Some("Version not supported"));
        assert_a2a_error(error, "VERSION_NOT_SUPPORTED");
    } else {
        let error = assert_error(&response, -32001, None);
        assert_a2a_error(error, "TASK_NOT_FOUND");
    }
}

#[test]
fn standard_json_rpc_errors_have_no_data() {
    let Some(gateway) = Gateway::from_env() else {
        return;
    };

    let (_, invalid_json) = gateway.post("{", Some("1.0"));
    let error = assert_error(&invalid_json, -32700, None);
    assert!(
        !error.as_object().unwrap().contains_key("data"),
        "parse error must not carry data: {invalid_json}"
    );

    let unknown_method = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "NoSuchMethod",
        "params": {}
    })
    .to_string();
    let (_, unknown_method_response) = gateway.post(&unknown_method, Some("1.0"));
    let error = assert_error(&unknown_method_response, -32601, None);
    assert!(
        !error.as_object().unwrap().contains_key("data"),
        "method-not-found error must not carry data: {unknown_method_response}"
    );
}

#[test]
fn unknown_tenants_have_identical_task_not_found_responses() {
    let Some(gateway) = Gateway::from_env() else {
        return;
    };
    let (first_body, first) = gateway.post(&get_task("unknown-tenant-one"), Some("1.0"));
    let (second_body, second) = gateway.post(&get_task("unknown-tenant-two"), Some("1.0"));

    assert_a2a_error(assert_error(&first, -32001, None), "TASK_NOT_FOUND");
    assert_a2a_error(assert_error(&second, -32001, None), "TASK_NOT_FOUND");
    assert_eq!(
        first_body, second_body,
        "unknown tenants must not be disclosed"
    );
}
