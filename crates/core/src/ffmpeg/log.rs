use std::io::{self, Read};
use std::thread::{self, JoinHandle};

const LIMIT: usize = 256 * 1024;

pub(super) fn trim(text: &mut String) {
    if text.len() > LIMIT {
        let start = text.ceil_char_boundary(text.len() - LIMIT * 3 / 4);
        text.drain(..start);
    }
}

pub(crate) fn drain_log(mut stderr: impl Read + Send + 'static) -> JoinHandle<io::Result<String>> {
    thread::spawn(move || {
        let mut tail = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = stderr.read(&mut buf)?;
            if n == 0 {
                break;
            }
            tail.extend_from_slice(&buf[..n]);
            if tail.len() > LIMIT {
                tail.drain(..tail.len() - LIMIT * 3 / 4);
            }
        }
        Ok(String::from_utf8_lossy(&tail).into_owned())
    })
}
