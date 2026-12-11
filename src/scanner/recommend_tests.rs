#[cfg(test)]
mod tests {
    use crate::models::Curation;
    use crate::scanner::recommend;
    use std::fs;

    fn curation() -> Curation {
        toml::from_str(
            r#"
default = ["grilling"]
exclude = []
groups = []

[detect]
improve-react = ["dep:react"]
cloudflare-deploy = ["file:wrangler.toml"]
jupyter-notebook = ["ext:ipynb"]
git-guardrails-claude-code = ["tool:claude-code"]
grilling = ["dep:react"]
"#,
        )
        .unwrap()
    }

    #[test]
    fn recommends_defaults_and_skills_whose_rules_match() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("package.json"),
            r#"{"dependencies":{"react-dom":"19"},"devDependencies":{"react":"19"}}"#,
        )
        .unwrap();
        fs::create_dir_all(dir.path().join("node_modules/pkg")).unwrap();
        fs::write(dir.path().join("node_modules/pkg/demo.ipynb"), "{}").unwrap();

        let reasons = recommend(dir.path(), &curation(), &["codex".to_string()]);

        assert_eq!(reasons["grilling"], "default workflow");
        assert_eq!(reasons["improve-react"], "react in package.json");
        assert_eq!(reasons.len(), 2, "{reasons:?}");
    }

    #[test]
    fn file_extension_and_tool_rules_match() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("wrangler.toml"), "").unwrap();
        fs::create_dir_all(dir.path().join("notebooks/2026")).unwrap();
        fs::write(dir.path().join("notebooks/2026/eda.ipynb"), "{}").unwrap();

        let reasons = recommend(dir.path(), &curation(), &["claude-code".to_string()]);

        assert_eq!(reasons["cloudflare-deploy"], "wrangler.toml found");
        assert_eq!(reasons["jupyter-notebook"], ".ipynb files found");
        assert_eq!(reasons["git-guardrails-claude-code"], "uses claude-code");
        assert!(!reasons.contains_key("improve-react"));
    }
}
