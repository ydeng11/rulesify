pub mod init;
pub mod skill;
pub mod workflow;

#[cfg(test)]
mod cli_tests;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "rulesify")]
#[command(about = "Discover and install AI agent skills")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    #[arg(short, long)]
    pub verbose: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Manage installed skills
    Skill {
        #[command(subcommand)]
        command: SkillCommands,
    },

    /// Install or remove a whole workflow (a set of skills)
    Workflow {
        #[command(subcommand)]
        command: WorkflowCommands,
    },
}

#[derive(Subcommand)]
pub enum WorkflowCommands {
    /// List available workflows
    List,

    /// Install every skill in a workflow
    Add {
        /// Workflow ID to install
        id: String,
        /// Install to global skill directory instead of project
        #[arg(long)]
        global: bool,
    },

    /// Remove every installed skill in a workflow
    Remove {
        /// Workflow ID to remove
        id: String,
        /// Remove from global skill directory instead of project
        #[arg(long)]
        global: bool,
    },
}

#[derive(Subcommand)]
pub enum SkillCommands {
    /// List installed skills
    List,

    /// Search available skills in registry
    Search {
        /// Filter by name or description
        query: Option<String>,
    },

    /// Add a skill from registry
    Add {
        /// Skill ID to add
        id: String,
        /// Install to global skill directory instead of project
        #[arg(long)]
        global: bool,
        /// Output instructions for AI agent instead of executing
        #[arg(long)]
        agent_mode: bool,
    },

    /// Record a skill that an AI agent installed from `add --agent-mode` instructions
    Track {
        /// Skill ID to record
        id: String,
        /// Record it at global level instead of project
        #[arg(long)]
        global: bool,
    },

    /// Remove an installed skill
    Remove {
        /// Skill ID to remove
        id: String,
        /// Remove from global skill directory instead of project
        #[arg(long)]
        global: bool,
        /// Output instructions for AI agent instead of executing
        #[arg(long)]
        agent_mode: bool,
    },

    /// Update local registry from remote
    Update {
        /// Output instructions for AI agent instead of executing
        #[arg(long)]
        agent_mode: bool,
        /// Skip date freshness check and overwrite local registry
        #[arg(long)]
        force: bool,
    },
}

pub async fn run(cli: Cli) -> crate::utils::Result<()> {
    match cli.command {
        None => init::run(cli.verbose).await?,
        Some(Commands::Skill { command }) => skill::run(command, cli.verbose).await?,
        Some(Commands::Workflow { command }) => workflow::run(command, cli.verbose).await?,
    }
    Ok(())
}
