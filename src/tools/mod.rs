mod edit;
mod output;
mod read;
mod shell;
mod write;

use std::{
    io,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    process::ExitStatus,
    time::Duration,
};

use async_trait::async_trait;
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use thiserror::Error;

pub use shell::Interpreter;

use crate::message::ToolCall;

/// Doc comments on `Input` fields end up in the JSON schema the model sees.
#[async_trait]
trait Tool: Send + Sync {
    type Input: DeserializeOwned + JsonSchema + Send;

    fn name(&self) -> &'static str;
    fn description(&self) -> String;
    async fn run(&self, input: Self::Input) -> Result<String, ToolError>;
}

/// `Tool` has an associated type, so it can't go in a `Vec<Box<dyn _>>` directly.
#[async_trait]
trait DynTool: Send + Sync {
    fn definition(&self) -> ToolDefinition;
    async fn call(&self, arguments: &str) -> Result<String, ToolError>;
}

#[async_trait]
impl<T: Tool> DynTool for T {
    fn definition(&self) -> ToolDefinition {
        let mut parameters = SchemaSettings::draft2020_12()
            .with(|settings| {
                settings.meta_schema = None;
                settings.inline_subschemas = true;
            })
            .into_generator()
            .into_root_schema_for::<T::Input>();
        parameters.remove("title");

        ToolDefinition {
            name: self.name(),
            description: self.description(),
            parameters: parameters.to_value(),
        }
    }

    async fn call(&self, arguments: &str) -> Result<String, ToolError> {
        let input = serde_json::from_str(arguments).map_err(ToolError::InvalidArguments)?;
        self.run(input).await
    }
}

#[derive(Debug, Serialize)]
pub struct ToolDefinition {
    pub name: &'static str,
    pub description: String,
    pub parameters: Value,
}

/// These messages are sent to the model as the tool result.
#[derive(Debug, Error)]
pub enum ToolError {
    #[error("there is no tool named `{name}`; available tools: {available}")]
    Unknown { name: String, available: String },

    #[error("invalid arguments: {0}")]
    InvalidArguments(serde_json::Error),

    #[error("could not {action} {}: {source}", path.display())]
    File {
        action: &'static str,
        path: PathBuf,
        source: io::Error,
    },

    #[error("{0}")]
    Edit(String),

    #[error("could not run {program}: {source}")]
    Shell {
        program: &'static str,
        source: io::Error,
    },

    #[error("command failed ({status})\n{output}")]
    CommandFailed { status: ExitStatus, output: String },

    #[error("command was stopped after {} seconds\n{output}", timeout.as_secs())]
    CommandTimedOut { timeout: Duration, output: String },
}

impl ToolError {
    fn file(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |source| Self::File {
            action,
            path: path.to_owned(),
            source,
        }
    }
}

pub struct ToolRegistry {
    tools: Vec<Box<dyn DynTool>>,
    /// same order as `tools`
    definitions: Vec<ToolDefinition>,
}

impl ToolRegistry {
    pub fn new(
        interpreter: Interpreter,
        shell_timeout: Duration,
        max_output_bytes: NonZeroUsize,
    ) -> Self {
        let max_output_bytes = max_output_bytes.get();
        let tools: Vec<Box<dyn DynTool>> = vec![
            Box::new(read::Read { max_output_bytes }),
            Box::new(write::Write),
            Box::new(edit::Edit),
            Box::new(shell::Shell {
                interpreter,
                timeout: shell_timeout,
                max_output_bytes,
            }),
        ];
        let definitions = tools.iter().map(|tool| tool.definition()).collect();

        Self { tools, definitions }
    }

    pub fn definitions(&self) -> &[ToolDefinition] {
        &self.definitions
    }

    pub async fn call(&self, call: &ToolCall) -> Result<String, ToolError> {
        let position = self
            .definitions
            .iter()
            .position(|definition| definition.name == call.name)
            .ok_or_else(|| self.unknown_tool(&call.name))?;

        self.tools[position].call(&call.arguments).await
    }

    fn unknown_tool(&self, name: &str) -> ToolError {
        let available: Vec<_> = self.definitions.iter().map(|tool| tool.name).collect();
        ToolError::Unknown {
            name: name.to_owned(),
            available: available.join(", "),
        }
    }
}
