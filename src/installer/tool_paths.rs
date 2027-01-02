use crate::models::Scope;
use std::path::PathBuf;

pub fn skills_base_path(tool: &str, scope: Scope) -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("~"));

    match tool {
        "claude-code" => match scope {
            Scope::Project => PathBuf::from(".claude/skills"),
            Scope::Global => home.join(".claude/skills"),
        },
        "codex" => match scope {
            Scope::Project => PathBuf::from(".agents/skills"),
            Scope::Global => home.join(".agents/skills"),
        },
        "cursor" => match scope {
            Scope::Project => PathBuf::from(".cursor/skills"),
            Scope::Global => home.join(".cursor/skills"),
        },
        "opencode" => match scope {
            Scope::Project => PathBuf::from(".opencode/skills"),
            Scope::Global => home.join(".config/opencode/skills"),
        },
        "pi" => match scope {
            Scope::Project => PathBuf::from(".pi/skills/pi-skills"),
            Scope::Global => home.join(".pi/agent/skills/pi-skills"),
        },
        _ => match scope {
            Scope::Project => PathBuf::from(".agents/skills"),
            Scope::Global => home.join(".agents/skills"),
        },
    }
}

pub fn get_skill_path(tool: &str, scope: Scope, skill_name: &str) -> PathBuf {
    skills_base_path(tool, scope)
        .join(skill_name)
        .join("SKILL.md")
}

pub fn get_skill_folder(tool: &str, scope: Scope, skill_name: &str) -> PathBuf {
    skills_base_path(tool, scope).join(skill_name)
}

/// Checks for a gsd install by the folder its installer creates: `gsd-core`, or
/// `get-shit-done` for the older package. Upgrading leaves the older folder empty.
pub fn has_gsd(tool: &str, scope: Scope, folder: &str) -> bool {
    let config_dir = match (tool, scope) {
        ("claude-code", _) => ".claude",
        ("codex", _) => ".codex",
        ("cursor", _) => ".cursor",
        ("opencode", Scope::Project) => ".opencode",
        ("opencode", Scope::Global) => ".config/opencode",
        ("pi", Scope::Project) => ".pi",
        ("pi", Scope::Global) => ".pi/agent",
        _ => return false,
    };
    let base = match scope {
        Scope::Project => PathBuf::new(),
        Scope::Global => dirs::home_dir().unwrap_or_default(),
    };
    base.join(config_dir).join(folder).join("VERSION").exists()
}
