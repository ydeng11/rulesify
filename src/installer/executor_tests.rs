use crate::fetcher::{get_cache_key, ArchiveCache};
use crate::installer::executor::{
    find_skill_folder_by_name, install_mega_skill, install_skill, parse_source_url,
    resolve_skill_folder, uninstall_skill,
};
use crate::models::{InstallAction, Scope, Skill};
use crate::registry::github::GitHubClient;
use serial_test::serial;
use std::fs;
use tempfile::TempDir;

#[test]
fn test_parse_source_url_valid() {
    let url = "https://github.com/openai/skills/tree/main/skills/.curated/render-deploy";
    let source = parse_source_url(url).unwrap();

    assert_eq!(source.owner, "openai");
    assert_eq!(source.repo, "skills");
    assert_eq!(source.branch, "main");
    assert_eq!(source.archive_ref, "main");
    assert_eq!(source.folder, "skills/.curated/render-deploy");
}

#[test]
fn test_parse_source_url_invalid_format() {
    let url = "https://github.com/openai/skills";
    let result = parse_source_url(url);
    assert!(result.is_err());
}

#[test]
fn test_parse_source_url_missing_owner_repo() {
    let url = "https://github.com/tree/main/skills";
    let result = parse_source_url(url);
    assert!(result.is_err());
}

#[test]
fn test_parse_source_url_with_subfolder() {
    let url = "https://github.com/anthropics/skills/tree/v2/skills/brainstorming";
    let source = parse_source_url(url).unwrap();

    assert_eq!(source.owner, "anthropics");
    assert_eq!(source.repo, "skills");
    assert_eq!(source.branch, "v2");
    assert_eq!(source.archive_ref, "v2");
    assert_eq!(source.folder, "skills/brainstorming");
}

#[test]
fn test_find_skill_folder_by_name_resolves_moved_skill() {
    let temp_dir = TempDir::new().unwrap();
    let stale_folder = temp_dir.path().join("skills/productivity/handoff");
    let actual_folder = temp_dir.path().join("skills/in-progress/handoff");

    fs::create_dir_all(&stale_folder).unwrap();
    fs::create_dir_all(&actual_folder).unwrap();
    fs::write(
        actual_folder.join("SKILL.md"),
        "---\nname: handoff\ndescription: Compact the current conversation into a handoff document.\n---\n",
    )
    .unwrap();

    let resolved = find_skill_folder_by_name(temp_dir.path(), "handoff")
        .unwrap()
        .unwrap();

    assert_eq!(resolved, actual_folder);
}

#[test]
#[serial]
fn test_uninstall_skill_deletes_folders() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let skill_name = "test-skill";
    let tools = vec!["claude-code".to_string(), "codex".to_string()];

    let claude_path = base_path.join(".claude/skills").join(skill_name);
    let codex_path = base_path.join(".agents/skills").join(skill_name);

    fs::create_dir_all(&claude_path).unwrap();
    fs::create_dir_all(&codex_path).unwrap();

    fs::write(claude_path.join("SKILL.md"), "test content").unwrap();
    fs::write(codex_path.join("SKILL.md"), "test content").unwrap();

    assert!(claude_path.exists());
    assert!(codex_path.exists());

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let results = uninstall_skill(skill_name, &tools, Scope::Project);

    let claude_exists = claude_path.exists();
    let codex_exists = codex_path.exists();

    std::env::set_current_dir(&original_dir).unwrap();

    assert_eq!(results.len(), 2);
    assert!(results[0].folder_deleted);
    assert!(results[1].folder_deleted);

    assert!(!claude_exists);
    assert!(!codex_exists);
}

#[test]
#[serial]
fn test_uninstall_skill_missing_folder() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let skill_name = "nonexistent-skill";
    let tools = vec!["claude-code".to_string()];

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let results = uninstall_skill(skill_name, &tools, Scope::Project);

    std::env::set_current_dir(&original_dir).unwrap();

    assert_eq!(results.len(), 1);
    assert!(results[0].folder_deleted);
    assert!(results[0].error.is_none());
}

#[test]
#[serial]
fn test_uninstall_skill_multiple_tools() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let skill_name = "multi-tool-skill";
    let tools = vec![
        "claude-code".to_string(),
        "codex".to_string(),
        "cursor".to_string(),
    ];

    let claude_path = base_path.join(".claude/skills").join(skill_name);
    let codex_path = base_path.join(".agents/skills").join(skill_name);
    let cursor_path = base_path.join(".cursor/skills").join(skill_name);

    fs::create_dir_all(&claude_path).unwrap();
    fs::create_dir_all(&codex_path).unwrap();
    fs::create_dir_all(&cursor_path).unwrap();

    fs::write(claude_path.join("SKILL.md"), "test").unwrap();
    fs::write(codex_path.join("SKILL.md"), "test").unwrap();
    fs::write(cursor_path.join("SKILL.md"), "test").unwrap();

    assert!(claude_path.exists());
    assert!(codex_path.exists());
    assert!(cursor_path.exists());

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let results = uninstall_skill(skill_name, &tools, Scope::Project);

    let claude_exists = claude_path.exists();
    let codex_exists = codex_path.exists();
    let cursor_exists = cursor_path.exists();

    std::env::set_current_dir(&original_dir).unwrap();

    assert_eq!(results.len(), 3);
    for r in &results {
        assert!(r.folder_deleted);
    }

    assert!(!claude_exists);
    assert!(!codex_exists);
    assert!(!cursor_exists);
}

fn make_normal_skill(name: &str, source_url: &str) -> Skill {
    Skill {
        name: name.to_string(),
        description: "Test skill".to_string(),
        source_url: source_url.to_string(),
        stars: 100,
        commit_sha: "test123".to_string(),
        context_size: 1000,
        domain: "development".to_string(),
        last_updated: "2026-04-21".to_string(),
        tags: vec!["testing".to_string()],
        install_action: None,
        is_mega_skill: false,
        dependencies: Vec::new(),
    }
}

fn make_normal_skill_with_sha(name: &str, source_url: &str, commit_sha: &str) -> Skill {
    let mut skill = make_normal_skill(name, source_url);
    skill.commit_sha = commit_sha.to_string();
    skill
}

fn write_skill(folder: &std::path::Path, name: &str) {
    fs::create_dir_all(folder).unwrap();
    fs::write(
        folder.join("SKILL.md"),
        format!(
            "---\nname: {}\ndescription: Test skill with enough description text.\n---\n",
            name
        ),
    )
    .unwrap();
}

fn cached_repo_root(
    cache_dir: &std::path::Path,
    skill: &Skill,
    repo_root_name: &str,
) -> std::path::PathBuf {
    let mut source = parse_source_url(&skill.source_url).unwrap();
    source.archive_ref = if skill.commit_sha.is_empty() {
        source.branch.clone()
    } else {
        skill.commit_sha.clone()
    };
    let cached_path = cache_dir.join(get_cache_key(&source));
    let repo_root = cached_path.join(repo_root_name);
    fs::create_dir_all(&repo_root).unwrap();
    repo_root
}

fn source_for_skill(skill: &Skill) -> crate::installer::executor::SkillSource {
    let mut source = parse_source_url(&skill.source_url).unwrap();
    source.archive_ref = if skill.commit_sha.is_empty() {
        source.branch.clone()
    } else {
        skill.commit_sha.clone()
    };
    source
}

#[tokio::test]
async fn test_resolve_skill_uses_exact_folder_from_commit_cache() {
    let cache_dir = TempDir::new().unwrap();
    let skill = make_normal_skill_with_sha(
        "handoff",
        "https://github.com/mattpocock/skills/tree/main/skills/productivity/handoff",
        "abc123",
    );
    let repo_root = cached_repo_root(cache_dir.path(), &skill, "skills-abc123");
    let expected_path = repo_root.join("skills/productivity/handoff");
    write_skill(&expected_path, "handoff");

    let cache = ArchiveCache::with_cache_dir(cache_dir.path().to_path_buf());
    let source = source_for_skill(&skill);
    let resolved = resolve_skill_folder(&skill, &source, &cache).await.unwrap();

    assert_eq!(resolved.path, expected_path);
    assert!(resolved.warning.is_none());
}

#[tokio::test]
async fn test_resolve_skill_falls_back_to_moved_folder_with_warning() {
    let cache_dir = TempDir::new().unwrap();
    let skill = make_normal_skill_with_sha(
        "handoff",
        "https://github.com/mattpocock/skills/tree/main/skills/productivity/handoff",
        "abc123",
    );
    let repo_root = cached_repo_root(cache_dir.path(), &skill, "skills-abc123");
    let expected_path = repo_root.join("skills/in-progress/handoff");
    write_skill(&expected_path, "handoff");

    let cache = ArchiveCache::with_cache_dir(cache_dir.path().to_path_buf());
    let source = source_for_skill(&skill);
    let resolved = resolve_skill_folder(&skill, &source, &cache).await.unwrap();

    assert_eq!(resolved.path, expected_path);
    assert!(resolved
        .warning
        .as_deref()
        .unwrap()
        .contains("skills/in-progress/handoff"));
}

#[tokio::test]
async fn test_resolve_skill_missing_folder_and_no_match_fails_with_original_error() {
    let cache_dir = TempDir::new().unwrap();
    let skill = make_normal_skill_with_sha(
        "handoff",
        "https://github.com/mattpocock/skills/tree/main/skills/productivity/handoff",
        "abc123",
    );
    let repo_root = cached_repo_root(cache_dir.path(), &skill, "skills-abc123");
    write_skill(&repo_root.join("skills/in-progress/other"), "other");

    let cache = ArchiveCache::with_cache_dir(cache_dir.path().to_path_buf());
    let source = source_for_skill(&skill);
    let err = resolve_skill_folder(&skill, &source, &cache)
        .await
        .unwrap_err();

    assert!(err
        .to_string()
        .contains("Folder skills/productivity/handoff not found"));
}

#[tokio::test]
async fn test_resolve_skill_multiple_matching_names_fails_as_ambiguous() {
    let cache_dir = TempDir::new().unwrap();
    let skill = make_normal_skill_with_sha(
        "handoff",
        "https://github.com/mattpocock/skills/tree/main/skills/productivity/handoff",
        "abc123",
    );
    let repo_root = cached_repo_root(cache_dir.path(), &skill, "skills-abc123");
    write_skill(&repo_root.join("skills/in-progress/handoff"), "handoff");
    write_skill(&repo_root.join("skills/personal/handoff"), "handoff");

    let cache = ArchiveCache::with_cache_dir(cache_dir.path().to_path_buf());
    let source = source_for_skill(&skill);
    let err = resolve_skill_folder(&skill, &source, &cache)
        .await
        .unwrap_err();

    assert!(err.to_string().contains("Multiple folders named 'handoff'"));
}

fn make_mega_skill(name: &str, source_url: &str, source_folder: &str, dest_name: &str) -> Skill {
    Skill {
        name: name.to_string(),
        description: "Test mega-skill".to_string(),
        source_url: source_url.to_string(),
        stars: 1000,
        commit_sha: "mega123".to_string(),
        context_size: 0,
        domain: "development".to_string(),
        last_updated: "2026-04-21".to_string(),
        tags: vec!["mega-skill".to_string()],
        install_action: Some(InstallAction::mega_skill_copy(source_folder, dest_name)),
        is_mega_skill: true,
        dependencies: Vec::new(),
    }
}

#[tokio::test]
#[ignore]
#[serial]
async fn test_install_skill_real_fetch() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let skill = make_normal_skill(
        "brainstorming",
        "https://github.com/anthropics/skills/tree/main/skills/brainstorming",
    );

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let tools = vec!["claude-code".to_string()];

    let results = install_skill(&skill, &skill.name, &tools, Scope::Project, &client, &cache)
        .await
        .unwrap();

    assert_eq!(results.len(), 1);
    assert!(results[0].success);
    assert!(results[0].files_created > 0);

    let skill_path = base_path.join(".claude/skills/brainstorming");
    assert!(skill_path.exists());
    assert!(skill_path.join("SKILL.md").exists());

    std::env::set_current_dir(&original_dir).unwrap();
}

#[tokio::test]
#[ignore]
#[serial]
async fn test_install_skill_creates_skill_md() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let skill = make_normal_skill(
        "xlsx",
        "https://github.com/anthropics/skills/tree/main/skills/xlsx",
    );

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let tools = vec!["claude-code".to_string()];

    let _results = install_skill(&skill, &skill.name, &tools, Scope::Project, &client, &cache)
        .await
        .unwrap();

    let skill_path = base_path.join(".claude/skills/xlsx");
    assert!(skill_path.exists());

    let skill_md = skill_path.join("SKILL.md");
    assert!(skill_md.exists());

    let content = fs::read_to_string(&skill_md).unwrap();
    assert!(content.contains("---"));
    assert!(content.contains("name:"));

    std::env::set_current_dir(&original_dir).unwrap();
}

#[tokio::test]
#[ignore]
#[serial]
async fn test_install_skill_multiple_tools_real() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let skill = make_normal_skill(
        "doc",
        "https://github.com/openai/skills/tree/main/skills/.curated/doc",
    );

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let tools = vec![
        "claude-code".to_string(),
        "codex".to_string(),
        "cursor".to_string(),
    ];

    let results = install_skill(&skill, &skill.name, &tools, Scope::Project, &client, &cache)
        .await
        .unwrap();

    assert_eq!(results.len(), 3);
    for r in &results {
        assert!(r.success);
    }

    assert!(base_path.join(".claude/skills/doc").exists());
    assert!(base_path.join(".agents/skills/doc").exists());
    assert!(base_path.join(".cursor/skills/doc").exists());

    std::env::set_current_dir(&original_dir).unwrap();
}

#[tokio::test]
#[ignore]
#[serial]
async fn test_install_skill_global_scope() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let skill = make_normal_skill(
        "skill-creator",
        "https://github.com/anthropics/skills/tree/main/skills/skill-creator",
    );

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let tools = vec!["claude-code".to_string()];

    let results = install_skill(&skill, &skill.name, &tools, Scope::Global, &client, &cache)
        .await
        .unwrap();

    assert!(results[0].success);

    let global_skill_path = dirs::home_dir()
        .unwrap()
        .join(".claude")
        .join("skills")
        .join("skill-creator");
    assert!(global_skill_path.exists());

    uninstall_skill("skill-creator", &tools, Scope::Global);

    std::env::set_current_dir(&original_dir).unwrap();
}

#[tokio::test]
#[ignore]
#[serial]
async fn test_install_mega_skill_real_fetch() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let skill = make_mega_skill(
        "superpowers",
        "https://github.com/obra/superpowers/tree/main/",
        "skills",
        "superpowers",
    );

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let tools = vec!["claude-code".to_string()];

    let results = install_mega_skill(
        &skill,
        "skills",
        "superpowers",
        &tools,
        Scope::Project,
        &client,
        &cache,
    )
    .await
    .unwrap();

    assert_eq!(results.len(), 1);
    assert!(results[0].success);
    assert!(results[0].files_created > 0);

    let skill_path = base_path.join(".claude/skills/superpowers");
    assert!(skill_path.exists());
    assert!(skill_path.is_dir());

    let entries: Vec<_> = fs::read_dir(&skill_path)
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert!(entries.len() > 1);

    for entry in &entries {
        if entry.path().is_dir() {
            assert!(entry.path().join("SKILL.md").exists());
        }
    }

    std::env::set_current_dir(&original_dir).unwrap();
}

#[tokio::test]
#[ignore]
#[serial]
async fn test_install_mega_skill_multiple_tools_real() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let skill = make_mega_skill(
        "superpowers",
        "https://github.com/obra/superpowers/tree/main/",
        "skills",
        "superpowers",
    );

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let tools = vec!["claude-code".to_string(), "codex".to_string()];

    let results = install_mega_skill(
        &skill,
        "skills",
        "superpowers",
        &tools,
        Scope::Project,
        &client,
        &cache,
    )
    .await
    .unwrap();

    assert_eq!(results.len(), 2);
    for r in &results {
        assert!(r.success);
    }

    let claude_path = base_path.join(".claude/skills/superpowers");
    let codex_path = base_path.join(".agents/skills/superpowers");

    assert!(claude_path.exists());
    assert!(codex_path.exists());

    std::env::set_current_dir(&original_dir).unwrap();
}

#[tokio::test]
#[ignore]
#[serial]
async fn test_uninstall_mega_skill_after_install() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let skill = make_mega_skill(
        "superpowers",
        "https://github.com/obra/superpowers/tree/main/",
        "skills",
        "superpowers",
    );

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let tools = vec!["claude-code".to_string(), "codex".to_string()];

    let results = install_mega_skill(
        &skill,
        "skills",
        "superpowers",
        &tools,
        Scope::Project,
        &client,
        &cache,
    )
    .await
    .unwrap();

    for r in &results {
        assert!(r.success);
    }

    let claude_path = base_path.join(".claude/skills/superpowers");
    let codex_path = base_path.join(".agents/skills/superpowers");

    assert!(claude_path.exists());
    assert!(codex_path.exists());

    let uninstall_results = uninstall_skill("superpowers", &tools, Scope::Project);

    let claude_exists = claude_path.exists();
    let codex_exists = codex_path.exists();

    std::env::set_current_dir(&original_dir).unwrap();

    assert_eq!(uninstall_results.len(), 2);
    for r in &uninstall_results {
        assert!(r.folder_deleted);
        assert!(r.error.is_none());
    }

    assert!(!claude_exists);
    assert!(!codex_exists);
}

#[tokio::test]
#[ignore]
#[serial]
async fn test_uninstall_mega_skill_global_scope() {
    let temp_dir = TempDir::new().unwrap();
    let base_path = temp_dir.path();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(base_path).unwrap();

    let skill = make_mega_skill(
        "superpowers",
        "https://github.com/obra/superpowers/tree/main/",
        "skills",
        "superpowers",
    );

    let client = GitHubClient::new();
    let cache = ArchiveCache::new();
    let tools = vec!["claude-code".to_string()];

    let results = install_mega_skill(
        &skill,
        "skills",
        "superpowers",
        &tools,
        Scope::Global,
        &client,
        &cache,
    )
    .await
    .unwrap();

    assert!(results[0].success);

    let global_path = dirs::home_dir()
        .unwrap()
        .join(".claude")
        .join("skills")
        .join("superpowers");
    assert!(global_path.exists());

    uninstall_skill("superpowers", &tools, Scope::Global);

    std::env::set_current_dir(&original_dir).unwrap();

    assert!(!global_path.exists());
}

#[test]
#[serial]
fn gsd_is_uninstalled_by_the_package_that_installed_it() {
    let dir = TempDir::new().unwrap();
    for file in [
        ".claude/get-shit-done/VERSION",
        ".codex/gsd-core/VERSION",
        ".pi/gsd-core/VERSION",
    ] {
        let path = dir.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "1").unwrap();
    }
    fs::create_dir_all(dir.path().join(".codex/get-shit-done")).unwrap();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    let commands: Vec<String> = ["claude-code", "codex", "pi", "cursor"]
        .into_iter()
        .flat_map(|tool| {
            crate::installer::npx_uninstall_commands("new", &[], "-u", tool, Scope::Project)
        })
        .map(|command| command.join(" "))
        .collect();
    std::env::set_current_dir(original_dir).unwrap();

    assert_eq!(
        commands,
        [
            "get-shit-done-cc@latest -u --claude --local",
            "new -u --codex --local",
            "new -u --pi --local",
        ]
    );
}

#[test]
#[serial]
fn copying_an_installed_skill_brings_its_bundled_files() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join(".claude/skills/gone");
    write_skill(&source, "gone");
    fs::create_dir_all(source.join("scripts/lib")).unwrap();
    fs::write(source.join("scripts/lib/run.sh"), "run").unwrap();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    let results = crate::installer::copy_installed_skill(
        "gone",
        "claude-code",
        &["cursor".to_string(), "pi".to_string()],
        Scope::Project,
    );
    std::env::set_current_dir(original_dir).unwrap();

    assert!(results.unwrap().iter().all(|r| r.success));
    for copy in [".cursor/skills/gone", ".pi/skills/pi-skills/gone"] {
        let copy = dir.path().join(copy);
        assert!(copy.join("SKILL.md").exists());
        assert_eq!(
            fs::read_to_string(copy.join("scripts/lib/run.sh")).unwrap(),
            "run"
        );
    }
    assert!(source.join("SKILL.md").exists());
}

#[test]
#[serial]
fn removing_another_npx_skill_deletes_its_folder_and_leaves_gsd() {
    let dir = TempDir::new().unwrap();
    let skill = dir.path().join(".claude/skills/ffmpeg-skill");
    write_skill(&skill, "ffmpeg-skill");
    let gsd = dir.path().join(".claude/get-shit-done");
    fs::create_dir_all(&gsd).unwrap();
    fs::write(gsd.join("VERSION"), "1").unwrap();

    let registry = crate::registry::load_builtin().unwrap();
    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    let results = crate::installer::uninstall_registry_skill(
        &registry,
        "ffmpeg-skill",
        &["claude-code".to_string()],
        Scope::Project,
    );
    std::env::set_current_dir(original_dir).unwrap();

    assert!(results[0].folder_deleted);
    assert!(!skill.exists());
    assert!(gsd.join("VERSION").exists());
}

#[test]
fn ffmpeg_skill_is_installed_into_the_skills_folder_of_each_tool() {
    let registry = crate::registry::load_builtin().unwrap();
    let Some(InstallAction::Npx { package, args, .. }) =
        &registry.get_skill("ffmpeg-skill").unwrap().install_action
    else {
        panic!("ffmpeg-skill has its own installer");
    };

    for (tool, folder) in [("codex", ".agents/skills"), ("pi", ".pi/skills/pi-skills")] {
        assert_eq!(
            crate::installer::npx_args(package, args, None, tool, Scope::Project).unwrap(),
            ["ffmpeg-skill", "setup", "--dir", folder]
        );
    }
}

#[test]
#[cfg(unix)]
#[serial]
fn copying_a_skill_follows_links_to_folders() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join(".claude/skills/linked");
    write_skill(&source, "linked");
    fs::create_dir_all(source.join("demos")).unwrap();
    fs::write(source.join("demos/a.txt"), "a").unwrap();
    fs::create_dir_all(source.join("workbench")).unwrap();
    std::os::unix::fs::symlink("../demos", source.join("workbench/demosrc")).unwrap();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    let results = crate::installer::copy_installed_skill(
        "linked",
        "claude-code",
        &["cursor".to_string()],
        Scope::Project,
    );
    std::env::set_current_dir(original_dir).unwrap();

    assert!(results.unwrap()[0].success);
    let copied = dir
        .path()
        .join(".cursor/skills/linked/workbench/demosrc/a.txt");
    assert_eq!(fs::read_to_string(copied).unwrap(), "a");
}

#[test]
#[serial]
fn bundles_get_a_manifest_that_lists_their_skills_for_claude_code_only() {
    let dir = TempDir::new().unwrap();
    let bundle = dir.path().join(".agents/skills/bundle");
    write_skill(&bundle.join("writing"), "writing");
    write_skill(&bundle.join("planning"), "planning");
    write_skill(&bundle.join("planning/parts/step"), "step");
    fs::create_dir_all(bundle.join("shared")).unwrap();
    let single = dir.path().join(".agents/skills/single");
    write_skill(&single, "single");
    write_skill(&single.join("part"), "part");

    let tools = ["claude-code".to_string(), "cursor".to_string()];
    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    for id in ["bundle", "single"] {
        crate::installer::copy_installed_skill(id, "codex", &tools, Scope::Project).unwrap();
    }
    std::env::set_current_dir(original_dir).unwrap();

    let manifest = |folder: &str| dir.path().join(folder).join(".claude-plugin/plugin.json");
    let content = fs::read_to_string(manifest(".claude/skills/bundle")).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&content).unwrap(),
        serde_json::json!({ "name": "bundle", "skills": ["./planning", "./writing"] })
    );
    assert!(!manifest(".claude/skills/single").exists());
    assert!(!manifest(".cursor/skills/bundle").exists());
}

#[test]
#[cfg(unix)]
#[serial]
fn a_failed_install_leaves_the_installed_copy_unchanged() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join(".claude/skills/demo");
    write_skill(&source, "demo");
    std::os::unix::fs::symlink("missing", source.join("unreadable")).unwrap();
    let installed = dir.path().join(".cursor/skills/demo");
    fs::create_dir_all(&installed).unwrap();
    fs::write(installed.join("SKILL.md"), "old").unwrap();

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    let copy = || {
        crate::installer::copy_installed_skill(
            "demo",
            "claude-code",
            &["cursor".to_string()],
            Scope::Project,
        )
        .unwrap()
        .remove(0)
    };
    let failed = copy();
    let after_failure = fs::read_to_string(installed.join("SKILL.md")).unwrap();
    fs::remove_file(source.join("unreadable")).unwrap();
    let retried = copy();
    std::env::set_current_dir(original_dir).unwrap();

    assert!(!failed.success);
    assert_eq!(after_failure, "old");
    assert!(retried.success);
    assert_ne!(
        fs::read_to_string(installed.join("SKILL.md")).unwrap(),
        "old"
    );
    let folders = fs::read_dir(dir.path().join(".cursor/skills")).unwrap();
    assert_eq!(folders.count(), 1);
}
