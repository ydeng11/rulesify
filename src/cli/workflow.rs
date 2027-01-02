use crate::cli::skill::{add_skill, load_project_config, remove_skill};
use crate::cli::WorkflowCommands;
use crate::models::{Curation, GlobalConfig, SkillGroup};
use crate::registry::{load_builtin, load_curation};
use crate::utils::{Result, RulesifyError};
use std::path::Path;

pub async fn run(command: WorkflowCommands, verbose: bool) -> Result<()> {
    let curation = load_curation()?;
    match command {
        WorkflowCommands::List => list_workflows(&curation),
        WorkflowCommands::Add { id, global } => {
            add_workflow(find_workflow(&curation, &id)?, global, verbose).await
        }
        WorkflowCommands::Remove { id, global } => {
            remove_workflow(find_workflow(&curation, &id)?, global, verbose)
        }
    }
}

fn find_workflow<'a>(curation: &'a Curation, id: &str) -> Result<&'a SkillGroup> {
    curation
        .workflows()
        .find(|(workflow_id, _)| *workflow_id == id)
        .map(|(_, group)| group)
        .ok_or_else(|| RulesifyError::WorkflowNotFound(id.to_string()).into())
}

fn list_workflows(curation: &Curation) -> Result<()> {
    let registry = load_builtin()?;
    println!("Available workflows:");
    for (id, group) in curation.workflows() {
        let total = group
            .skills
            .iter()
            .filter(|skill| registry.get_skill(skill).is_some())
            .count();
        println!(
            "  {} - {} ({} skills; installed: {} project, {} global)",
            id,
            group.name,
            total,
            installed_skills(group, false)?.len(),
            installed_skills(group, true)?.len()
        );
    }
    println!("\nTo install: rulesify workflow add <id>");
    println!("To remove: rulesify workflow remove <id>");
    Ok(())
}

async fn add_workflow(group: &SkillGroup, global: bool, verbose: bool) -> Result<()> {
    let has_tools =
        load_project_config(Path::new(".rulesify.toml"))?.is_some_and(|c| !c.tools.is_empty());
    if !has_tools {
        return Err(RulesifyError::ConfigNotFound.into());
    }

    let registry = load_builtin()?;
    let mut failed = Vec::new();
    for id in &group.skills {
        if registry.get_skill(id).is_none() {
            continue;
        }
        if let Err(e) = add_skill(id.clone(), global, false, verbose).await {
            println!("Failed to install '{}': {}", id, e);
            failed.push(id.as_str());
        }
    }

    if !failed.is_empty() {
        anyhow::bail!(
            "{} is missing {} skills: {}. Run the same command again to retry them.",
            group.name,
            failed.len(),
            failed.join(", ")
        );
    }
    println!("\n{} is installed.", group.name);
    Ok(())
}

fn remove_workflow(group: &SkillGroup, global: bool, verbose: bool) -> Result<()> {
    let installed = installed_skills(group, global)?;
    if installed.is_empty() {
        let level = if global { "global" } else { "project" };
        println!("{} is not installed at {} level.", group.name, level);
        return Ok(());
    }

    for id in installed {
        remove_skill(id, global, false, verbose)?;
    }
    println!("\n{} is removed.", group.name);
    Ok(())
}

fn installed_skills(group: &SkillGroup, global: bool) -> Result<Vec<String>> {
    let mut ids = group.skills.clone();
    if global {
        let config = GlobalConfig::load();
        ids.retain(|id| config.is_skill_installed_globally(id));
    } else {
        let config = load_project_config(Path::new(".rulesify.toml"))?.unwrap_or_default();
        ids.retain(|id| config.installed_skills.contains_key(id));
    }
    Ok(ids)
}
