//! Splits a byte stream into lines of bounded length.

#[cfg(test)]
mod tests;

pub const MAX_LINE_BYTES: usize = 16 * 1024;
const CUT_MARK: &str = "…";

#[derive(Default)]
pub struct LineSplitter {
    pending: Vec<u8>,
    is_cut: bool,
}

impl LineSplitter {
    /// Returns the lines completed by `chunk` and keeps the unfinished rest.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<Vec<u8>> {
        let mut lines = Vec::new();
        for piece in chunk.split_inclusive(|byte| *byte == b'\n') {
            match piece.strip_suffix(b"\n") {
                Some(end_of_line) => {
                    self.append(end_of_line);
                    lines.push(self.take_line());
                }
                None => self.append(piece),
            }
        }
        lines
    }

    /// Returns the last line when the stream ends without a line break.
    pub fn finish(&mut self) -> Option<Vec<u8>> {
        (!self.pending.is_empty()).then(|| self.take_line())
    }

    fn append(&mut self, mut bytes: &[u8]) {
        if self.pending.is_empty() {
            // A writer that keeps its position after a truncation leaves a gap of NUL bytes.
            let gap = bytes.iter().take_while(|byte| **byte == 0).count();
            bytes = &bytes[gap..];
        }
        let kept = bytes.len().min(MAX_LINE_BYTES - self.pending.len());
        self.pending.extend_from_slice(&bytes[..kept]);
        self.is_cut |= kept < bytes.len();
    }

    fn take_line(&mut self) -> Vec<u8> {
        let mut line = std::mem::take(&mut self.pending);
        if std::mem::take(&mut self.is_cut) {
            line.extend_from_slice(CUT_MARK.as_bytes());
        } else if line.last() == Some(&b'\r') {
            line.pop();
        }
        line
    }
}
