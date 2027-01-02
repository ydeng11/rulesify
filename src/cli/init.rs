use crate::cli::skill::{install_missing_copies, print_official_plugin_note, skills_without_copy};
use crate::fetcher::ArchiveCache;
use crate::installer::{
    execute_npx_install, install_mega_skill, install_skill, print_install_summary,
    print_uninstall_summary, resolve_pi_coverage, uninstall_registry_skill,
};
use crate::models::{GlobalConfig, InstallAction, ProjectConfig, Registry, Scope};
use crate::registry::{load_builtin, load_curation, GitHubClient};
use crate::scanner::{recommend, scan_project};
use crate::tui::{SkillSelector, ToolPicker};
use crate::utils::{check_all_dependencies, Result};
use std::collections::HashSet;
use std::path::Path;

pub async fn run(verbose: bool) -> Result<()> {
    let project_path = Path::new(".");
    let config_path = Path::new(".rulesify.toml");

    if verbose {
        println!("Scanning project...");
    }
    let context = scan_project(project_path)?;

    if verbose {
        println!("Languages: {:?}", context.languages);
        println!("Frameworks: {:?}", context.frameworks);
        println!("Existing tools: {:?}", context.existing_tools);
    }

    let mut global_config = GlobalConfig::load();

    let existing_config = ProjectConfig::reconcile_and_load(config_path)?;

    let mut existing_tools: Vec<String> = existing_config
        .as_ref()
        .map(|c| c.tools.clone())
        .unwrap_or_default();

    for tool in &context.existing_tools {
        if !existing_tools.contains(tool) {
            existing_tools.push(tool.clone());
        }
    }

    println!("Select AI tools you use:");
    let Some(tools) = ToolPicker::run_with_selected(existing_tools.clone())? else {
        println!("Cancelled. No changes made.");
        return Ok(());
    };

    let deselected_tools: Vec<_> = existing_tools
        .iter()
        .filter(|t| !tools.contains(t))
        .cloned()
        .collect();

    let registry = load_registry().await?;

    if tools.is_empty() {
        if let Some(mut config) = existing_config {
            remove_tool_skills(&registry, &config, &deselected_tools);
            config.tools.clear();
            std::fs::write(config_path, toml::to_string_pretty(&config)?)?;
        }
        println!("No tools selected. Exiting.");
        return Ok(());
    }

    if registry.skills.is_empty() {
        println!("No skills available in registry.");
        return Ok(());
    }

    let mut project_installed_ids: HashSet<String> = existing_config
        .as_ref()
        .map(|c| c.installed_skills.keys().cloned().collect())
        .unwrap_or_default();

    let mut global_installed_ids: HashSet<String> = tools
        .iter()
        .flat_map(|tool| {
            global_config
                .list_skills_for_tool(tool)
                .into_iter()
                .map(|(id, _)| id)
        })
        .collect();

    let disk_skills = scan_disk_skills(&tools, &registry);
    for (id, scope) in &disk_skills {
        match scope {
            Scope::Project => {
                project_installed_ids.insert(id.clone());
            }
            Scope::Global => {
                global_installed_ids.insert(id.clone());
            }
        }
    }

    let curation = load_curation()?;
    let group_of = curation.group_of();
    let skills_to_show: Vec<_> = registry
        .skills
        .iter()
        .filter(|(id, _)| {
            group_of.contains_key(*id)
                || project_installed_ids.contains(*id)
                || global_installed_ids.contains(*id)
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let reasons = recommend(project_path, &curation, &tools)
        .into_iter()
        .collect();
    let first_run = existing_config.is_none();

    println!("\nSelect skills ([g] = global, [i] = installed, [x] = newly selected):");
    let Some(result) =
        SkillSelector::new(skills_to_show, project_installed_ids, global_installed_ids)
            .with_curation(curation, reasons, first_run)
            .run()?
    else {
        println!("Cancelled. No changes made.");
        return Ok(());
    };

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let mut config = existing_config.unwrap_or_default();
    let previous_tools = std::mem::replace(&mut config.tools, tools.clone());

    if !result.removed.is_empty() {
        println!("\nRemoving {} skills...", result.removed.len());
        let mut global_removed = false;
        for (id, scope) in &result.removed {
            let mut remove_from = tools.clone();
            if *scope == Scope::Project && config.installed_skills.contains_key(id) {
                remove_from.extend(deselected_tools.iter().cloned());
            }
            let results = uninstall_registry_skill(&registry, id, &remove_from, *scope);
            print_uninstall_summary(&results, id);
            match scope {
                Scope::Project => {
                    if results.iter().all(|r| r.folder_deleted) {
                        config.remove_skill(id);
                    }
                }
                Scope::Global => {
                    for result in results.iter().filter(|r| r.folder_deleted) {
                        global_config.remove_skill(&result.tool, id);
                    }
                    global_removed = true;
                }
            }
        }
        if global_removed {
            global_config.save()?;
        }
    }

    // A skill that could only be removed from some tools must not come back.
    let removed: Vec<String> = result.removed.iter().map(|(id, _)| id.clone()).collect();
    let found_missing = install_missing_copies(
        &mut config,
        &global_config,
        &registry,
        &previous_tools,
        &removed,
    )
    .await;

    // Clean up last: a deselected tool can hold the only copy of a skill.
    let without_copy = skills_without_copy(&config, &global_config);
    if deselected_tools.is_empty() || without_copy.is_empty() {
        remove_tool_skills(&registry, &config, &deselected_tools);
    } else {
        println!(
            "\nKeeping {} and its skills, because these are not installed for any selected tool: {}",
            deselected_tools.join(", "),
            without_copy.join(", ")
        );
        println!("Run `rulesify` and deselect it again to retry, or remove those skills first with `rulesify skill remove <id>`.");
        config.tools.extend(
            previous_tools
                .into_iter()
                .filter(|tool| deselected_tools.contains(tool)),
        );
    }

    if !result.added.is_empty() {
        println!("\nInstalling {} skills...", result.added.len());
        let mut install_errors: Vec<(String, String)> = Vec::new();

        for (id, skill) in &result.added {
            let (tools_with_global, tools_to_install): (Vec<_>, Vec<_>) =
                tools.iter().cloned().partition(|tool| {
                    // Check both direct install and coverage (e.g. Pi covered by Codex)
                    global_config.is_skill_covered_for_tool(tool, id)
                });

            if !tools_with_global.is_empty() {
                println!(
                    "'{}' is already installed globally for: {}, skipping for those tools.",
                    skill.name,
                    tools_with_global.join(", ")
                );
            }

            if tools_to_install.is_empty() {
                continue;
            }

            let (physical_tools, covered_tools) = resolve_pi_coverage(id, &tools_to_install);

            if !covered_tools.is_empty() {
                println!("Pi reads the skills installed for Codex, so it needs no separate copy.");
            }

            let missing_deps = check_all_dependencies(&skill.dependencies);
            if !missing_deps.is_empty() {
                let deps_str = missing_deps.join(", ");
                println!("Skipping '{}': it needs {}", skill.name, deps_str);
                install_errors.push((skill.name.clone(), format!("needs {}", deps_str)));
                continue;
            }

            println!("Installing '{}'...", skill.name);

            let results = match &skill.install_action {
                Some(InstallAction::MegaSkillCopy {
                    source_folder,
                    dest_name,
                }) => {
                    match install_mega_skill(
                        skill,
                        source_folder,
                        dest_name,
                        &physical_tools,
                        Scope::Project,
                        &client,
                        &cache,
                    )
                    .await
                    {
                        Ok(r) => r,
                        Err(e) => {
                            install_errors.push((skill.name.clone(), e.to_string()));
                            continue;
                        }
                    }
                }
                Some(InstallAction::Npx { package, args, .. }) => {
                    execute_npx_install(package, args, &physical_tools, Scope::Project)
                }
                _ => {
                    match install_skill(skill, id, &physical_tools, Scope::Project, &client, &cache)
                        .await
                    {
                        Ok(r) => r,
                        Err(e) => {
                            install_errors.push((skill.name.clone(), e.to_string()));
                            continue;
                        }
                    }
                }
            };
            print_install_summary(&results, &skill.name);
            config.add_skill(
                id,
                &skill.source_url,
                &skill.commit_sha,
                Scope::Project,
                covered_tools.clone(),
            );
            if results.iter().any(|r| r.success) {
                print_official_plugin_note(id, &tools_to_install, Scope::Project);
            }
        }

        if !install_errors.is_empty() {
            println!("\n{} skills failed to install:", install_errors.len());
            for (name, error) in &install_errors {
                println!("  - {}: {}", name, error);
            }
        }
    }

    if result.added.is_empty() && result.removed.is_empty() && !found_missing {
        println!("\nNo changes to skills.");
    }

    std::fs::write(config_path, toml::to_string_pretty(&config)?)?;
    println!("\nSaved configuration to .rulesify.toml");

    Ok(())
}

fn remove_tool_skills(registry: &Registry, config: &ProjectConfig, tools: &[String]) {
    if tools.is_empty() || config.installed_skills.is_empty() {
        return;
    }
    println!("\nCleaning up skills for deselected tools...");
    for id in config.installed_skills.keys() {
        let results = uninstall_registry_skill(registry, id, tools, Scope::Project);
        print_uninstall_summary(&results, id);
    }
}

fn scan_disk_skills(tools: &[String], registry: &Registry) -> Vec<(String, Scope)> {
    use crate::utils::skill_exists_on_disk;

    let mut found = HashSet::new();

    for skill_id in registry.skills.keys() {
        let mut project_found = false;
        for tool in tools {
            if skill_exists_on_disk(tool, Scope::Project, skill_id) {
                found.insert((skill_id.clone(), Scope::Project));
                project_found = true;
                break;
            }
        }
        if !project_found {
            for tool in tools {
                if skill_exists_on_disk(tool, Scope::Global, skill_id) {
                    found.insert((skill_id.clone(), Scope::Global));
                    break;
                }
            }
        }
    }

    found.into_iter().collect()
}

async fn load_registry() -> Result<Registry> {
    // Prefer built-in registry so local changes are immediately visible
    // without requiring a remote fetch that overrides them.
    // Run `rulesify skill update` to explicitly sync the latest remote.
    load_builtin()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    #[test]
    #[serial]
    fn deselecting_a_tool_removes_only_skills_rulesify_installed() {
        let dir = tempfile::tempdir().unwrap();
        for folder in [
            ".claude/skills/linear",
            ".claude/skills/my-own",
            ".agents/skills/linear",
        ] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let mut config = ProjectConfig::new();
        config.add_skill("linear", "source", "sha", Scope::Project, vec![]);

        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        remove_tool_skills(
            &load_builtin().unwrap(),
            &config,
            &["claude-code".to_string()],
        );
        std::env::set_current_dir(original_dir).unwrap();

        assert!(!dir.path().join(".claude/skills/linear").exists());
        assert!(dir.path().join(".claude/skills/my-own").exists());
        assert!(dir.path().join(".agents/skills/linear").exists());
    }
}
