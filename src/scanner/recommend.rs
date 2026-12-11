use crate::models::Curation;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use walkdir::WalkDir;

const SKIPPED_DIRS: &[&str] = &["node_modules", "target", ".git", "dist", "build", ".venv"];

pub fn recommend(path: &Path, curation: &Curation, tools: &[String]) -> BTreeMap<String, String> {
    let project = Project::scan(path, tools);
    let mut reasons: BTreeMap<String, String> = curation
        .default
        .iter()
        .map(|id| (id.clone(), "default workflow".to_string()))
        .collect();

    for (id, rules) in &curation.detect {
        if reasons.contains_key(id) {
            continue;
        }
        if let Some(reason) = rules.iter().find_map(|rule| project.matches(rule)) {
            reasons.insert(id.clone(), reason);
        }
    }

    reasons
}

struct Project<'a> {
    root: &'a Path,
    dependencies: HashSet<String>,
    extensions: HashSet<String>,
    tools: &'a [String],
}

impl<'a> Project<'a> {
    fn scan(root: &'a Path, tools: &'a [String]) -> Self {
        Self {
            root,
            dependencies: package_dependencies(root),
            extensions: file_extensions(root),
            tools,
        }
    }

    fn matches(&self, rule: &str) -> Option<String> {
        let (kind, value) = rule.split_once(':')?;
        let matched = match kind {
            "dep" => self.dependencies.contains(value),
            "file" => self.root.join(value).exists(),
            "ext" => self.extensions.contains(value),
            "tool" => self.tools.iter().any(|t| t == value),
            _ => false,
        };
        matched.then(|| match kind {
            "dep" => format!("{} in package.json", value),
            "file" => format!("{} found", value),
            "ext" => format!(".{} files found", value),
            _ => format!("uses {}", value),
        })
    }
}

fn package_dependencies(root: &Path) -> HashSet<String> {
    let Ok(content) = std::fs::read_to_string(root.join("package.json")) else {
        return HashSet::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) else {
        return HashSet::new();
    };
    ["dependencies", "devDependencies"]
        .iter()
        .filter_map(|key| json.get(key)?.as_object())
        .flat_map(|deps| deps.keys().cloned())
        .collect()
}

fn file_extensions(root: &Path) -> HashSet<String> {
    WalkDir::new(root)
        .max_depth(4)
        .into_iter()
        .filter_entry(|e| {
            !e.file_name()
                .to_str()
                .is_some_and(|name| SKIPPED_DIRS.contains(&name))
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| Some(e.path().extension()?.to_str()?.to_string()))
        .collect()
}
