use std::{
    fs,
    num::{NonZeroU32, NonZeroU64, NonZeroUsize},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

const PROJECT_FILE: &str = "harness.toml";

const MINIMAL_CONFIG: &str = r#"[provider]
base_url = "http://localhost:11434/v1"
model = "your-model""#;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub provider: ProviderConfig,
    #[serde(default)]
    pub agent: AgentConfig,
    #[serde(default)]
    pub tools: ToolsConfig,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderConfig {
    pub base_url: String,
    pub model: String,
    pub api_key_env: Option<String>,
    pub reasoning_effort: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentConfig {
    pub max_steps: NonZeroU32,
    pub system_prompt: String,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            max_steps: NonZeroU32::new(50).expect("not zero"),
            system_prompt: "You are a coding agent working in the user's terminal. Use your \
                            tools to inspect and change files and to run commands instead of \
                            guessing. Read a file before you edit it, check your work when you \
                            can, and keep replies short."
                .to_owned(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToolsConfig {
    pub shell_timeout_secs: NonZeroU64,
    pub max_output_bytes: NonZeroUsize,
}

impl Default for ToolsConfig {
    fn default() -> Self {
        Self {
            shell_timeout_secs: NonZeroU64::new(120).expect("not zero"),
            max_output_bytes: NonZeroUsize::new(32 * 1024).expect("not zero"),
        }
    }
}

impl Config {
    pub fn load(path: Option<PathBuf>) -> Result<Self> {
        let path = match path {
            Some(path) => path,
            None => find()?,
        };
        Self::from_file(&path)
            .with_context(|| format!("could not load config file {}", path.display()))
    }

    fn from_file(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)?;
        let config: Self = toml::from_str(&text)?;

        let url = reqwest::Url::parse(&config.provider.base_url)
            .context("provider.base_url is not a valid URL")?;
        if !matches!(url.scheme(), "http" | "https") {
            bail!("provider.base_url must start with http:// or https://");
        }
        Ok(config)
    }
}

impl ProviderConfig {
    pub fn api_key(&self) -> Result<Option<String>> {
        self.api_key_env
            .as_ref()
            .map(|name| {
                std::env::var(name).with_context(|| {
                    format!("could not read the API key from ${name} (provider.api_key_env)")
                })
            })
            .transpose()
    }
}

fn find() -> Result<PathBuf> {
    let project = PathBuf::from(PROJECT_FILE);
    let user = dirs::config_dir().map(|dir| dir.join("harness").join("config.toml"));

    let candidates: Vec<PathBuf> = [Some(project), user].into_iter().flatten().collect();
    if let Some(found) = candidates.iter().find(|path| path.is_file()) {
        return Ok(found.clone());
    }

    let searched: Vec<_> = candidates
        .iter()
        .map(|path| format!("  {}", path.display()))
        .collect();
    bail!(
        "no config file found. Create one of these:\n{}\n\nwith at least:\n\n{MINIMAL_CONFIG}",
        searched.join("\n")
    );
}
