use std::{
    io,
    pin::pin,
    process::{ExitStatus, Stdio},
    time::Duration,
};

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
    time::timeout,
};

use super::{Tool, ToolError, output::CappedOutput};

// background processes can keep the pipes open after the shell exits
const DRAIN_TIMEOUT: Duration = Duration::from_millis(500);

const POWERSHELL_SCRIPT_VAR: &str = "HARNESS_SCRIPT";

// The script goes through an env var because `-Command` prints no error for
// an incomplete script.
const POWERSHELL_LAUNCHER: &str = "\
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); \
    $ProgressPreference = 'SilentlyContinue'; \
    . ([scriptblock]::Create($env:HARNESS_SCRIPT))";

#[derive(Debug, Clone, Copy)]
pub enum Interpreter {
    Bash,
    /// PowerShell 7+
    Pwsh,
    /// the 5.1 that ships with Windows
    WindowsPowerShell,
}

impl Interpreter {
    pub fn detect() -> Self {
        if !cfg!(windows) {
            Self::Bash
        } else if is_on_path("pwsh.exe") {
            Self::Pwsh
        } else {
            Self::WindowsPowerShell
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Pwsh => "PowerShell 7",
            Self::WindowsPowerShell => "Windows PowerShell 5.1",
        }
    }

    fn program(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Pwsh => "pwsh",
            Self::WindowsPowerShell => "powershell",
        }
    }

    fn command(self, script: &str) -> Command {
        let mut command = Command::new(self.program());
        match self {
            Self::Bash => command.args(["-c", script]),
            Self::Pwsh | Self::WindowsPowerShell => command
                .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
                .arg(POWERSHELL_LAUNCHER)
                .env(POWERSHELL_SCRIPT_VAR, with_exit_code(script)),
        };
        command
    }
}

pub struct Shell {
    pub interpreter: Interpreter,
    pub timeout: Duration,
    pub max_output_bytes: usize,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Input {
    /// The command to run
    command: String,
}

#[async_trait]
impl Tool for Shell {
    type Input = Input;

    fn name(&self) -> &'static str {
        match self.interpreter {
            Interpreter::Bash => "bash",
            Interpreter::Pwsh | Interpreter::WindowsPowerShell => "powershell",
        }
    }

    fn description(&self) -> String {
        let mut description = format!(
            "Run a command with {} in the working directory and return its output. Every call \
             starts a new shell, so variables and directory changes are not kept. Commands \
             cannot ask for input and are stopped after {} seconds.",
            self.interpreter.description(),
            self.timeout.as_secs(),
        );
        if matches!(self.interpreter, Interpreter::WindowsPowerShell) {
            description.push_str(" This version does not support && and ||.");
        }
        description
    }

    async fn run(&self, input: Input) -> Result<String, ToolError> {
        let mut output = CappedOutput::new(self.max_output_bytes);
        let result = timeout(self.timeout, self.execute(&input.command, &mut output)).await;

        let output = match output.into_text() {
            text if text.trim().is_empty() => "(no output)".to_owned(),
            text => text,
        };

        match result {
            Ok(Ok(status)) if status.success() => Ok(output),
            Ok(Ok(status)) => Err(ToolError::CommandFailed { status, output }),
            Ok(Err(source)) => Err(ToolError::Shell {
                program: self.interpreter.program(),
                source,
            }),
            Err(_) => Err(ToolError::CommandTimedOut {
                timeout: self.timeout,
                output,
            }),
        }
    }
}

impl Shell {
    /// Dropping the future (timeout, Ctrl+C) kills the whole process tree.
    async fn execute(&self, script: &str, output: &mut CappedOutput) -> io::Result<ExitStatus> {
        let mut command = self.interpreter.command(script);
        command
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        detach_from_terminal(&mut command);

        let mut child = command.spawn()?;
        let mut tree = ProcessTree { root: child.id() };
        let stdout = child.stdout.take().expect("stdout is piped");
        let stderr = child.stderr.take().expect("stderr is piped");

        let mut collecting = pin!(collect(stdout, stderr, output));
        let status = tokio::select! {
            result = &mut collecting => {
                result?;
                child.wait().await?
            }
            status = child.wait() => {
                if let Ok(result) = timeout(DRAIN_TIMEOUT, collecting).await {
                    result?;
                }
                status?
            }
        };

        tree.root = None;
        Ok(status)
    }
}

async fn collect(
    mut stdout: impl AsyncRead + Unpin,
    mut stderr: impl AsyncRead + Unpin,
    output: &mut CappedOutput,
) -> io::Result<()> {
    let mut stdout_buffer = vec![0; 8192];
    let mut stderr_buffer = vec![0; 8192];
    let mut stdout_open = true;
    let mut stderr_open = true;

    while stdout_open || stderr_open {
        tokio::select! {
            count = stdout.read(&mut stdout_buffer), if stdout_open => {
                let count = count?;
                output.push(&stdout_buffer[..count]);
                stdout_open = count > 0;
            }
            count = stderr.read(&mut stderr_buffer), if stderr_open => {
                let count = count?;
                output.push(&stderr_buffer[..count]);
                stderr_open = count > 0;
            }
        }
    }
    Ok(())
}

/// Kills `root` and its children on drop. `kill_on_drop` only gets the shell.
struct ProcessTree {
    root: Option<u32>,
}

impl Drop for ProcessTree {
    fn drop(&mut self) {
        let Some(pid) = self.root else { return };

        let mut command = if cfg!(windows) {
            let mut command = std::process::Command::new("taskkill");
            command.args(["/T", "/F", "/PID", &pid.to_string()]);
            command
        } else {
            // negative pid = process group
            let mut command = std::process::Command::new("kill");
            command.args(["-KILL", "--", &format!("-{pid}")]);
            command
        };

        let _ = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

// so Ctrl+C only reaches us and ProcessTree does the killing
#[cfg(windows)]
fn detach_from_terminal(command: &mut Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(unix)]
fn detach_from_terminal(command: &mut Command) {
    command.process_group(0);
}

/// PowerShell doesn't pass on the last command's exit code by itself.
fn with_exit_code(script: &str) -> String {
    format!(
        "{script}\n\
         if ($?) {{ exit 0 }} elseif ($LASTEXITCODE) {{ exit $LASTEXITCODE }} else {{ exit 1 }}"
    )
}

fn is_on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        // exists() fails on Microsoft Store links
        std::env::split_paths(&path).any(|dir| dir.join(program).symlink_metadata().is_ok())
    })
}
