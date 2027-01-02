use thiserror::Error;

#[derive(Error, Debug)]
pub enum RulesifyError {
    #[error("Registry fetch failed: {0}")]
    RegistryFetch(String),

    #[error("Skill not found: {0}")]
    SkillNotFound(String),

    #[error("Workflow not found: {0}. Run `rulesify workflow list` to see available workflows")]
    WorkflowNotFound(String),

    #[error("No skills match the current filters")]
    NoMatchingSkills,

    #[error("Project scan failed: {0}")]
    ScanFailed(String),

    #[error("Config file error: {0}")]
    ConfigError(String),

    #[error("Config not found. Run `rulesify` first to select your AI tools")]
    ConfigNotFound,

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("TOML parse error: {0}")]
    TomlError(#[from] toml::de::Error),

    #[error("HTTP error: {0}")]
    HttpError(#[from] reqwest::Error),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("GitHub API error: {0}")]
    GitHubApi(String),

    #[error("Skill parse error: {0}")]
    SkillParse(String),

    #[error("Missing dependency '{dependency}' required for skill '{skill}'. Install {dependency} first.")]
    DependencyMissing { dependency: String, skill: String },
}

pub type Result<T> = anyhow::Result<T>;
