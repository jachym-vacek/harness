use std::{
    io,
    path::{Path, PathBuf},
};

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Tool, ToolError};

pub struct Write;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Input {
    /// Path of the file, absolute or relative to the working directory
    path: PathBuf,
    /// The complete new content of the file
    content: String,
}

#[async_trait]
impl Tool for Write {
    type Input = Input;

    fn name(&self) -> &'static str {
        "write"
    }

    fn description(&self) -> String {
        "Create a file or replace its whole content. Missing parent directories are created. \
         Prefer the edit tool for changing part of an existing file."
            .to_owned()
    }

    async fn run(&self, Input { path, content }: Input) -> Result<String, ToolError> {
        write(&path, &content)
            .await
            .map_err(ToolError::file("write", &path))?;
        Ok(format!(
            "Wrote {} bytes to {}",
            content.len(),
            path.display()
        ))
    }
}

async fn write(path: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(path, content).await
}
