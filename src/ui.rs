//! Replies go to stdout, everything else to stderr, so `harness -p` can be piped.

use std::io::Write;

use owo_colors::OwoColorize;
use serde_json::Value;

use crate::{agent::AgentEvent, message::ToolCall, provider::StreamEvent};

const MAX_LINE_CHARS: usize = 100;

#[derive(Debug, Default)]
pub struct Ui {
    /// cursor is after reply text with no newline yet
    mid_line: bool,
}

impl Ui {
    pub fn handle(&mut self, event: AgentEvent<'_>) {
        match event {
            AgentEvent::Stream(StreamEvent::Text(text)) => self.reply_text(text),
            AgentEvent::Stream(StreamEvent::Retrying { error, delay }) => {
                self.warning(&format!("{error}; retrying in {}s", delay.as_secs()));
            }
            AgentEvent::ToolStarted(call) => {
                let summary = one_line(&summarize(call));
                self.status(&format!("{} {summary}", call.name.cyan()));
            }
            AgentEvent::ToolFailed(error) => {
                self.status(&format!("  {}", one_line(&error.to_string()).red()));
            }
            AgentEvent::ReplyTruncated => {
                self.warning("the reply was cut off by the model's output limit");
            }
        }
    }

    pub fn info(&mut self, text: &str) {
        self.status(&text.dimmed().to_string());
    }

    pub fn warning(&mut self, text: &str) {
        self.status(&text.yellow().to_string());
    }

    pub fn error(&mut self, text: &str) {
        self.status(&format!("{} {text}", "error:".red().bold()));
    }

    pub fn finish_line(&mut self) {
        if std::mem::take(&mut self.mid_line) {
            print(anstream::stdout(), "\n");
        }
    }

    fn reply_text(&mut self, text: &str) {
        print(anstream::stdout(), text);
        self.mid_line = !text.ends_with('\n');
    }

    fn status(&mut self, line: &str) {
        self.finish_line();
        print(anstream::stderr(), &format!("{line}\n"));
    }
}

// print! panics on a closed pipe (harness -p ... | head)
fn print(mut stream: impl Write, text: &str) {
    let _ = stream.write_all(text.as_bytes());
    let _ = stream.flush();
}

fn summarize(call: &ToolCall) -> String {
    serde_json::from_str::<Value>(&call.arguments)
        .ok()
        .and_then(|arguments| {
            ["path", "command"]
                .iter()
                .find_map(|key| arguments.get(key)?.as_str().map(str::to_owned))
        })
        .unwrap_or_else(|| call.arguments.clone())
}

fn one_line(text: &str) -> String {
    let mut lines = text.trim().lines();
    let first = lines.next().unwrap_or_default();

    let mut short: String = first.chars().take(MAX_LINE_CHARS).collect();
    if short.len() < first.len() || lines.next().is_some() {
        short.push('…');
    }
    short
}
