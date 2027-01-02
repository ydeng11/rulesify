use crate::fetcher::ArchiveCache;
use crate::installer::tool_paths::{get_skill_folder, has_gsd, skills_base_path};
use crate::models::{InstallAction, Registry, Scope, Skill};
use crate::registry::github::GitHubClient;
use crate::registry::parser::SkillParser;
use crate::utils::{Result, RulesifyError};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

#[derive(Debug)]
pub struct InstallResult {
    pub tool: String,
    pub files_created: usize,
    pub success: bool,
    pub error: Option<String>,
    pub warning: Option<String>,
}

#[derive(Debug)]
pub struct UninstallResult {
    pub tool: String,
    pub folder_deleted: bool,
    pub error: Option<String>,
}

pub struct SkillSource {
    pub owner: String,
    pub repo: String,
    pub branch: String,
    pub archive_ref: String,
    pub folder: String,
}

impl SkillSource {
    pub fn archive_ref(&self) -> &str {
        if self.archive_ref.trim().is_empty() {
            &self.branch
        } else {
            &self.archive_ref
        }
    }

    fn use_commit_sha(&mut self, commit_sha: &str) {
        let commit_sha = commit_sha.trim();
        if !commit_sha.is_empty() {
            self.archive_ref = commit_sha.to_string();
        }
    }
}

pub fn parse_source_url(source_url: &str) -> Result<SkillSource> {
    let url = source_url.trim_start_matches("https://github.com/");

    let parts: Vec<&str> = url.split("/tree/").collect();
    if parts.len() != 2 {
        return Err(RulesifyError::SkillParse(format!(
            "Invalid source URL format: {}",
            source_url
        ))
        .into());
    }

    let base_parts: Vec<&str> = parts[0].split('/').collect();
    if base_parts.len() < 2 {
        return Err(RulesifyError::SkillParse("Missing owner/repo in URL".into()).into());
    }

    let owner = base_parts[0].to_string();
    let repo = base_parts[1].to_string();

    let path_parts: Vec<&str> = parts[1].split('/').collect();
    let branch = path_parts.first().unwrap_or(&"main").to_string();
    let folder = path_parts[1..].join("/");

    Ok(SkillSource {
        owner,
        repo,
        archive_ref: branch.clone(),
        branch,
        folder,
    })
}

pub async fn install_skill<T: AsRef<str>>(
    skill: &Skill,
    skill_id: &str,
    tools: &[T],
    scope: Scope,
    _client: &GitHubClient,
    cache: &ArchiveCache,
) -> Result<Vec<InstallResult>> {
    let mut source = parse_source_url(&skill.source_url)?;
    source.use_commit_sha(&skill.commit_sha);

    let resolved = resolve_skill_folder(skill, &source, cache).await?;

    let entries: Vec<_> = std::fs::read_dir(&resolved.path)
        .map_err(|e| RulesifyError::SkillParse(format!("Failed to read extracted folder: {}", e)))?
        .filter_map(|e| e.ok())
        .collect();

    let mut results = Vec::new();

    for tool in tools {
        let skill_folder = get_skill_folder(tool.as_ref(), scope, skill_id);
        let result = install_for_tool(
            &resolved.path,
            &entries,
            &skill_folder,
            tool.as_ref(),
            resolved.warning.clone(),
        );
        results.push(result);
    }

    Ok(results)
}

#[derive(Debug)]
pub(crate) struct ResolvedSkillFolder {
    pub(crate) path: PathBuf,
    pub(crate) warning: Option<String>,
}

pub(crate) async fn resolve_skill_folder(
    skill: &Skill,
    source: &SkillSource,
    cache: &ArchiveCache,
) -> Result<ResolvedSkillFolder> {
    match cache.get_extracted_folder(source).await {
        Ok(path) => Ok(ResolvedSkillFolder {
            path,
            warning: None,
        }),
        Err(original_error) => {
            let repo_root = cache.get_extracted_repo_root(source).await?;
            let matches = find_skill_folders_by_name(&repo_root, &skill.name)?;

            match matches.as_slice() {
                [] => Err(original_error),
                [path] => {
                    let resolved_folder = relative_path(&repo_root, path);
                    Ok(ResolvedSkillFolder {
                        path: path.clone(),
                        warning: Some(format!(
                            "Source path moved; installing '{}' from {} instead of {}",
                            skill.name, resolved_folder, source.folder
                        )),
                    })
                }
                _ => Err(RulesifyError::SkillParse(format!(
                    "Multiple folders named '{}' found in archive: {}",
                    skill.name,
                    format_candidate_paths(&repo_root, &matches)
                ))
                .into()),
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn find_skill_folder_by_name(
    repo_root: &Path,
    skill_name: &str,
) -> Result<Option<PathBuf>> {
    let matches = find_skill_folders_by_name(repo_root, skill_name)?;

    match matches.as_slice() {
        [] => Ok(None),
        [path] => Ok(Some(path.clone())),
        _ => Err(RulesifyError::SkillParse(format!(
            "Multiple folders named '{}' found in archive: {}",
            skill_name,
            format_candidate_paths(repo_root, &matches)
        ))
        .into()),
    }
}

pub(crate) fn find_skill_folders_by_name(
    repo_root: &Path,
    skill_name: &str,
) -> Result<Vec<PathBuf>> {
    let mut matches = Vec::new();

    for entry in WalkDir::new(repo_root)
        .into_iter()
        .filter_entry(|entry| !is_hidden_or_build_dir(entry.path()))
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file() && entry.file_name() == "SKILL.md")
    {
        let content = std::fs::read_to_string(entry.path()).map_err(|e| {
            RulesifyError::SkillParse(format!("Failed to read skill metadata: {}", e))
        })?;

        match SkillParser::parse(&content) {
            Ok(parsed) if parsed.name == skill_name => {
                if let Some(parent) = entry.path().parent() {
                    matches.push(parent.to_path_buf());
                }
            }
            Ok(_) => {}
            Err(_) => {}
        }
    }

    Ok(matches)
}

fn relative_path(repo_root: &Path, path: &Path) -> String {
    path.strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .to_string()
}

fn format_candidate_paths(repo_root: &Path, paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| relative_path(repo_root, path))
        .collect::<Vec<_>>()
        .join(", ")
}

fn is_hidden_or_build_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| matches!(name, ".git" | "target" | "node_modules"))
        .unwrap_or(false)
}

pub async fn install_mega_skill<T: AsRef<str>>(
    skill: &Skill,
    source_folder: &str,
    dest_name: &str,
    tools: &[T],
    scope: Scope,
    _client: &GitHubClient,
    cache: &ArchiveCache,
) -> Result<Vec<InstallResult>> {
    let mut source = parse_source_url(&skill.source_url)?;
    source.use_commit_sha(&skill.commit_sha);

    let extracted_root = cache.get_extracted_folder(&source).await?;

    let source_path = extracted_root.join(source_folder);

    if !source_path.exists() {
        return Err(RulesifyError::SkillParse(format!(
            "Source folder '{}' not found in archive",
            source_folder
        ))
        .into());
    }

    let entries: Vec<_> = std::fs::read_dir(&source_path)
        .map_err(|e| RulesifyError::SkillParse(format!("Failed to read source folder: {}", e)))?
        .filter_map(|e| e.ok())
        .collect();

    let mut results = Vec::new();

    for tool in tools {
        let skill_folder = get_skill_folder(tool.as_ref(), scope, dest_name);
        let result = install_for_tool(&source_path, &entries, &skill_folder, tool.as_ref(), None);
        results.push(result);
    }

    Ok(results)
}

/// Builds the new copy next to the installed one and swaps them at the end, so a
/// failed install leaves the installed copy as it was.
fn install_for_tool(
    extracted_folder: &Path,
    entries: &[std::fs::DirEntry],
    skill_folder: &Path,
    tool: &str,
    warning: Option<String>,
) -> InstallResult {
    let new_folder = sibling_folder(skill_folder, "new");
    let (files_created, error) = match copy_entries(extracted_folder, entries, &new_folder)
        .and_then(|count| {
            replace_folder(&new_folder, skill_folder)
                .map_err(|e| format!("Failed to replace the installed copy: {}", e))?;
            if tool == "claude-code" {
                add_claude_manifest(skill_folder)
                    .map_err(|e| format!("Claude Code manifest: {}", e))?;
            }
            Ok(count)
        }) {
        Ok(count) => (count, None),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&new_folder);
            (0, Some(e))
        }
    };

    InstallResult {
        tool: tool.to_string(),
        files_created,
        success: error.is_none(),
        error,
        warning,
    }
}

fn sibling_folder(folder: &Path, suffix: &str) -> PathBuf {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    folder.with_file_name(format!(".{}.{}", name, suffix))
}

fn copy_entries(
    source: &Path,
    entries: &[std::fs::DirEntry],
    target: &Path,
) -> std::result::Result<usize, String> {
    if target.exists() {
        std::fs::remove_dir_all(target)
            .map_err(|e| format!("Failed to clear an unfinished install: {}", e))?;
    }
    std::fs::create_dir_all(target).map_err(|e| format!("Failed to create folder: {}", e))?;

    let mut errors = Vec::new();
    for entry in entries {
        let source_path = source.join(entry.file_name());
        let target_path = target.join(entry.file_name());
        let result = if source_path.is_dir() {
            copy_dir_all(&source_path, &target_path)
        } else {
            std::fs::copy(&source_path, &target_path).map(|_| ())
        };
        if let Err(e) = result {
            errors.push(format!("{}: {}", entry.file_name().to_string_lossy(), e));
        }
    }
    if errors.is_empty() {
        Ok(entries.len())
    } else {
        Err(errors.join("; "))
    }
}

fn replace_folder(new_folder: &Path, folder: &Path) -> std::io::Result<()> {
    if !folder.exists() {
        return std::fs::rename(new_folder, folder);
    }
    let old_folder = sibling_folder(folder, "old");
    if old_folder.exists() {
        std::fs::remove_dir_all(&old_folder)?;
    }
    std::fs::rename(folder, &old_folder)?;
    if let Err(e) = std::fs::rename(new_folder, folder) {
        std::fs::rename(&old_folder, folder)?;
        return Err(e);
    }
    std::fs::remove_dir_all(&old_folder)
}

/// Claude Code does not look for skills inside a bundle's folder, unless a plugin
/// manifest there names each one. It ignores `"skills": "./"`, though its docs allow
/// it. Returns whether a manifest was added.
pub fn add_claude_manifest(skill_folder: &Path) -> std::io::Result<bool> {
    let manifest = skill_folder.join(".claude-plugin/plugin.json");
    if !skill_folder.is_dir() || skill_folder.join("SKILL.md").exists() || manifest.exists() {
        return Ok(false);
    }

    let mut skills: Vec<String> = std::fs::read_dir(skill_folder)?
        .flatten()
        .filter(|entry| entry.path().join("SKILL.md").exists())
        .map(|entry| format!("./{}", entry.file_name().to_string_lossy()))
        .collect();
    if skills.is_empty() {
        return Ok(false);
    }
    skills.sort();

    let name = skill_folder.file_name().unwrap_or_default();
    let content = serde_json::json!({ "name": name.to_string_lossy(), "skills": skills });
    std::fs::create_dir_all(skill_folder.join(".claude-plugin"))?;
    std::fs::write(manifest, format!("{:#}\n", content))?;
    Ok(true)
}

fn copy_dir_all(src: &PathBuf, dst: &PathBuf) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;

    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            copy_dir_all(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }

    Ok(())
}

/// Installers that take a folder have `{skills_dir}` in their arguments. The others
/// get tool and scope flags.
///
/// Returns None for tools the npx installers do not support. They can ignore an
/// unknown tool flag and act on Claude Code instead.
pub fn npx_args(
    package: &str,
    args: &[String],
    uninstall_flag: Option<&str>,
    tool: &str,
    scope: Scope,
) -> Option<Vec<String>> {
    let mut full_args = vec![package.to_string()];
    if args.iter().any(|arg| arg == "{skills_dir}") {
        let skills_dir = skills_base_path(tool, scope).display().to_string();
        full_args.extend(args.iter().map(|arg| match arg.as_str() {
            "{skills_dir}" => skills_dir.clone(),
            _ => arg.clone(),
        }));
        return Some(full_args);
    }

    let tool_flag = match tool {
        "claude-code" => "--claude",
        "opencode" => "--opencode",
        "cursor" => "--cursor",
        "codex" => "--codex",
        "pi" => "--pi",
        _ => return None,
    };
    let scope_flag = match scope {
        Scope::Global => "--global",
        Scope::Project => "--local",
    };

    full_args.extend(args.iter().cloned());
    full_args.extend(uninstall_flag.map(str::to_string));
    full_args.push(tool_flag.to_string());
    full_args.push(scope_flag.to_string());
    Some(full_args)
}

/// Returns the npx arguments that remove each copy of gsd installed for a tool.
/// The current uninstaller leaves most files of the older package behind, so
/// that copy is removed by the package that installed it.
pub fn npx_uninstall_commands(
    package: &str,
    args: &[String],
    uninstall_flag: &str,
    tool: &str,
    scope: Scope,
) -> Vec<Vec<String>> {
    [
        ("get-shit-done", "get-shit-done-cc@latest"),
        ("gsd-core", package),
    ]
    .into_iter()
    .filter(|(folder, _)| has_gsd(tool, scope, folder))
    .filter_map(|(_, package)| npx_args(package, args, Some(uninstall_flag), tool, scope))
    .collect()
}

fn run_npx(args: &[String]) -> std::result::Result<(), String> {
    match Command::new("npx").args(args).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).to_string()),
        Err(e) => Err(format!("Failed to run npx: {}", e)),
    }
}

pub fn execute_npx_install<T: AsRef<str>>(
    package: &str,
    args: &[String],
    tools: &[T],
    scope: Scope,
) -> Vec<InstallResult> {
    tools
        .iter()
        .map(|tool| {
            let tool = tool.as_ref();
            let error = npx_args(package, args, None, tool, scope)
                .ok_or_else(|| format!("{} does not support {}", package, tool))
                .and_then(|args| run_npx(&args))
                .err();
            InstallResult {
                tool: tool.to_string(),
                files_created: 0,
                success: error.is_none(),
                error,
                warning: None,
            }
        })
        .collect()
}

/// Copies a skill's folder from a tool that has it to other tools.
pub fn copy_installed_skill(
    skill_id: &str,
    from: &str,
    tools: &[String],
    scope: Scope,
) -> Result<Vec<InstallResult>> {
    let source = get_skill_folder(from, scope, skill_id);
    let entries = std::fs::read_dir(&source)?.collect::<std::io::Result<Vec<_>>>()?;
    Ok(tools
        .iter()
        .map(|tool| {
            let skill_folder = get_skill_folder(tool, scope, skill_id);
            install_for_tool(&source, &entries, &skill_folder, tool, None)
        })
        .collect())
}

/// Installs a skill with the method its registry entry names.
pub async fn install_registry_skill(
    skill: &Skill,
    skill_id: &str,
    tools: &[String],
    scope: Scope,
    client: &GitHubClient,
    cache: &ArchiveCache,
) -> Result<Vec<InstallResult>> {
    match &skill.install_action {
        Some(InstallAction::Npx { package, args, .. }) => {
            Ok(execute_npx_install(package, args, tools, scope))
        }
        Some(InstallAction::MegaSkillCopy {
            source_folder,
            dest_name,
        }) => {
            install_mega_skill(skill, source_folder, dest_name, tools, scope, client, cache).await
        }
        _ => install_skill(skill, skill_id, tools, scope, client, cache).await,
    }
}

/// Removes a skill the way it was installed: gsd through its own uninstaller, all
/// others by deleting the skill folder.
pub fn uninstall_registry_skill(
    registry: &Registry,
    skill_id: &str,
    tools: &[String],
    scope: Scope,
) -> Vec<UninstallResult> {
    let action = registry
        .get_skill(skill_id)
        .filter(|_| skill_id == "gsd")
        .and_then(|skill| skill.install_action.as_ref());
    let Some(InstallAction::Npx {
        package,
        args,
        uninstall_flag,
    }) = action
    else {
        return uninstall_skill(skill_id, tools, scope);
    };
    let uninstall_flag = uninstall_flag.as_deref().unwrap_or("--uninstall");

    tools
        .iter()
        .map(|tool| {
            let error = npx_uninstall_commands(package, args, uninstall_flag, tool, scope)
                .iter()
                .try_for_each(|command| run_npx(command))
                .err();
            UninstallResult {
                tool: tool.clone(),
                folder_deleted: error.is_none(),
                error,
            }
        })
        .collect()
}

pub fn uninstall_skill(skill_name: &str, tools: &[String], scope: Scope) -> Vec<UninstallResult> {
    tools
        .iter()
        .map(|tool| {
            let skill_folder = get_skill_folder(tool, scope, skill_name);
            uninstall_for_tool(skill_folder, tool.clone())
        })
        .collect()
}

fn uninstall_for_tool(skill_folder: PathBuf, tool: String) -> UninstallResult {
    if !skill_folder.exists() {
        return UninstallResult {
            tool,
            folder_deleted: true,
            error: None,
        };
    }

    match std::fs::remove_dir_all(&skill_folder) {
        Ok(_) => UninstallResult {
            tool,
            folder_deleted: true,
            error: None,
        },
        Err(e) => UninstallResult {
            tool,
            folder_deleted: false,
            error: Some(e.to_string()),
        },
    }
}

pub fn print_install_summary(results: &[InstallResult], skill_name: &str) {
    let successful = results.iter().filter(|r| r.success).count();
    let failed = results.len() - successful;
    let warnings: BTreeSet<&str> = results
        .iter()
        .filter_map(|r| r.warning.as_deref())
        .collect();

    for warning in warnings {
        println!("  ! {}", warning);
    }

    if failed == 0 {
        println!(
            "Installed '{}' to {} tools ({} files each)",
            skill_name,
            successful,
            results.first().map(|r| r.files_created).unwrap_or(0)
        );
    } else {
        println!("Installed '{}' with issues:", skill_name);
        for r in results {
            if r.success {
                println!("  ✓ {}: {} files", r.tool, r.files_created);
            } else {
                println!(
                    "  ✗ {}: {}",
                    r.tool,
                    r.error.as_deref().unwrap_or("unknown error")
                );
            }
        }
    }
}

pub fn print_uninstall_summary(results: &[UninstallResult], skill_name: &str) {
    let successful = results.iter().filter(|r| r.folder_deleted).count();
    let failed = results.len() - successful;

    if failed == 0 {
        println!("Removed '{}' from {} tools", skill_name, successful);
    } else {
        println!("Removed '{}' with issues:", skill_name);
        for r in results {
            if r.folder_deleted {
                println!("  ✓ {}", r.tool);
            } else {
                println!(
                    "  ✗ {}: {}",
                    r.tool,
                    r.error.as_deref().unwrap_or("unknown error")
                );
            }
        }
    }
}
