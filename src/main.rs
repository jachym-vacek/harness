mod agent;
mod cli;
mod config;
mod message;
mod provider;
mod repl;
mod tools;
mod ui;

use std::{pin::pin, process::ExitCode, time::Duration};

use anyhow::{Context, Result};
use clap::Parser;
use tokio_util::sync::CancellationToken;

use crate::{
    agent::{Agent, AgentError, AgentEvent},
    cli::Cli,
    config::Config,
    provider::openai::OpenAi,
    tools::{Interpreter, ToolRegistry},
    ui::Ui,
};

const EXIT_INTERRUPTED: u8 = 130; // 128 + SIGINT

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut ui = Ui::default();

    match run(cli, &mut ui).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            ui.error(&format!("{error:#}"));
            match error.downcast_ref() {
                Some(AgentError::Interrupted) => ExitCode::from(EXIT_INTERRUPTED),
                _ => ExitCode::FAILURE,
            }
        }
    }
}

async fn run(cli: Cli, ui: &mut Ui) -> Result<()> {
    load_dotenv()?;

    let mut config = Config::load(cli.config)?;
    if let Some(model) = cli.model {
        config.provider.model = model;
    }
    let model = config.provider.model.clone();
    let mut agent = build_agent(config)?;

    match cli.prompt {
        Some(prompt) => Ok(run_turn(&mut agent, ui, prompt).await?),
        None => repl::run(&mut agent, ui, &model).await,
    }
}

async fn run_turn(agent: &mut Agent, ui: &mut Ui, prompt: String) -> Result<(), AgentError> {
    let cancel = CancellationToken::new();
    let mut on_event = |event: AgentEvent<'_>| ui.handle(event);

    let result = {
        let mut turn = pin!(agent.run(prompt, &cancel, &mut on_event));
        tokio::select! {
            result = &mut turn => result,
            _ = tokio::signal::ctrl_c() => {
                cancel.cancel();
                // keep polling so the agent can fill in missing tool results
                turn.await
            }
        }
    };

    ui.finish_line();
    result
}

fn build_agent(config: Config) -> Result<Agent> {
    let api_key = config.provider.api_key()?;
    let provider = OpenAi::new(
        &config.provider.base_url,
        api_key,
        config.provider.model,
        config.provider.reasoning_effort,
    )
    .context("could not set up the HTTP client")?;

    let interpreter = Interpreter::detect();
    let tools = ToolRegistry::new(
        interpreter,
        Duration::from_secs(config.tools.shell_timeout_secs.get()),
        config.tools.max_output_bytes,
    );

    let working_dir =
        std::env::current_dir().context("could not determine the working directory")?;
    let system_prompt = format!(
        "{}\n\nOperating system: {}\nShell: {}\nWorking directory: {}",
        config.agent.system_prompt,
        std::env::consts::OS,
        interpreter.description(),
        working_dir.display(),
    );

    Ok(Agent::new(
        Box::new(provider),
        tools,
        system_prompt,
        config.agent.max_steps,
    ))
}

fn load_dotenv() -> Result<()> {
    match dotenvy::dotenv() {
        Err(error) if !error.not_found() => Err(error).context("could not load .env"),
        _ => Ok(()),
    }
}
