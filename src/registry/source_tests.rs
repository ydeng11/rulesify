#[cfg(test)]
mod tests {
    use crate::registry::SourceRepo;

    #[test]
    fn test_all_sources() {
        let sources = SourceRepo::all();
        assert!(sources.len() >= 13);
    }

    #[test]
    fn test_source_properties() {
        let anthropic = SourceRepo::AnthropicSkills;
        assert_eq!(anthropic.owner(), "anthropics");
        assert_eq!(anthropic.repo(), "skills");
        assert_eq!(anthropic.branch(), "main");
        assert_eq!(anthropic.skill_pattern(), "skills/*/SKILL.md");
        assert!(!anthropic.is_mega_skill_collection());
    }

    #[test]
    fn test_mega_skill_sources() {
        let superpowers = SourceRepo::ObraSuperpowers;
        assert!(superpowers.is_mega_skill_collection());
        assert_eq!(superpowers.owner(), "obra");
        assert_eq!(superpowers.repo(), "superpowers");
        assert_eq!(superpowers.skill_pattern(), "");
        assert_eq!(superpowers.mega_skill_source_folder(), "skills");
        assert_eq!(superpowers.mega_skill_dest_name(), "superpowers");

        let gsd = SourceRepo::GsdSkills;
        assert!(gsd.is_mega_skill_collection());
        assert_eq!(gsd.owner(), "gsd-build");
        assert_eq!(gsd.repo(), "get-shit-done");
        assert_eq!(gsd.mega_skill_dest_name(), "gsd");

        let impeccable = SourceRepo::PbakausImpeccable;
        assert!(!impeccable.is_mega_skill_collection());
        assert_eq!(impeccable.owner(), "pbakaus");
        assert_eq!(impeccable.repo(), "impeccable");
        assert!(impeccable.matches_pattern(".claude/skills/impeccable/SKILL.md"));
        assert!(!impeccable.matches_pattern(".cursor/skills/impeccable/SKILL.md"));
        assert_eq!(
            impeccable.parse_skill_folder(".claude/skills/impeccable/SKILL.md"),
            Some(".claude/skills/impeccable".to_string())
        );

        let uncodixfy = SourceRepo::CyxzdevUncodixfy;
        assert!(uncodixfy.is_mega_skill_collection());
        assert_eq!(uncodixfy.owner(), "cyxzdev");
        assert_eq!(uncodixfy.repo(), "Uncodixfy");
        assert_eq!(uncodixfy.skill_pattern(), "SKILL.md");
        assert_eq!(uncodixfy.mega_skill_source_folder(), ".");
        assert_eq!(uncodixfy.mega_skill_dest_name(), "uncodixfy");

        let taste = SourceRepo::LeonxlnxTasteSkill;
        assert!(taste.is_mega_skill_collection());
        assert_eq!(taste.owner(), "Leonxlnx");
        assert_eq!(taste.repo(), "taste-skill");
        assert_eq!(taste.skill_pattern(), "");
        assert_eq!(taste.mega_skill_source_folder(), "skills");
        assert_eq!(taste.mega_skill_dest_name(), "taste-skill");
    }

    #[test]
    fn test_parse_skill_id() {
        let anthropic = SourceRepo::AnthropicSkills;
        let id = anthropic.parse_skill_id("skills/tdd/SKILL.md");
        assert_eq!(id, Some("tdd".to_string()));

        let agentskills = SourceRepo::Agentskills;
        let id = agentskills.parse_skill_id("skills/consult-advisor/SKILL.md");
        assert_eq!(id, Some("consult-advisor".to_string()));

        let mattpocock = SourceRepo::MattPocockSkills;
        let id = mattpocock.parse_skill_id("skills/productivity/caveman/SKILL.md");
        assert_eq!(id, Some("caveman".to_string()));

        let openai = SourceRepo::OpenAISkillsCurated;
        let id = openai.parse_skill_id("skills/.curated/gh-fix-ci/SKILL.md");
        assert_eq!(id, Some("gh-fix-ci".to_string()));

        let impeccable = SourceRepo::PbakausImpeccable;
        let id = impeccable.parse_skill_id(".claude/skills/impeccable/SKILL.md");
        assert_eq!(id, Some("impeccable".to_string()));

        let uncodixfy = SourceRepo::CyxzdevUncodixfy;
        let id = uncodixfy.parse_skill_id("SKILL.md");
        assert_eq!(id, Some("uncodixfy".to_string()));
    }

    #[test]
    fn openai_sources_only_match_their_own_folder() {
        let curated = SourceRepo::OpenAISkillsCurated;
        assert!(curated.matches_pattern("skills/.curated/linear/SKILL.md"));
        assert!(!curated.matches_pattern("skills/.system/openai-docs/SKILL.md"));
        assert!(
            SourceRepo::OpenAISkillsSystem.matches_pattern("skills/.system/openai-docs/SKILL.md")
        );
        assert!(SourceRepo::MattPocockSkills.matches_pattern("skills/engineering/tdd/SKILL.md"));
    }

    #[test]
    fn nested_skill_ids_use_the_folder_containing_skill_md() {
        let minimax = SourceRepo::MiniMaxSkills;
        assert_eq!(
            minimax.parse_skill_id("plugins/pptx-plugin/skills/slide-making-skill/SKILL.md"),
            Some("slide-making-skill".to_string())
        );
        assert_eq!(
            minimax.parse_skill_id("plugins/pptx-plugin/skills/color-font-skill/SKILL.md"),
            Some("color-font-skill".to_string())
        );
        assert_eq!(
            minimax.parse_skill_id(".claude/skills/pr-review/SKILL.md"),
            Some("pr-review".to_string())
        );
    }

    #[test]
    fn test_parse_skill_folder() {
        let anthropic = SourceRepo::AnthropicSkills;
        let folder = anthropic.parse_skill_folder("skills/tdd/SKILL.md");
        assert_eq!(folder, Some("skills/tdd".to_string()));

        let mattpocock = SourceRepo::MattPocockSkills;
        let folder = mattpocock.parse_skill_folder("skills/productivity/caveman/SKILL.md");
        assert_eq!(folder, Some("skills/productivity/caveman".to_string()));

        let no_folder = anthropic.parse_skill_folder("skills/tdd/README.md");
        assert_eq!(no_folder, None);
    }

    #[test]
    fn test_excluded_paths() {
        let mattpocock = SourceRepo::MattPocockSkills;
        assert_eq!(
            mattpocock.excluded_paths(),
            &["skills/deprecated/", "skills/in-progress/"]
        );

        let anthropic = SourceRepo::AnthropicSkills;
        assert!(anthropic.excluded_paths().is_empty());

        let superpowers = SourceRepo::ObraSuperpowers;
        assert!(superpowers.excluded_paths().is_empty());
    }

    #[test]
    fn test_mega_skill_sources_parse_none() {
        let superpowers = SourceRepo::ObraSuperpowers;
        assert_eq!(
            superpowers.parse_skill_id("skills/brainstorming/SKILL.md"),
            None
        );

        let gsd = SourceRepo::GsdSkills;
        assert_eq!(gsd.parse_skill_id("commands/debug/SKILL.md"), None);

        let uncodixfy = SourceRepo::CyxzdevUncodixfy;
        assert_eq!(uncodixfy.parse_skill_id("subdir/SKILL.md"), None);
        assert_eq!(uncodixfy.parse_skill_id("README.md"), None);
    }

    #[test]
    fn test_agentskills_source_properties() {
        let agentskills = SourceRepo::Agentskills;
        assert_eq!(agentskills.owner(), "ydeng11");
        assert_eq!(agentskills.repo(), "agentskills");
        assert_eq!(agentskills.branch(), "main");
        assert_eq!(agentskills.skill_pattern(), "skills/*/SKILL.md");
        assert!(!agentskills.is_mega_skill_collection());
        assert!(agentskills.matches_pattern("skills/consult-advisor/SKILL.md"));
        assert!(!agentskills.matches_pattern("skills/consult-advisor/README.md"));
        assert_eq!(
            agentskills.parse_skill_folder("skills/consult-advisor/SKILL.md"),
            Some("skills/consult-advisor".to_string())
        );
    }

    #[test]
    fn test_source_url_for_uses_repo_name() {
        let agentskills = SourceRepo::Agentskills;
        assert_eq!(
            agentskills.source_url_for("skills/consult-advisor"),
            "https://github.com/ydeng11/agentskills/tree/main/skills/consult-advisor"
        );

        let mattpocock = SourceRepo::MattPocockSkills;
        assert_eq!(
            mattpocock.source_url_for("skills/deprecated/qa"),
            "https://github.com/mattpocock/skills/tree/main/skills/deprecated/qa"
        );
    }
}
