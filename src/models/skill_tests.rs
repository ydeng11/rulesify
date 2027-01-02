#[cfg(test)]
mod tests {
    use crate::models::{InstallAction, Skill};

    #[test]
    fn test_skill_with_new_fields() {
        let skill = Skill {
            name: "TDD".to_string(),
            description: "Test driven development".to_string(),
            source_url: "https://github.com/mattpoclock/skills/tree/main/tdd".to_string(),
            stars: 1500,
            commit_sha: "abc123def".to_string(),
            context_size: 2400,
            domain: "development".to_string(),
            last_updated: "2026-04-10".to_string(),
            tags: vec!["testing".to_string()],
            install_action: Some(InstallAction::Copy {
                folder: "tdd".to_string(),
            }),
            is_mega_skill: false,
            dependencies: Vec::new(),
        };
        assert_eq!(skill.stars, 1500);
        assert!(skill.install_action.unwrap().is_simple());
        assert!(!skill.is_mega_skill);
    }

    #[test]
    fn test_mega_skill() {
        let skill = Skill {
            name: "superpowers".to_string(),
            description: "Complete software development methodology for coding agents".to_string(),
            source_url: "https://github.com/obra/superpowers/tree/main/skills".to_string(),
            stars: 160000,
            commit_sha: String::new(),
            context_size: 0,
            domain: "development".to_string(),
            last_updated: "2026-04-20".to_string(),
            tags: vec!["mega-skill".to_string(), "workflow".to_string()],
            install_action: Some(InstallAction::mega_skill_copy("skills", "superpowers")),
            is_mega_skill: true,
            dependencies: Vec::new(),
        };
        assert!(skill.is_mega_skill);
        assert!(skill.install_action.unwrap().is_mega_skill_copy());
    }

    #[test]
    fn test_mega_skill_serialization() {
        let skill = Skill {
            name: "gsd".to_string(),
            description: "Get Shit Done project management system".to_string(),
            source_url: "https://github.com/gsd-build/get-shit-done".to_string(),
            stars: 200,
            commit_sha: String::new(),
            context_size: 0,
            domain: "development".to_string(),
            last_updated: "2026-04-20".to_string(),
            tags: vec!["mega-skill".to_string()],
            install_action: Some(InstallAction::Npx {
                package: "get-shit-done-cc".to_string(),
                args: vec!["@latest".to_string()],
                uninstall_flag: None,
            }),
            is_mega_skill: true,
            dependencies: Vec::new(),
        };

        let serialized = serde_json::to_string(&skill).unwrap();
        assert!(serialized.contains("is_mega_skill"));
        assert!(serialized.contains("true"));
        assert!(serialized.contains("npx"));

        let deserialized: Skill = serde_json::from_str(&serialized).unwrap();
        assert!(deserialized.is_mega_skill);
    }

    #[test]
    fn folder_url_points_at_the_folder_that_gets_installed() {
        let registry = crate::registry::load_builtin().unwrap();
        for (id, expected) in [
            (
                "superpowers",
                "https://github.com/obra/superpowers/tree/main/skills",
            ),
            (
                "youtube-agent-skill",
                "https://github.com/Jakeschincariol/youtube-agent-skill/tree/main/skills",
            ),
            (
                "openai-pdf",
                "https://github.com/openai/skills/tree/main/skills/.curated/pdf",
            ),
        ] {
            assert_eq!(registry.get_skill(id).unwrap().folder_url(), expected);
        }
    }
}
