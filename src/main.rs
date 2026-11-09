mod openai;

use std::io::{self, prelude::*};

use anyhow::Result;
use schemars::{JsonSchema, generate::SchemaSettings};
use serde::{Deserialize, Serialize};

use openai::{MessageParam, OpenAI};
use serde_json::{Value, json};

use crate::openai::{SystemMessageParam, ToolMessageParam, UserMessageParam};

trait Tool {
    type Input: serde::de::DeserializeOwned + schemars::JsonSchema;
    type Oputput: serde::Serialize;

    fn name(&self) -> &str;
    fn run(&self, input: Self::Input) -> Self::Oputput;
}

trait DynTool {
    fn name(&self) -> &str;
    fn definition(&self) -> Value;
    fn call(&self, args: &str) -> Result<String>;
}

impl<T: Tool> DynTool for T {
    fn name(&self) -> &str {
        self.name()
    }

    fn definition(&self) -> Value {
        let settings = SchemaSettings::draft2020_12().with(|s| {
            s.meta_schema = None;
            s.inline_subschemas = true;
        });

        let mut parameters = settings
            .into_generator()
            .into_root_schema_for::<<T as Tool>::Input>();

        parameters.remove("title");

        let description = parameters.remove("description");

        json!({
            "type": "function",
            "function": {
                "name": self.name(),
                "description": description,
                "parameters": parameters
            }
        })
    }

    fn call(&self, args: &str) -> Result<String> {
        let input = serde_json::from_str(args)?;
        let output = serde_json::to_string(&self.run(input))?;

        Ok(output)
    }
}

struct AddTool;

/// Adds two numbers together
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
struct AddInSchema {
    /// Number A
    a: f64,
    /// Number B
    b: f64,
}

#[derive(Debug, Deserialize, Serialize)]
struct AddOutSchema {
    output: f64,
}

impl Tool for AddTool {
    type Input = AddInSchema;
    type Oputput = AddOutSchema;

    fn name(&self) -> &str {
        "add_numbers"
    }

    fn run(&self, input: Self::Input) -> Self::Oputput {
        let output = input.a + input.b;
        AddOutSchema { output }
    }
}

struct Chat {
    client: OpenAI,
    model: String,
    reasoning_effort: String,
    messages: Vec<MessageParam>,
    tools: Value,
}

impl Chat {
    fn new(client: OpenAI, model: &str, reasoning_effort: &str, system: &str) -> Self {
        Self {
            client,
            model: model.to_owned(),
            reasoning_effort: reasoning_effort.to_owned(),
            messages: vec![
                SystemMessageParam {
                    content: system.to_owned(),
                }
                .into(),
            ],
            tools: json!([
                {
                    "type": "function",
                    "function": {
                        "name": "add_numbers",
                        "description": "Add two numbers together",
                        "parameters": {
                            "type": "object",
                            "properties": {
                                "a": {
                                    "type": "number",
                                    "description": "Number A",
                                },
                                "b": {
                                    "type": "number",
                                    "description": "Number B",
                                },
                            },
                            "required": ["a", "b"],
                        }
                    }
                }
            ]),
        }
    }

    async fn send_msg(&mut self, content: &str) -> Result<()> {
        self.messages.push(
            UserMessageParam {
                content: content.to_owned(),
            }
            .into(),
        );

        let tools: Vec<Box<dyn DynTool>> = vec![Box::new(AddTool)];

        let mut done = false;

        while !done {
            let res_msg = self
                .client
                .completion(
                    &self.model,
                    &self.messages,
                    &self.reasoning_effort,
                    &self.tools,
                )
                .await?;
            let tool_calls = res_msg.tool_calls.clone();
            self.messages.push(res_msg.into());

            if let Some(tool_calls) = tool_calls {
                for tool_call in tool_calls {
                    dbg!(&tool_call);
                    let output = tools[0].call(&tool_call.function.arguments)?;
                    dbg!(&output);
                    self.messages.push(
                        ToolMessageParam {
                            content: output,
                            tool_call_id: Some(tool_call.id.clone()),
                        }
                        .into(),
                    );
                }
            } else {
                done = true;
            }
        }

        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv::dotenv().ok();

    let x = AddTool;
    dbg!(x.definition());

    let client = OpenAI::new("http://localhost:11434/v1/chat/completions", None);
    let model = "hf.co/LiquidAI/LFM3-1.7B-GGUF:LFM3-1.7B-Q4_K_M.gguf";
    let mut chat = Chat::new(client, model, "none", "You are a helpful AI assistant.");

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    loop {
        print!("user > ");
        stdout.flush()?;
        let mut buf = String::new();
        stdin.read_line(&mut buf)?;
        if buf.trim().is_empty() {
            continue;
        }
        chat.send_msg(&buf).await?;
        if let MessageParam::Assistant(x) = chat.messages.last().unwrap() {
            println!("ai > {}", x.content.as_ref().unwrap());
        }
    }

    // Ok(())
}
