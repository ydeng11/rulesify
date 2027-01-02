use crate::cli::SkillCommands;
use crate::fetcher::ArchiveCache;
use crate::installer::tool_paths::{get_skill_folder, has_gsd};
use crate::installer::{
    add_claude_manifest, copy_installed_skill, execute_npx_install, generate_install_instructions,
    generate_uninstall_instructions, install_registry_skill, npx_args, npx_uninstall_commands,
    official_plugin_note, print_install_summary, print_uninstall_summary, resolve_pi_coverage,
    uninstall_registry_skill, uninstall_skill, UninstallResult,
};
use crate::models::{
    get_global_config_path, GlobalConfig, InstallAction, InstalledSkill, ProjectConfig, Registry,
    Scope,
};
use crate::registry::{fetch_registry, load_builtin, GitHubClient, RegistryCache};
use crate::utils::{
    check_all_dependencies, describe_dependency, skill_exists_on_disk, Result, RulesifyError,
};
use std::path::Path;

pub async fn run(command: SkillCommands, verbose: bool) -> Result<()> {
    match command {
        SkillCommands::List => list_skills(verbose),
        SkillCommands::Search { query } => search_skills(query, verbose),
        SkillCommands::Add {
            id,
            global,
            agent_mode,
        } => add_skill(id, global, agent_mode, verbose).await,
        SkillCommands::Track { id, global } => track_skill(id, global),
        SkillCommands::Remove {
            id,
            global,
            agent_mode,
        } => remove_skill(id, global, agent_mode, verbose),
        SkillCommands::Update { agent_mode, force } => {
            update_directory_registry(agent_mode, force, verbose).await
        }
    }
}

fn coverage_suffix(covered_tools: &[String]) -> String {
    if covered_tools.is_empty() {
        String::new()
    } else {
        format!(" [covers: {}]", covered_tools.join(", "))
    }
}

fn list_skills(verbose: bool) -> Result<()> {
    let global_config = GlobalConfig::load();
    let project_config_path = Path::new(".rulesify.toml");

    let project_config = load_project_config(project_config_path)?;

    let global_skills = global_config.list_all_skills();
    let project_skills = project_config
        .as_ref()
        .map(|c| c.list_skills())
        .unwrap_or_default();

    if global_skills.is_empty() && project_skills.is_empty() {
        println!("No skills installed.");
        println!("Run `rulesify init` for project setup, or `rulesify skill add <id> --global` for global skills.");
        return Ok(());
    }

    if !global_skills.is_empty() {
        println!("Global skills:");
        for (tool, id, info) in global_skills {
            println!(
                "  - {} [{}] (added: {}){}",
                id,
                tool,
                info.added,
                coverage_suffix(&info.covered_tools)
            );
            if verbose {
                println!("    Source: {}", info.source);
            }
        }
    }

    if !project_skills.is_empty() {
        println!("\nProject skills:");
        for (id, info) in project_skills {
            println!(
                "  - {} (added: {}){}",
                id,
                info.added,
                coverage_suffix(&info.covered_tools)
            );
            if verbose {
                println!("    Source: {}", info.source);
                if !info.covered_tools.is_empty() {
                    println!("    Covered tools: {}", info.covered_tools.join(", "));
                }
            }
        }
    }

    Ok(())
}

fn search_skills(query: Option<String>, verbose: bool) -> Result<()> {
    let registry = load_builtin()?;

    let skills: Vec<_> = if let Some(q) = query {
        registry
            .skills
            .iter()
            .filter(|(_, skill)| {
                skill.name.to_lowercase().contains(&q.to_lowercase())
                    || skill.description.to_lowercase().contains(&q.to_lowercase())
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    } else {
        registry
            .skills
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    };

    if skills.is_empty() {
        println!("No skills found.");
        return Ok(());
    }

    println!("Available skills ({} total):\n", skills.len());

    let mut mega_skills: Vec<_> = skills.iter().filter(|(_, s)| s.is_mega_skill).collect();
    mega_skills.sort_by(|a, b| b.1.stars.cmp(&a.1.stars));

    let mut regular_skills: Vec<_> = skills.iter().filter(|(_, s)| !s.is_mega_skill).collect();
    regular_skills.sort_by(|a, b| b.1.name.cmp(&a.1.name));

    if !mega_skills.is_empty() {
        println!("Mega-Skills (skill collections):");
        for (id, skill) in mega_skills {
            println!("  [M] {} - {}", skill.name, skill.description);
            if verbose {
                println!("      ID: {}", id);
                println!("      Stars: ★{}", skill.stars);
                println!("      Source: {}", skill.source_url);
            }
        }
        println!();
    }

    println!("Regular Skills:");
    for (id, skill) in regular_skills {
        println!(
            "  {} - {}",
            skill.name,
            skill.description.lines().next().unwrap_or("")
        );
        if verbose {
            println!("      ID: {}", id);
            println!("      Domain: {}", skill.domain);
            println!("      Stars: ★{}", skill.stars);
            println!("      Tags: {}", skill.tags.join(", "));
        }
    }

    println!("\nTo install: rulesify skill add <id>");
    println!("For mega-skills: rulesify skill add <name> --global");

    Ok(())
}

pub(super) async fn add_skill(
    id: String,
    global: bool,
    agent_mode: bool,
    _verbose: bool,
) -> Result<()> {
    let scope = if global {
        Scope::Global
    } else {
        Scope::Project
    };

    let global_config = GlobalConfig::load();
    let project_config_path = Path::new(".rulesify.toml");

    if !agent_mode && global_config.is_skill_installed_globally(&id) {
        let tools = global_config.get_tools_for_skill(&id);
        println!(
            "'{}' is already installed globally for: {}",
            id,
            tools.join(", ")
        );
        if !global {
            println!("Skipping project-level installation to avoid duplication.");
        }
        return Ok(());
    }

    if !agent_mode && !global {
        if let Some(project_config) = load_project_config(project_config_path)? {
            if project_config.installed_skills.contains_key(&id) {
                println!("'{}' is already installed at project level.", id);
                return Ok(());
            }
        }
    }

    let project_config = load_project_config(project_config_path)?;
    let tools = project_config
        .as_ref()
        .map(|c| c.tools.clone())
        .unwrap_or_default();

    if tools.is_empty() {
        return Err(RulesifyError::ConfigNotFound.into());
    }

    let (physical_tools, covered_tools) = resolve_pi_coverage(&id, &tools);

    let registry = load_registry().await?;

    let skill = registry
        .get_skill(&id)
        .ok_or_else(|| RulesifyError::SkillNotFound(id.clone()))?;

    if agent_mode {
        if let Some(note) = official_plugin_note(&id, &tools) {
            println!("{}\n", note);
        }
        if !covered_tools.is_empty() {
            println!("Pi reads the skills installed for Codex, so it needs no separate copy.\n");
        }
        output_install_instructions(skill, &id, &physical_tools, scope);
        println!("\n# Final Step\n");
        println!(
            "After the steps above, run this so rulesify can list, update and remove the skill:"
        );
        println!("  rulesify skill track {}{}", id, global_flag(scope));
        return Ok(());
    }

    let missing_deps = check_all_dependencies(&skill.dependencies);
    if !missing_deps.is_empty() {
        return Err(RulesifyError::DependencyMissing {
            dependency: missing_deps.join(", "),
            skill: skill.name.clone(),
        }
        .into());
    }

    if !covered_tools.is_empty() {
        println!("Pi reads the skills installed for Codex, so it needs no separate copy.");
    }

    println!("Installing '{}'...", skill.name);

    let results = install_registry_skill(
        skill,
        &id,
        &physical_tools,
        scope,
        &GitHubClient::new(),
        &ArchiveCache::new(),
    )
    .await?;

    print_install_summary(&results, &skill.name);

    let success_count = results.iter().filter(|r| r.success).count();
    if success_count == 0 {
        return Err(RulesifyError::SkillParse(format!(
            "Failed to install '{}' to any tool",
            skill.name
        ))
        .into());
    }

    let installed: Vec<String> = results
        .into_iter()
        .filter(|r| r.success)
        .map(|r| r.tool)
        .collect();
    record_install(&id, skill, &installed, &covered_tools, scope)?;
    print_official_plugin_note(&id, &tools, scope);

    Ok(())
}

pub(super) fn print_official_plugin_note(id: &str, tools: &[String], scope: Scope) {
    if let Some(note) = official_plugin_note(id, tools) {
        println!("\n{}", note);
        println!(
            "Then remove this copy from all tools: rulesify skill remove {}{}",
            id,
            global_flag(scope)
        );
    }
}

fn global_flag(scope: Scope) -> &'static str {
    match scope {
        Scope::Global => " --global",
        Scope::Project => "",
    }
}

fn record_install(
    id: &str,
    skill: &crate::models::Skill,
    tools: &[String],
    covered_tools: &[String],
    scope: Scope,
) -> Result<()> {
    if scope == Scope::Global {
        let mut config = GlobalConfig::load();
        for tool in tools {
            config.add_skill(
                tool,
                id,
                &skill.source_url,
                &skill.commit_sha,
                covered_tools.to_vec(),
            );
        }
        config.save()?;
        println!(
            "Saved global config to {}",
            get_global_config_path().display()
        );
    } else {
        let path = Path::new(".rulesify.toml");
        let mut config = load_project_config(path)?.unwrap_or_default();
        config.add_skill(
            id,
            &skill.source_url,
            &skill.commit_sha,
            scope,
            covered_tools.to_vec(),
        );
        std::fs::write(path, toml::to_string_pretty(&config)?)?;
    }
    Ok(())
}

/// Records a skill that an agent installed by following agent-mode instructions. Goes
/// by what is on disk, so a skill the agent did not install is not recorded.
fn track_skill(id: String, global: bool) -> Result<()> {
    let scope = if global {
        Scope::Global
    } else {
        Scope::Project
    };
    let tools = load_project_config(Path::new(".rulesify.toml"))?
        .map(|c| c.tools)
        .filter(|tools| !tools.is_empty())
        .ok_or(RulesifyError::ConfigNotFound)?;
    let registry = load_builtin()?;
    let skill = registry
        .get_skill(&id)
        .ok_or_else(|| RulesifyError::SkillNotFound(id.clone()))?;

    let (physical_tools, covered_tools) = resolve_pi_coverage(&id, &tools);
    let (installed, missing): (Vec<_>, Vec<_>) = physical_tools
        .into_iter()
        .partition(|tool| skill_exists_on_disk(tool, scope, &id));
    if installed.is_empty() {
        anyhow::bail!(
            "'{}' is not installed for {}. Follow the steps from `rulesify skill add {}{} --agent-mode` first.",
            id,
            missing.join(", "),
            id,
            global_flag(scope)
        );
    }

    record_install(&id, skill, &installed, &covered_tools, scope)?;
    println!("Tracking '{}' for {}.", id, installed.join(", "));
    if !missing.is_empty() {
        println!(
            "No copy found for {}. Install it there, then run this command again.",
            missing.join(", ")
        );
    }
    Ok(())
}

fn output_install_instructions(
    skill: &crate::models::Skill,
    id: &str,
    tools: &[String],
    scope: Scope,
) {
    let Some(InstallAction::Npx { package, args, .. }) = &skill.install_action else {
        let is_bundle = matches!(
            skill.install_action,
            Some(InstallAction::MegaSkillCopy { .. })
        );
        println!(
            "{}",
            generate_install_instructions(id, &skill.folder_url(), is_bundle, tools, scope)
        );
        return;
    };

    println!("# Install Instructions");
    if !skill.dependencies.is_empty() {
        let needs: Vec<_> = skill
            .dependencies
            .iter()
            .map(|dep| describe_dependency(dep))
            .collect();
        println!(
            "\nCheck that these are installed first: {}",
            needs.join(", ")
        );
    }
    println!("\nRun:");
    for tool in tools {
        match npx_args(package, args, None, tool, scope) {
            Some(args) => println!("  npx {}", args.join(" ")),
            None => println!("  ({} does not support {})", skill.name, tool),
        }
    }
}

pub(super) fn remove_skill(
    id: String,
    global: bool,
    agent_mode: bool,
    _verbose: bool,
) -> Result<()> {
    let scope = if global {
        Scope::Global
    } else {
        Scope::Project
    };

    let registry = load_builtin()?;
    let global_config = GlobalConfig::load();
    let project_config_path = Path::new(".rulesify.toml");

    if global {
        // `get_tools_for_skill` returns only tools with direct entries
        // (not covered tools), which is the correct set for physical uninstall.
        let tools = global_config.get_tools_for_skill(&id);
        if tools.is_empty() {
            println!("'{}' is not installed globally.", id);
            return Ok(());
        }

        if agent_mode {
            output_uninstall_instructions(&registry, &id, &tools, scope);
            return Ok(());
        }

        let results = uninstall_registry_skill(&registry, &id, &tools, scope);

        print_uninstall_summary(&results, &id);

        let mut global_config = GlobalConfig::load();
        for result in results.iter().filter(|r| r.folder_deleted) {
            global_config.remove_skill(&result.tool, &id);
        }
        global_config.save()?;
        ensure_removed(&results, &id)?;
    } else {
        let project_config = load_project_config(project_config_path)?
            .ok_or_else(|| RulesifyError::ConfigNotFound)?;

        if !project_config.installed_skills.contains_key(&id) {
            println!("'{}' is not installed at project level.", id);
            return Ok(());
        }

        if agent_mode {
            output_uninstall_instructions(&registry, &id, &project_config.tools, scope);
            return Ok(());
        }

        let physical_tools = tools_with_copies(&id, &project_config.tools);

        let results = uninstall_registry_skill(&registry, &id, &physical_tools, scope);

        print_uninstall_summary(&results, &id);

        let mut project_config = project_config;
        if results.iter().all(|r| r.folder_deleted) {
            project_config.remove_skill(&id);
        }
        std::fs::write(
            project_config_path,
            toml::to_string_pretty(&project_config)?,
        )?;
        ensure_removed(&results, &id)?;
    }

    Ok(())
}

fn ensure_removed(results: &[UninstallResult], id: &str) -> Result<()> {
    if results.iter().any(|r| !r.folder_deleted) {
        anyhow::bail!(
            "'{}' was not fully removed. Run the same command again to retry.",
            id
        );
    }
    Ok(())
}

fn output_uninstall_instructions(registry: &Registry, id: &str, tools: &[String], scope: Scope) {
    let action = registry
        .get_skill(id)
        .filter(|_| id == "gsd")
        .and_then(|s| s.install_action.as_ref());
    let Some(InstallAction::Npx {
        package,
        args,
        uninstall_flag,
    }) = action
    else {
        println!("{}", generate_uninstall_instructions(id, tools, scope));
        return;
    };

    println!("# Uninstall Instructions\n\nRun:");
    let flag = uninstall_flag.as_deref().unwrap_or("--uninstall");
    for tool in tools {
        for command in npx_uninstall_commands(package, args, flag, tool, scope) {
            println!("  npx {}", command.join(" "));
        }
    }
}

async fn update_directory_registry(agent_mode: bool, force: bool, verbose: bool) -> Result<()> {
    // 1. Check local registry.toml date
    let local_path = Path::new("registry.toml");
    let local_updated = if local_path.exists() {
        let content = std::fs::read_to_string(local_path)?;
        let local: Registry = toml::from_str(&content)?;
        local.updated
    } else {
        String::new()
    };

    // 2. Fetch remote registry
    println!("Fetching remote registry...");
    let registry = fetch_registry().await?;

    // 3. Compare dates — skip if local is already current
    if needs_registry_update(force, &local_updated, &registry.updated) {
        if force {
            println!("Force updating local registry...");
        } else {
            println!(
                "Updating local registry ({} \u{2192} {})...",
                local_updated, registry.updated
            );
        }

        let content = toml::to_string_pretty(&registry)?;
        std::fs::write(local_path, content)?;
        println!("Local registry updated ({} skills)", registry.skills.len());
    }

    // 4. Save to local cache (always, so installed-skill update can use it)
    let cache = RegistryCache::new(Path::new("."));
    cache.save(&registry)?;

    if verbose {
        println!("Updated date: {}", registry.updated);
    }

    if agent_mode {
        println!("\nTo update installed skills, run:");
        println!("  rulesify skill update");
        return Ok(());
    }

    let found_old_gsd = move_old_gsd_installs()?;
    let found_missing = add_missing_copies().await?;
    let found_hidden = show_bundles_to_claude_code()?;

    let mut global_config = GlobalConfig::load();
    let project_config_path = Path::new(".rulesify.toml");
    let project_config = load_project_config(project_config_path)?;

    let mut global_updated: Vec<(String, String, crate::models::Skill)> = vec![];
    let mut project_updated: Vec<(String, crate::models::Skill)> = vec![];

    for (tool, id, info) in global_config.list_all_skills() {
        if let Some(skill) = registry.get_skill(&id) {
            if skill.commit_sha != info.commit_sha {
                global_updated.push((tool, id, skill.clone()));
            }
        }
    }

    if let Some(config) = &project_config {
        for (id, info) in config.installed_skills.iter() {
            if let Some(skill) = registry.get_skill(id) {
                if skill.commit_sha != info.commit_sha {
                    project_updated.push((id.clone(), skill.clone()));
                }
            }
        }
    }

    if global_updated.is_empty() && project_updated.is_empty() {
        if !found_old_gsd && !found_missing && !found_hidden {
            println!("No installed skills need updates.");
        }
        return Ok(());
    }

    println!(
        "\n{} global skills, {} project skills have updates:",
        global_updated.len(),
        project_updated.len()
    );

    for (tool, id, skill) in &global_updated {
        let old_sha = &global_config
            .get_skill_for_tool(tool, id)
            .unwrap()
            .commit_sha;
        println!(
            "  - {} [{}] (global: {} → {})",
            id, tool, old_sha, skill.commit_sha
        );
    }

    for (id, skill) in &project_updated {
        let old_sha = &project_config
            .as_ref()
            .unwrap()
            .installed_skills
            .get(id)
            .unwrap()
            .commit_sha;
        println!("  - {} (project: {} → {})", id, old_sha, skill.commit_sha);
    }

    let mut failed = Vec::new();

    for (tool, id, skill) in &global_updated {
        println!("\nUpdating '{}' [{}] (global)...", skill.name, tool);
        if update_copies(skill, id, std::slice::from_ref(tool), Scope::Global).await {
            global_config.update_skill_sha(tool, id, &skill.commit_sha);
        } else {
            failed.push(format!("{} [{}] (global)", id, tool));
        }
    }
    global_config.save()?;

    if let Some(mut config) = project_config {
        for id in update_project_skills(&mut config, &project_updated).await {
            failed.push(format!("{} (project)", id));
        }
        std::fs::write(project_config_path, toml::to_string_pretty(&config)?)?;
    }

    if !failed.is_empty() {
        anyhow::bail!(
            "{} updates failed: {}. Run `rulesify skill update` again to retry them.",
            failed.len(),
            failed.join(", ")
        );
    }
    Ok(())
}

/// Updates the project copies of skills. Records the new version only when every tool
/// got it, so the next update retries the others. Returns the skills that failed.
async fn update_project_skills(
    config: &mut ProjectConfig,
    updates: &[(String, crate::models::Skill)],
) -> Vec<String> {
    let mut failed = Vec::new();
    for (id, skill) in updates {
        println!("\nUpdating '{}' (project)...", skill.name);
        let tools = tools_with_copies(id, &config.tools);
        if update_copies(skill, id, &tools, Scope::Project).await {
            config.update_skill_sha(id, &skill.commit_sha);
        } else {
            failed.push(id.clone());
        }
    }
    failed
}

/// Returns whether every tool got the new version.
async fn update_copies(
    skill: &crate::models::Skill,
    id: &str,
    tools: &[String],
    scope: Scope,
) -> bool {
    let (client, cache) = (GitHubClient::new(), ArchiveCache::new());
    match install_registry_skill(skill, id, tools, scope, &client, &cache).await {
        Ok(results) => {
            print_install_summary(&results, &skill.name);
            results.iter().all(|r| r.success)
        }
        Err(e) => {
            println!("Failed to update '{}': {}", id, e);
            false
        }
    }
}

/// Returns the project tools to update or remove a skill for. Pi can have its own
/// copy from before Codex was selected, even when Codex covers it now.
fn tools_with_copies(id: &str, tools: &[String]) -> Vec<String> {
    let (mut physical, covered) = resolve_pi_coverage(id, tools);
    physical.extend(
        covered
            .into_iter()
            .filter(|tool| skill_exists_on_disk(tool, Scope::Project, id)),
    );
    physical
}

/// Returns the tools that need a project copy of a skill: they have none, and do
/// not have the skill globally either.
fn tools_missing_copy(id: &str, tools: &[String], global_config: &GlobalConfig) -> Vec<String> {
    let (mut physical, _) = resolve_pi_coverage(id, tools);
    physical.retain(|tool| {
        !skill_exists_on_disk(tool, Scope::Project, id)
            && !global_config.is_skill_covered_for_tool(tool, id)
    });
    physical
}

/// Returns the recorded project skills that no selected tool has a project copy of,
/// and that some selected tool still needs.
pub(super) fn skills_without_copy(
    config: &ProjectConfig,
    global_config: &GlobalConfig,
) -> Vec<String> {
    let mut ids: Vec<String> = config
        .installed_skills
        .keys()
        .filter(|id| {
            !config
                .tools
                .iter()
                .any(|tool| skill_exists_on_disk(tool, Scope::Project, id))
                && !tools_missing_copy(id, &config.tools, global_config).is_empty()
        })
        .cloned()
        .collect();
    ids.sort();
    ids
}

/// Installs the recorded project skills for each selected tool that lacks them, such
/// as a newly selected one. Goes by what is on disk, so a failed install is retried
/// next time. Returns whether any were missing.
pub(super) async fn install_missing_copies(
    config: &mut ProjectConfig,
    global_config: &GlobalConfig,
    registry: &Registry,
    copy_from: &[String],
    skip: &[String],
) -> bool {
    let mut found = false;
    for (id, info) in config.installed_skills.iter_mut() {
        if skip.contains(id) {
            continue;
        }
        let missing = tools_missing_copy(id, &config.tools, global_config);
        if !missing.is_empty() {
            found = true;
            install_copies(registry, id, info, copy_from, &missing, Scope::Project).await;
        }

        let (_, covered) = resolve_pi_coverage(id, &config.tools);
        if !covered.is_empty() && skill_exists_on_disk("codex", Scope::Project, id) {
            // Pi would see its own copy and the Codex one as duplicates.
            for result in uninstall_registry_skill(registry, id, &covered, Scope::Project) {
                if let Some(e) = result.error {
                    println!(
                        "Failed to remove the {} copy of '{}': {}",
                        result.tool, id, e
                    );
                }
            }
        }
        info.covered_tools = covered;
    }
    found
}

/// Repairs bundles that earlier versions installed without a Claude Code manifest.
/// Returns whether there were any.
fn show_bundles_to_claude_code() -> Result<bool> {
    let mut installed: Vec<(Scope, String)> = GlobalConfig::load()
        .list_all_skills()
        .into_iter()
        .filter(|(tool, ..)| tool == "claude-code")
        .map(|(_, id, _)| (Scope::Global, id))
        .collect();
    if let Some(config) = load_project_config(Path::new(".rulesify.toml"))? {
        if config.tools.iter().any(|tool| tool == "claude-code") {
            let ids = config.installed_skills.into_keys();
            installed.extend(ids.map(|id| (Scope::Project, id)));
        }
    }

    let mut found = false;
    for (scope, id) in installed {
        if add_claude_manifest(&get_skill_folder("claude-code", scope, &id))? {
            println!("Claude Code can now find the skills in '{}'.", id);
            found = true;
        }
    }
    Ok(found)
}

async fn add_missing_copies() -> Result<bool> {
    let registry = load_builtin()?;
    let mut config = GlobalConfig::load();
    let mut found = false;

    let path = Path::new(".rulesify.toml");
    if let Some(mut project_config) = load_project_config(path)? {
        let tools = project_config.tools.clone();
        found = install_missing_copies(&mut project_config, &config, &registry, &tools, &[]).await;
        std::fs::write(path, toml::to_string_pretty(&project_config)?)?;
    }

    // Older versions recorded Pi as covered by any tool, but it only reads Codex's.
    for (tool, id, info) in config.list_all_skills() {
        if !config
            .get_covered_tools(&tool, &id)
            .iter()
            .any(|t| t == "pi")
            || config.is_skill_installed_for_tool("codex", &id)
        {
            continue;
        }
        found = true;
        if !config.is_skill_installed_for_tool("pi", &id) {
            if !install_copies(
                &registry,
                &id,
                &info,
                std::slice::from_ref(&tool),
                &["pi".to_string()],
                Scope::Global,
            )
            .await
            {
                continue;
            }
            config.add_skill("pi", &id, &info.source, &info.commit_sha, vec![]);
        }
        config.add_skill(&tool, &id, &info.source, &info.commit_sha, vec![]);
    }
    if found {
        config.save()?;
    }
    Ok(found)
}

/// Installs the version the other tools have, so later updates treat them alike. A
/// skill that has left the registry is copied from one of the `copy_from` tools.
async fn install_copies(
    registry: &Registry,
    id: &str,
    info: &InstalledSkill,
    copy_from: &[String],
    tools: &[String],
    scope: Scope,
) -> bool {
    let results = if let Some(mut skill) = registry.get_skill(id).cloned() {
        let missing_deps = check_all_dependencies(&skill.dependencies);
        if !missing_deps.is_empty() {
            println!(
                "Cannot install '{}' for {}: it needs {}.",
                id,
                tools.join(", "),
                missing_deps.join(", ")
            );
            return false;
        }
        println!("Installing '{}' for {}...", id, tools.join(", "));
        skill.source_url = info.source.clone();
        skill.commit_sha = info.commit_sha.clone();
        let (client, cache) = (GitHubClient::new(), ArchiveCache::new());
        install_registry_skill(&skill, id, tools, scope, &client, &cache).await
    } else if let Some(from) = copy_from
        .iter()
        .find(|tool| skill_exists_on_disk(tool, scope, id))
    {
        println!("Copying '{}' from {} to {}...", id, from, tools.join(", "));
        copy_installed_skill(id, from, tools, scope)
    } else {
        println!(
            "Cannot install '{}' for {}: it is no longer in the registry.",
            id,
            tools.join(", ")
        );
        return false;
    };

    match results {
        Ok(results) => {
            print_install_summary(&results, id);
            // A partial copy would count as installed and never be retried.
            let failed: Vec<String> = results
                .into_iter()
                .filter(|r| !r.success)
                .map(|r| r.tool)
                .collect();
            uninstall_skill(id, &failed, scope);
            failed.is_empty()
        }
        Err(e) => {
            println!("Failed to install '{}': {}", id, e);
            false
        }
    }
}

/// Installs GSD Core over copies from the older get-shit-done-cc package. Looks on
/// disk because earlier rulesify versions lost track of gsd after installing it.
/// Returns whether it found any.
fn move_old_gsd_installs() -> Result<bool> {
    let registry = load_builtin()?;
    let Some(skill) = registry.get_skill("gsd") else {
        return Ok(false);
    };
    let Some(InstallAction::Npx { package, args, .. }) = &skill.install_action else {
        return Ok(false);
    };

    let in_home = dirs::home_dir()
        .is_some_and(|home| Path::new(".").canonicalize().ok() == home.canonicalize().ok());
    let mut found = false;
    for scope in [Scope::Project, Scope::Global] {
        if scope == Scope::Project && in_home {
            continue;
        }
        let mut tools: Vec<String> = ["claude-code", "codex", "cursor", "opencode"]
            .into_iter()
            .filter(|tool| has_gsd(tool, scope, "get-shit-done"))
            .map(str::to_string)
            .collect();
        if tools.is_empty() {
            continue;
        }
        found = true;

        let missing_deps = check_all_dependencies(&skill.dependencies);
        if !missing_deps.is_empty() {
            println!(
                "\nKeeping the old gsd: GSD Core needs {}. Install that, then run `rulesify skill update` again.",
                missing_deps.join(", ")
            );
            break;
        }

        // The older package did not support Pi.
        let uses_pi = if scope == Scope::Global {
            let config = GlobalConfig::load();
            tools.iter().any(|tool| {
                config
                    .get_covered_tools(tool, "gsd")
                    .contains(&"pi".to_string())
            })
        } else {
            load_project_config(Path::new(".rulesify.toml"))?
                .is_some_and(|config| config.tools.contains(&"pi".to_string()))
        };
        if uses_pi && !has_gsd("pi", scope, "gsd-core") {
            tools.push("pi".to_string());
        }

        let level = if scope == Scope::Global {
            "global"
        } else {
            "project"
        };
        println!(
            "\nMoving old gsd to GSD Core ({}: {})...",
            level,
            tools.join(", ")
        );
        let results = execute_npx_install(package, args, &tools, scope);
        print_install_summary(&results, &skill.name);
        if results.iter().any(|r| !r.success) {
            println!("Run `rulesify skill update` again to retry.");
        }
        let moved: Vec<String> = results
            .into_iter()
            .filter(|r| r.success)
            .map(|r| r.tool)
            .collect();
        if moved.is_empty() {
            continue;
        }

        if scope == Scope::Global {
            let mut config = GlobalConfig::load();
            for tool in &moved {
                config.add_skill(tool, "gsd", &skill.source_url, &skill.commit_sha, vec![]);
            }
            config.save()?;
        } else {
            let path = Path::new(".rulesify.toml");
            let mut config = load_project_config(path)?.unwrap_or_default();
            if config.tools.is_empty() {
                config.tools = moved;
            }
            config.add_skill("gsd", &skill.source_url, &skill.commit_sha, scope, vec![]);
            std::fs::write(path, toml::to_string_pretty(&config)?)?;
        }
    }
    Ok(found)
}

async fn load_registry() -> Result<Registry> {
    // Prefer built-in registry so local changes are immediately visible.
    // Run `rulesify skill update` to explicitly sync the latest remote.
    load_builtin()
}

fn needs_registry_update(force: bool, local_updated: &str, remote_updated: &str) -> bool {
    if force {
        return true;
    }
    if local_updated.is_empty() {
        return true;
    }
    remote_updated > local_updated
}

pub(super) fn load_project_config(path: &Path) -> Result<Option<ProjectConfig>> {
    ProjectConfig::reconcile_and_load(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_needs_update_when_remote_is_newer() {
        assert!(needs_registry_update(false, "2026-01-01", "2026-06-15"));
    }

    #[test]
    fn test_needs_update_when_local_is_current() {
        assert!(!needs_registry_update(false, "2026-06-15", "2026-06-15"));
    }

    #[test]
    fn test_needs_update_when_local_is_newer() {
        assert!(!needs_registry_update(false, "2026-07-20", "2026-06-15"));
    }

    #[test]
    fn test_needs_update_when_no_local_file() {
        assert!(needs_registry_update(false, "", "2026-06-15"));
    }

    #[test]
    fn test_force_overrides_freshness_check() {
        assert!(needs_registry_update(true, "2026-07-20", "2026-06-15"));
        assert!(needs_registry_update(true, "2026-06-15", "2026-06-15"));
        assert!(needs_registry_update(true, "", "2026-06-15"));
    }

    #[test]
    #[serial_test::serial]
    fn tracking_records_a_skill_only_once_it_is_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = ProjectConfig::new();
        config.tools = vec!["claude-code".to_string(), "cursor".to_string()];
        std::fs::write(
            dir.path().join(".rulesify.toml"),
            toml::to_string_pretty(&config).unwrap(),
        )
        .unwrap();
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();

        let too_early = track_skill("linear".to_string(), false);
        std::fs::create_dir_all(".cursor/skills/linear").unwrap();
        std::fs::write(".cursor/skills/linear/SKILL.md", "x").unwrap();
        let installed = track_skill("linear".to_string(), false);
        let config = load_project_config(Path::new(".rulesify.toml"));
        std::env::set_current_dir(original_dir).unwrap();

        assert!(too_early.is_err());
        installed.unwrap();
        let config = config.unwrap().unwrap();
        assert_eq!(config.installed_skills["linear"].commit_sha.len(), 40);
    }

    #[tokio::test]
    async fn a_failed_update_keeps_the_old_version_recorded() {
        let mut skill = load_builtin().unwrap().get_skill("gsd").unwrap().clone();
        skill.commit_sha = "new".to_string();
        let mut config = ProjectConfig::new();
        config.tools = vec!["tool-without-an-installer".to_string()];
        config.add_skill("gsd", &skill.source_url, "old", Scope::Project, vec![]);

        let failed = update_project_skills(&mut config, &[("gsd".to_string(), skill)]).await;

        assert_eq!(failed, ["gsd"]);
        assert_eq!(config.installed_skills["gsd"].commit_sha, "old");
    }

    #[test]
    #[serial_test::serial]
    fn only_tools_without_the_skill_are_missing_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join(".claude/skills/tdd");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "x").unwrap();
        let mut global_config = GlobalConfig::new();
        global_config.add_skill("opencode", "tdd", "source", "sha", vec![]);
        let missing = |tools: &[&str]| {
            let tools: Vec<String> = tools.iter().map(|t| t.to_string()).collect();
            tools_missing_copy("tdd", &tools, &global_config)
        };

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        let without_codex = missing(&["claude-code", "cursor", "opencode", "pi"]);
        let with_codex = missing(&["claude-code", "codex", "pi"]);
        let without_copy = |tools: &[&str]| {
            let mut config = ProjectConfig::new();
            config.tools = tools.iter().map(|t| t.to_string()).collect();
            config.add_skill("tdd", "source", "sha", Scope::Project, vec![]);
            skills_without_copy(&config, &global_config)
        };
        let swapped = without_copy(&["cursor"]);
        let swapped_to_global = without_copy(&["opencode"]);
        let kept_claude = without_copy(&["claude-code", "cursor"]);
        std::env::set_current_dir(original_dir).unwrap();

        assert_eq!(without_codex, ["cursor", "pi"]);
        assert_eq!(with_codex, ["codex"]);
        assert_eq!(swapped, ["tdd"]);
        assert!(swapped_to_global.is_empty());
        assert!(kept_claude.is_empty());
    }
}
