use std::{
    io,
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::{
    fs::File,
    io::{AsyncBufReadExt, BufReader},
};

use super::{Tool, ToolError, output::CappedOutput};

pub struct Read {
    pub max_output_bytes: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Input {
    /// Path of the file, absolute or relative to the working directory
    path: PathBuf,
    /// Line number to start from, counting from 1. Defaults to the first line
    offset: Option<NonZeroUsize>,
    /// Maximum number of lines to return. Defaults to the whole file
    limit: Option<NonZeroUsize>,
}

#[async_trait]
impl Tool for Read {
    type Input = Input;

    fn name(&self) -> &'static str {
        "read"
    }

    fn description(&self) -> String {
        "Read a text file. Each line is prefixed with its number, a colon and a space, which \
         are not part of the file. The middle of long output is left out; use offset and limit to read it."
            .to_owned()
    }

    async fn run(&self, input: Input) -> Result<String, ToolError> {
        let first = input.offset.map_or(1, NonZeroUsize::get);
        let limit = input.limit.map_or(usize::MAX, NonZeroUsize::get);

        self.read_lines(&input.path, first, limit)
            .await
            .map_err(ToolError::file("read", &input.path))
    }
}

impl Read {
    async fn read_lines(&self, path: &Path, first: usize, limit: usize) -> io::Result<String> {
        // opening a directory on Windows fails with "access denied"
        if tokio::fs::metadata(path).await?.is_dir() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        let mut lines = BufReader::new(File::open(path).await?).lines();
        let mut output = CappedOutput::new(self.max_output_bytes);
        let mut number = 0;
        let mut returned = 0;

        while returned < limit
            && let Some(line) = lines.next_line().await?
        {
            number += 1;
            if number >= first {
                output.push(format!("{number}: {line}\n").as_bytes());
                returned += 1;
            }
        }

        Ok(match (returned, number) {
            (0, 0) => "(the file is empty)".to_owned(),
            (0, total) => format!("(the file has only {total} lines)"),
            _ => output.into_text(),
        })
    }
}
