#[cfg(test)]
mod tests {
    use crate::models::{Domain, InstallAction};
    use crate::registry::{load_builtin, load_curation};

    #[test]
    fn test_load_builtin() {
        let registry = load_builtin().unwrap();
        assert!(!registry.skills.is_empty());
        assert_eq!(registry.version, 1);
    }

    #[test]
    fn test_skill_exists() {
        let registry = load_builtin().unwrap();
        assert!(registry.get_skill("superpowers").is_some());
    }

    #[test]
    fn curated_skills_install_from_pinned_upstream_folders() {
        let registry = load_builtin().unwrap();

        for (id, repo, folder) in [
            (
                "diagram-design",
                "cathrynlavery/diagram-design",
                "skills/diagram-design",
            ),
            (
                "vercel-react-best-practices",
                "vercel-labs/agent-skills",
                "skills/react-best-practices",
            ),
            ("xlsx", "anthropics/skills", "skills/xlsx"),
            (
                "agent-browser",
                "vercel-labs/agent-browser",
                "skills/agent-browser",
            ),
            (
                "impeccable",
                "pbakaus/impeccable",
                ".claude/skills/impeccable",
            ),
            (
                "ui-ux-pro-max",
                "nextlevelbuilder/ui-ux-pro-max-skill",
                ".claude/skills/ui-ux-pro-max",
            ),
            (
                "interface-design",
                "Dammyjay93/interface-design",
                ".claude/skills/interface-design",
            ),
            ("better-ui", "jakubkrehel/skills", "skills/better-ui"),
            (
                "improve-animations",
                "emilkowalski/skills",
                "skills/improve-animations",
            ),
            ("improve-ui", "ibelick/skills", "skills/improve-ui"),
            (
                "interaction-design",
                "wshobson/agents",
                "plugins/ui-design/skills/interaction-design",
            ),
            (
                "frontend-ui-engineering",
                "addyosmani/agent-skills",
                "skills/frontend-ui-engineering",
            ),
            (
                "improve-react",
                "millionco/react-doctor",
                "skills/improve-react",
            ),
            ("improve", "shadcn/improve", "skills/improve"),
            (
                "3d-high-poly-models",
                "MengTo/Skills",
                "agent-skills/3d/3d-high-poly-models",
            ),
            (
                "3d-modular-buildings",
                "MengTo/Skills",
                "agent-skills/3d/3d-modular-buildings",
            ),
            (
                "model-procedural-3d-cars",
                "MengTo/Skills",
                "agent-skills/game-development/model-procedural-3d-cars",
            ),
            (
                "rig-modular-characters",
                "MengTo/Skills",
                "agent-skills/3d/rig-modular-characters",
            ),
            (
                "build-rigged-game-assets",
                "MengTo/Skills",
                "agent-skills/game-development/build-rigged-game-assets",
            ),
            (
                "3d-high-resolution-textures",
                "MengTo/Skills",
                "agent-skills/3d/3d-high-resolution-textures",
            ),
            (
                "3d-wood-material",
                "MengTo/Skills",
                "agent-skills/3d/3d-wood-material",
            ),
            (
                "3d-metal-material",
                "MengTo/Skills",
                "agent-skills/3d/3d-metal-material",
            ),
            (
                "threejs-towers",
                "MengTo/Skills",
                "agent-skills/web-design/threejs-towers",
            ),
            (
                "hyperframes",
                "heygen-com/hyperframes",
                "skills/hyperframes",
            ),
            ("brag", "latent-spaces/brag", "skills/brag"),
            (
                "remotion-best-practices",
                "remotion-dev/skills",
                "skills/remotion-best-practices",
            ),
            (
                "directing-stickman-videos",
                "kaomei/stickman-video-director",
                "skills/directing-stickman-videos",
            ),
            ("postiz", "gitroomhq/postiz-agent", "skills/postiz"),
            (
                "content-repurposing",
                "ScrapeCreators/social-media-research-skills",
                "skills/content-repurposing",
            ),
        ] {
            let skill = registry
                .get_skill(id)
                .unwrap_or_else(|| panic!("Missing {id}"));
            assert_eq!(skill.name, id);
            assert_eq!(
                skill.source_url,
                format!("https://github.com/{repo}/tree/main/{folder}")
            );
            assert!(
                matches!(&skill.install_action, Some(InstallAction::Copy { folder: source }) if source == folder)
            );
            assert_eq!(skill.commit_sha.len(), 40, "{id} must pin a commit");
            assert!(skill
                .commit_sha
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit()));
        }
    }

    #[test]
    fn whole_repo_skills_install_with_their_own_tooling() {
        let registry = load_builtin().unwrap();
        let action = |id: &str| {
            registry
                .get_skill(id)
                .unwrap_or_else(|| panic!("Missing {id}"))
                .install_action
                .clone()
        };

        assert!(matches!(
            action("ffmpeg-skill"),
            Some(InstallAction::Npx { package, args, .. }) if package == "ffmpeg-skill" && args == ["setup", "--dir", "{skills_dir}"]
        ));
        assert!(matches!(
            action("video-shotcraft"),
            Some(InstallAction::Copy { folder }) if folder == "."
        ));
        for (id, source) in [
            ("linkedin-skills", ".codex-marketplace/linkedin-skills"),
            ("youtube-agent-skill", "skills"),
        ] {
            assert!(matches!(
                action(id),
                Some(InstallAction::MegaSkillCopy { source_folder, dest_name })
                    if source_folder == source && dest_name == id
            ));
        }
    }

    #[test]
    fn bundles_point_at_the_repo_root_and_pin_a_commit() {
        for (id, skill) in &load_builtin().unwrap().skills {
            if let Some(InstallAction::MegaSkillCopy { .. }) = &skill.install_action {
                let source = crate::installer::parse_source_url(&skill.source_url).unwrap();
                assert_eq!(source.folder, "", "{id} repeats its source_folder");
                assert_eq!(skill.commit_sha.len(), 40, "{id} would never be updated");
            }
        }
    }

    #[test]
    fn test_filter_by_domain() {
        let registry = load_builtin().unwrap();
        let filtered = registry.filter_by_domain("development");
        assert!(!filtered.is_empty());

        for (_, skill) in filtered {
            assert_eq!(skill.domain, "development");
        }
    }

    #[test]
    fn every_skill_has_a_known_domain() {
        let registry = load_builtin().unwrap();
        let unknown: Vec<_> = registry
            .skills
            .iter()
            .filter(|(_, skill)| skill.domain.parse::<Domain>().is_err())
            .map(|(id, skill)| format!("{} ({:?})", id, skill.domain))
            .collect();

        assert!(unknown.is_empty(), "unknown domains: {:?}", unknown);
    }

    #[test]
    fn curation_is_consistent_with_the_registry() {
        let registry = load_builtin().unwrap();
        let curation = load_curation().unwrap();
        let group_of = curation.group_of();

        let listed_but_excluded: Vec<_> = registry
            .skills
            .keys()
            .filter(|id| curation.is_excluded(id))
            .collect();
        assert!(listed_but_excluded.is_empty(), "{listed_but_excluded:?}");

        let grouped_and_excluded: Vec<_> = group_of
            .keys()
            .filter(|id| curation.is_excluded(id))
            .collect();
        assert!(grouped_and_excluded.is_empty(), "{grouped_and_excluded:?}");

        let recommended_but_hidden: Vec<_> = curation
            .detect
            .keys()
            .filter(|id| !group_of.contains_key(*id))
            .collect();
        assert!(
            recommended_but_hidden.is_empty(),
            "{recommended_but_hidden:?}"
        );

        let bad_rules: Vec<_> = curation
            .detect
            .values()
            .flatten()
            .filter(|rule| {
                !matches!(rule.split_once(':'), Some(("dep" | "file" | "ext" | "tool", v)) if !v.is_empty())
            })
            .collect();
        assert!(bad_rules.is_empty(), "{bad_rules:?}");
    }
}
