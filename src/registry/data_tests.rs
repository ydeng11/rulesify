#[cfg(test)]
mod tests {
    use crate::models::InstallAction;
    use crate::registry::load_builtin;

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
            Some(InstallAction::Npx { package, args, .. }) if package == "ffmpeg-skill" && args == ["setup"]
        ));
        assert!(matches!(
            action("video-shotcraft"),
            Some(InstallAction::Command { value }) if value == "npx skills add Vincentwei1021/video-shotcraft"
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
    fn test_filter_by_domain() {
        let registry = load_builtin().unwrap();
        let filtered = registry.filter_by_domain("development");
        assert!(!filtered.is_empty());

        for (_, skill) in filtered {
            assert_eq!(skill.domain, "development");
        }
    }
}
