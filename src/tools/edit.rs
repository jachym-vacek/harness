use std::path::PathBuf;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Tool, ToolError};

pub struct Edit;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Input {
    /// Path of the file, absolute or relative to the working directory
    path: PathBuf,
    /// Exact text to replace, including whitespace, without line numbers
    old_text: String,
    /// Text to put in its place
    new_text: String,
    /// Replace every occurrence instead of requiring exactly one
    #[serde(default)]
    replace_all: bool,
}

#[async_trait]
impl Tool for Edit {
    type Input = Input;

    fn name(&self) -> &'static str {
        "edit"
    }

    fn description(&self) -> String {
        "Replace an exact piece of text in a file. Fails if the text is missing, or if it occurs \
         more than once and replace_all is not set. Include surrounding lines to make it unique."
            .to_owned()
    }

    async fn run(&self, input: Input) -> Result<String, ToolError> {
        let path = &input.path;
        let content = tokio::fs::read_to_string(path)
            .await
            .map_err(ToolError::file("read", path))?;
        let (updated, count) = replace(
            &content,
            &input.old_text,
            &input.new_text,
            input.replace_all,
        )
        .map_err(ToolError::Edit)?;
        tokio::fs::write(path, updated)
            .await
            .map_err(ToolError::file("write", path))?;

        Ok(format!(
            "Replaced {count} occurrence(s) in {}",
            path.display()
        ))
    }
}

fn replace(
    content: &str,
    old: &str,
    new: &str,
    replace_all: bool,
) -> Result<(String, usize), String> {
    if old.is_empty() {
        return Err("old_text is empty; use the write tool to create a file".to_owned());
    }
    if old == new {
        return Err("old_text and new_text are identical".to_owned());
    }

    // models send \n even when the file uses \r\n
    let (old, new) = if content.contains("\r\n") {
        (to_crlf(old), to_crlf(new))
    } else {
        (old.to_owned(), new.to_owned())
    };

    match content.matches(&old).count() {
        0 => Err("old_text was not found; read the file and copy the text exactly".to_owned()),
        count if count > 1 && !replace_all => Err(format!(
            "old_text occurs {count} times; add surrounding lines to make it unique, or set \
             replace_all"
        )),
        count => Ok((content.replace(&old, &new), count)),
    }
}

fn to_crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_crlf() {
        let (updated, _) = replace("a\r\nb\r\n", "a\nb", "x\ny", false).unwrap();
        assert_eq!(updated, "x\r\ny\r\n");
    }

    #[test]
    fn ambiguous_match_needs_replace_all() {
        assert!(replace("a a", "a", "b", false).is_err());
        assert_eq!(replace("a a", "a", "b", true).unwrap().0, "b b");
    }
}
