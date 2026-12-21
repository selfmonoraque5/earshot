//! Earshot's own log: what the voice connection did, for `earshot.log` in the mod's data folder
//! (issue #4). The launcher keeps no stderr, and a mod's copy of the `log` crate doesn't reach
//! the game's `latest.log`. Any thread adds lines; the game thread writes the file now and then.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// The newest lines kept.
const LINES: usize = 1000;
/// A line's longest text, in characters: some of it comes from servers.
const LINE_CHARS: usize = 500;

/// Adds a line to Earshot's log, like `eprintln!`.
#[macro_export]
macro_rules! note {
    ($($arg:tt)*) => { $crate::logfile::add(format!($($arg)*)) };
}

struct Line {
    /// Milliseconds since the Unix epoch.
    at: u64,
    text: String,
    /// How often it came in a row.
    times: u32,
}

struct Log {
    lines: VecDeque<Line>,
    /// Something came since the last [`Log::take`].
    changed: bool,
}

static LOG: Mutex<Log> = Mutex::new(Log::new());

impl Log {
    const fn new() -> Self {
        Self { lines: VecDeque::new(), changed: false }
    }

    fn add(&mut self, at: u64, text: String) {
        self.changed = true;
        // One line each, whatever a server put in it.
        let text: String = text.chars().take(LINE_CHARS).map(|c| if c.is_control() { ' ' } else { c }).collect();
        if let Some(last) = self.lines.back_mut().filter(|l| l.text == text) {
            last.times += 1;
            return;
        }
        if self.lines.len() == LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(Line { at, text, times: 1 });
    }

    fn take(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        let mut out = format!("Earshot {} (times are UTC)\n", env!("CARGO_PKG_VERSION"));
        for l in &self.lines {
            out += &format!("{} {}", stamp(l.at), l.text);
            if l.times > 1 {
                out += &format!(" ({} times)", l.times);
            }
            out.push('\n');
        }
        Some(out)
    }
}

/// The time of day, UTC, to the millisecond.
fn stamp(at: u64) -> String {
    let (s, ms) = (at / 1000 % 86_400, at % 1000);
    format!("{:02}:{:02}:{:02}.{ms:03}", s / 3600, s / 60 % 60, s % 60)
}

/// Adds a line, now ([`note!`](crate::note) formats it).
pub fn add(text: String) {
    eprintln!("[earshot] {text}");
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    LOG.lock().unwrap_or_else(PoisonError::into_inner).add(at, text);
}

/// The whole file's text, if a line came since the last call.
pub fn take() -> Option<String> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner).take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_stamped_and_repeats_counted() {
        let mut log = Log::new();
        assert!(log.take().is_none(), "nothing to write");
        log.add(((20 * 60 + 45) * 60 + 40) * 1000 + 567, "voice connected".into());
        log.add(0, "sending voice: x".into());
        log.add(1, "sending voice: x".into());
        let text = log.take().unwrap();
        let lines: Vec<&str> = text.lines().skip(1).collect();
        assert_eq!(lines, ["20:45:40.567 voice connected", "00:00:00.000 sending voice: x (2 times)"]);
        assert!(log.take().is_none(), "nothing new");
    }

    #[test]
    fn the_log_stays_small_and_a_line_stays_one_line() {
        let mut log = Log::new();
        for i in 0..LINES + 5 {
            log.add(0, i.to_string());
        }
        assert_eq!(log.lines.len(), LINES);
        assert_eq!(log.lines[0].text, "5");
        log.add(0, format!("a\nb{}", "x".repeat(LINE_CHARS)));
        let last = &log.lines.back().unwrap().text;
        assert!(last.starts_with("a b") && last.chars().count() == LINE_CHARS);
    }
}
