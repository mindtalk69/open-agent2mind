//! Incremental SSE framing. Metadata-only frames are returned too, including server retry hints.

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Event {
    pub id: Option<String>,
    pub event: Option<String>,
    pub data: String,
    pub retry: Option<u64>,
}

#[derive(Debug, Default)]
pub struct Parser {
    line: Vec<u8>,
    frame: Event,
    has_fields: bool,
}

impl Parser {
    /// Consume complete frames and retain incomplete lines and frames for the next chunk.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        for &byte in bytes {
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            if self.line.last() == Some(&b'\r') {
                self.line.pop();
            }
            if self.line.is_empty() {
                if self.has_fields {
                    let mut frame = std::mem::take(&mut self.frame);
                    // Each data line contributes one newline; SSE removes only the final one.
                    if frame.data.ends_with('\n') {
                        frame.data.pop();
                    }
                    events.push(frame);
                    self.has_fields = false;
                }
            } else {
                let line = String::from_utf8_lossy(&self.line);
                let (field, value) = line.split_once(':').unwrap_or((&line, ""));
                let value = value.strip_prefix(' ').unwrap_or(value);
                match field {
                    "data" => {
                        self.frame.data.push_str(value);
                        self.frame.data.push('\n');
                        self.has_fields = true;
                    }
                    "id" if !value.contains('\0') => {
                        self.frame.id = Some(value.into());
                        self.has_fields = true;
                    }
                    "event" => {
                        self.frame.event = Some(value.into());
                        self.has_fields = true;
                    }
                    "retry" if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) => {
                        if let Ok(retry) = value.parse() {
                            self.frame.retry = Some(retry);
                            self.has_fields = true;
                        }
                    }
                    _ => {}
                }
            }
            self.line.clear();
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crlf_and_multiple_frames() {
        let mut parser = Parser::default();
        assert_eq!(
            parser.push(b"id: 7\r\nevent: patch\r\ndata: {}\r\n\r\ndata: next\r\n\r\n"),
            vec![
                Event {
                    id: Some("7".into()),
                    event: Some("patch".into()),
                    data: "{}".into(),
                    retry: None,
                },
                Event {
                    data: "next".into(),
                    ..Event::default()
                },
            ]
        );
    }

    #[test]
    fn split_chunks_preserve_lines_and_utf8() {
        let frame = "id: 4\r\nevent: patch\r\ndata: café\r\n\r\n".as_bytes();
        for split in 0..=frame.len() {
            let mut parser = Parser::default();
            let mut events = parser.push(&frame[..split]);
            events.extend(parser.push(&frame[split..]));
            assert_eq!(events.len(), 1, "split {split}");
            assert_eq!(events[0].data, "café");
            assert_eq!(events[0].id.as_deref(), Some("4"));
        }
    }

    #[test]
    fn multiline_data_comments_and_optional_space() {
        let mut parser = Parser::default();
        assert_eq!(parser.push(b": keepalive\n\n"), vec![]);
        let events = parser.push(b": ignored\ndata: first\ndata:second\ndata:  third\ndata:\n\n");
        assert_eq!(events[0].data, "first\nsecond\n third\n");
    }

    #[test]
    fn retry_metadata_and_events_without_ids() {
        let mut parser = Parser::default();
        let events = parser.push(b"retry: 1500\n\nevent: heartbeat\ndata: {}\n\n");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].retry, Some(1500));
        assert_eq!(events[1].id, None);
        assert_eq!(events[1].event.as_deref(), Some("heartbeat"));
    }

    #[test]
    fn invalid_retry_and_null_id_are_ignored() {
        let mut parser = Parser::default();
        let events = parser.push(b"id: good\nid: bad\0id\nretry: -1\nretry: +2\nretry: 18446744073709551616\ndata: ok\n\n");
        assert_eq!(events[0].id.as_deref(), Some("good"));
        assert_eq!(events[0].retry, None);
    }

    #[test]
    fn incomplete_frame_is_retained_and_empty_id_is_exposed() {
        let mut parser = Parser::default();
        assert!(parser.push(b"id:\ndata: pending\n").is_empty());
        let events = parser.push(b"\n");
        assert_eq!(events[0].id.as_deref(), Some(""));
        assert_eq!(events[0].data, "pending");
    }

    #[test]
    fn real_patch_fixture_one_byte_at_a_time() {
        let fixture = include_str!("../../a2m-api/tests/fixtures/patch.json");
        let data =
            serde_json::to_string(&serde_json::from_str::<serde_json::Value>(fixture).unwrap())
                .unwrap();
        let frame = format!("id: 2\nevent: patch\ndata: {data}\n\n");
        let mut parser = Parser::default();
        let events: Vec<_> = frame
            .as_bytes()
            .iter()
            .flat_map(|byte| parser.push(&[*byte]))
            .collect();
        assert_eq!(events.len(), 1);
        let message: a2m_api::LiveMessage = serde_json::from_str(&events[0].data).unwrap();
        assert!(matches!(message, a2m_api::LiveMessage::Patch(_)));
        assert_eq!(message.seq(), 2);
    }
}
