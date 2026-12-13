use anyhow::{Context, Result};
use rustyline::{DefaultEditor, error::ReadlineError};

use crate::{
    agent::{Agent, AgentError},
    provider::ProviderError,
    run_turn,
    ui::Ui,
};

const PROMPT: &str = "> ";

const HELP: &str = "\
/help   show this help
/clear  forget the conversation
/exit   quit (or Ctrl+D)

Ctrl+C interrupts a running turn.";

pub async fn run(agent: &mut Agent, ui: &mut Ui, model: &str) -> Result<()> {
    let mut editor = DefaultEditor::new().context("could not set up the prompt")?;
    ui.info(&format!("harness · {model} · /help for commands"));

    loop {
        let line = match tokio::task::block_in_place(|| editor.readline(PROMPT)) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => {
                ui.info("use /exit or Ctrl+D to quit");
                continue;
            }
            Err(ReadlineError::Eof) => return Ok(()),
            Err(error) => return Err(error).context("could not read input"),
        };

        let input = line.trim();
        if input.is_empty() {
            continue;
        }
        let _ = editor.add_history_entry(input);

        match input {
            "/help" => ui.info(HELP),
            "/clear" => {
                agent.clear();
                ui.info("conversation cleared");
            }
            "/exit" => return Ok(()),
            _ => {
                if let Err(error) = run_turn(agent, ui, input.to_owned()).await {
                    report(ui, error);
                }
            }
        }
    }
}

fn report(ui: &mut Ui, error: AgentError) {
    let hint = match &error {
        AgentError::Interrupted => return ui.warning("interrupted"),
        AgentError::StepLimit(_) => Some("send another message to let it continue"),
        AgentError::Provider(ProviderError::ContextLength(_)) => {
            Some("use /clear to start a new conversation")
        }
        AgentError::Provider(_) => None,
    };

    ui.error(&format!("{:#}", anyhow::Error::from(error)));
    if let Some(hint) = hint {
        ui.info(hint);
    }
}
