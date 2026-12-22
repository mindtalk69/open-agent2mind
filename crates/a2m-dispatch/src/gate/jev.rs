//! Stage 3: the JEV model call, ported from `reference/gate-push.sh`.

use std::time::Duration;

/// Ask the JEV endpoint and return the raw response body. Any transport
/// failure, timeout, or non-2xx status maps to `api_error` (like
/// `curl --fail-with-body`); the caller parses the body and maps an
/// unparsable body to `bad_response`. The reason never contains the key.
pub fn ask(url: &str, key: &str, payload: &serde_json::Value) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| "api_error".to_owned())?;
    let response = client
        .post(url)
        .header("Authorization", format!("Bearer {key}"))
        .json(payload)
        .send()
        .map_err(|_| "api_error".to_owned())?;
    if !response.status().is_success() {
        return Err("api_error".to_owned());
    }
    response.text().map_err(|_| "api_error".to_owned())
}
