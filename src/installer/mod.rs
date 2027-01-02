pub mod executor;
pub mod instructions;
pub mod tool_paths;

#[cfg(test)]
mod executor_tests;
#[cfg(test)]
mod instructions_tests;
#[cfg(test)]
mod tool_paths_tests;

pub use executor::{
    add_claude_manifest, copy_installed_skill, execute_npx_install, install_mega_skill,
    install_registry_skill, install_skill, npx_args, npx_uninstall_commands, parse_source_url,
    print_install_summary, print_uninstall_summary, uninstall_registry_skill, uninstall_skill,
    InstallResult, UninstallResult,
};
pub use instructions::{
    generate_install_instructions, generate_instructions, generate_uninstall_instructions,
    generate_uninstall_instructions_batch, official_plugin_note,
};
pub use tool_paths::{get_skill_folder, get_skill_path};

/// Given a list of tools, returns `(physical_install_tools, covered_tools)`.
///
/// Pi reads the `.agents/skills` folders that Codex skills are installed to, so a
/// separate Pi copy would be a duplicate. With `codex` selected, Pi is returned as
/// a covered tool instead, and the caller records it as covered. Pi does not read
/// the folders of the other tools.
///
/// gsd is the exception: its installer writes a separate Pi version, which Pi
/// prefers over the Codex version it can find in `~/.agents/skills`.
pub fn resolve_pi_coverage(skill_id: &str, tools: &[String]) -> (Vec<String>, Vec<String>) {
    let selected = |tool: &str| tools.iter().any(|t| t == tool);
    if skill_id == "gsd" || !selected("pi") || !selected("codex") {
        return (tools.to_vec(), vec![]);
    }

    let physical = tools.iter().filter(|t| *t != "pi").cloned().collect();
    (physical, vec!["pi".to_string()])
}

#[cfg(test)]
mod mod_tests {
    use super::*;

    #[test]
    fn test_no_pi_no_coverage() {
        let tools = vec!["codex".to_string(), "claude-code".to_string()];
        let (physical, covered) = resolve_pi_coverage("tdd", &tools);
        assert_eq!(physical.len(), 2);
        assert!(covered.is_empty());
    }

    #[test]
    fn test_pi_only_installs_normally() {
        let tools = vec!["pi".to_string()];
        let (physical, covered) = resolve_pi_coverage("tdd", &tools);
        assert_eq!(physical, vec!["pi".to_string()]);
        assert!(covered.is_empty());
    }

    #[test]
    fn test_pi_and_codex_skips_pi() {
        let tools = vec!["codex".to_string(), "pi".to_string()];
        let (physical, covered) = resolve_pi_coverage("tdd", &tools);
        assert_eq!(physical, vec!["codex".to_string()]);
        assert_eq!(covered, vec!["pi".to_string()]);
    }

    #[test]
    fn test_gsd_installs_for_pi_alongside_other_agents() {
        let tools = vec!["codex".to_string(), "pi".to_string()];
        let (physical, covered) = resolve_pi_coverage("gsd", &tools);
        assert_eq!(physical, tools);
        assert!(covered.is_empty());
    }

    #[test]
    fn test_pi_and_multiple_agents_skips_pi() {
        let tools = vec![
            "codex".to_string(),
            "claude-code".to_string(),
            "cursor".to_string(),
            "pi".to_string(),
        ];
        let (physical, covered) = resolve_pi_coverage("tdd", &tools);
        assert_eq!(
            physical,
            vec![
                "codex".to_string(),
                "claude-code".to_string(),
                "cursor".to_string(),
            ]
        );
        assert_eq!(covered, vec!["pi".to_string()]);
    }

    #[test]
    fn test_pi_installs_when_codex_is_not_selected() {
        let tools: Vec<String> = ["claude-code", "cursor", "opencode", "pi"]
            .map(str::to_string)
            .to_vec();
        let (physical, covered) = resolve_pi_coverage("tdd", &tools);
        assert_eq!(physical, tools);
        assert!(covered.is_empty());
    }

    #[test]
    fn test_empty_tools() {
        let tools: Vec<String> = vec![];
        let (physical, covered) = resolve_pi_coverage("tdd", &tools);
        assert!(physical.is_empty());
        assert!(covered.is_empty());
    }
}
