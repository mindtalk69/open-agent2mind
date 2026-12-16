/// Incremental UTF-8 decoder for one output stream. Use separate instances for
/// stdout and stderr. Legacy Windows code pages are not decoded.
///
/// Call `decode` for each chunk, then `finish` at EOF to emit any incomplete
/// UTF-8 sequence as U+FFFD and flush a final standalone carriage return.
#[derive(Debug, Default)]
pub struct OutputDecoder {
    pending: Vec<u8>,
    started: bool,
    carriage_return: bool,
}

impl OutputDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn decode(&mut self, chunk: &[u8]) -> String {
        self.pending.extend_from_slice(chunk);
        self.drain(false)
    }

    /// Flush at EOF. The decoder can subsequently be reused as a new stream.
    pub fn finish(&mut self) -> String {
        let output = self.drain(true);
        *self = Self::default();
        output
    }

    fn drain(&mut self, eof: bool) -> String {
        let mut text = String::new();
        let mut used = 0;
        while used < self.pending.len() {
            match std::str::from_utf8(&self.pending[used..]) {
                Ok(valid) => {
                    text.push_str(valid);
                    used = self.pending.len();
                }
                Err(error) => {
                    let end = used + error.valid_up_to();
                    // The UTF-8 validator guarantees this prefix is valid.
                    text.push_str(std::str::from_utf8(&self.pending[used..end]).unwrap());
                    used = end;
                    match error.error_len() {
                        Some(len) => {
                            text.push('\u{fffd}');
                            used += len;
                        }
                        None if eof => {
                            text.push('\u{fffd}');
                            used = self.pending.len();
                        }
                        None => break,
                    }
                }
            }
        }
        self.pending.drain(..used);
        let mut output = String::new();
        for ch in text.chars() {
            if !self.started {
                self.started = true;
                if ch == '\u{feff}' {
                    continue;
                }
            }
            if self.carriage_return {
                self.carriage_return = false;
                if ch == '\n' {
                    output.push('\n');
                    continue;
                }
                output.push('\r');
            }
            if ch == '\r' {
                self.carriage_return = true;
            } else {
                output.push(ch);
            }
        }
        if eof && self.carriage_return {
            self.carriage_return = false;
            output.push('\r');
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_crlf_utf8_and_errors_survive_every_chunk_boundary() {
        let input = b"\xef\xbb\xbfhello\r\n\xe2\x82\xac\rX\xff\xc3\x28\r\n\xef\xbb\xbf\xf0\x9f";
        let expected = "hello\n€\rX�\u{fffd}(\n\u{feff}�";
        for split in 0..=input.len() {
            let mut decoder = OutputDecoder::new();
            let mut actual = decoder.decode(&input[..split]);
            actual.push_str(&decoder.decode(&[]));
            actual.push_str(&decoder.decode(&input[split..]));
            actual.push_str(&decoder.finish());
            assert_eq!(actual, expected, "split at {split}");
        }
        let mut decoder = OutputDecoder::new();
        let mut actual = String::new();
        for byte in input {
            actual.push_str(&decoder.decode(&[*byte]));
        }
        actual.push_str(&decoder.finish());
        assert_eq!(actual, expected);
    }

    #[test]
    fn standalone_cr_and_incomplete_sequences_flush_at_eof() {
        let mut decoder = OutputDecoder::default();
        assert_eq!(decoder.decode(b"a\r"), "a");
        assert_eq!(decoder.finish(), "\r");
        assert_eq!(decoder.decode(b"\xef\xbb"), "");
        assert_eq!(decoder.finish(), "�");
        assert_eq!(decoder.finish(), "");
    }
}
