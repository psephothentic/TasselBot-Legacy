use super::{Error, bad_response};

const MAX_STREAM: usize = 4 * 1024 * 1024;
const MAX_EVENT: usize = 256 * 1024;

#[derive(Default)]
pub(super) struct Sse {
    line: Vec<u8>,
    data: String,
    bytes: usize,
}

impl Sse {
    pub fn push(
        &mut self,
        chunk: &[u8],
        mut event: impl FnMut(&str) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.bytes = self.bytes.saturating_add(chunk.len());
        if self.bytes > MAX_STREAM {
            return Err(bad_response("stream byte limit exceeded"));
        }
        for part in chunk.split_inclusive(|&byte| byte == b'\n') {
            if self.line.len() + part.len() > MAX_EVENT {
                return Err(bad_response("SSE line too large"));
            }
            self.line.extend_from_slice(part);
            if !part.ends_with(b"\n") {
                continue;
            }
            let line = std::str::from_utf8(&self.line)
                .map_err(|_| bad_response("invalid UTF-8 in SSE"))?
                .trim_end_matches(['\r', '\n']);
            if line.is_empty() && !self.data.is_empty() {
                self.data.pop();
                event(&self.data)?;
                self.data.clear();
            }
            if let Some(field) = line.strip_prefix("data:") {
                let field = field.strip_prefix(' ').unwrap_or(field);
                if self.data.len() + field.len() + 1 > MAX_EVENT {
                    return Err(bad_response("SSE event too large"));
                }
                self.data.push_str(field);
                self.data.push('\n');
            }
            self.line.clear();
        }
        Ok(())
    }
}
