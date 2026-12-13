use std::collections::VecDeque;

/// Keeps the first and last `limit / 2` bytes and drops the middle.
#[derive(Debug)]
pub struct CappedOutput {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    head_limit: usize,
    tail_limit: usize,
    omitted: usize,
}

impl CappedOutput {
    pub fn new(limit: usize) -> Self {
        let head_limit = limit / 2;
        Self {
            head: Vec::new(),
            tail: VecDeque::new(),
            head_limit,
            tail_limit: limit - head_limit,
            omitted: 0,
        }
    }

    pub fn push(&mut self, bytes: &[u8]) {
        let free = self.head_limit - self.head.len();
        let (head, tail) = bytes.split_at(free.min(bytes.len()));
        self.head.extend_from_slice(head);
        self.tail.extend(tail);

        let excess = self.tail.len().saturating_sub(self.tail_limit);
        self.tail.drain(..excess);
        self.omitted += excess;
    }

    pub fn into_text(self) -> String {
        let mut bytes = self.head;
        if self.omitted > 0 {
            let note = format!("\n[... {} bytes omitted ...]\n", self.omitted);
            bytes.extend_from_slice(note.as_bytes());
        }
        bytes.extend(self.tail);
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_the_middle() {
        let mut output = CappedOutput::new(4);
        output.push(b"abc");
        output.push(b"defg");
        assert_eq!(output.into_text(), "ab\n[... 3 bytes omitted ...]\nfg");
    }
}
