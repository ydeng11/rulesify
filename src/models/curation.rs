use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Deserialize)]
pub struct Curation {
    pub default: Vec<String>,
    pub exclude: Vec<String>,
    pub groups: Vec<SkillGroup>,
    #[serde(default)]
    pub detect: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SkillGroup {
    pub name: String,
    pub skills: Vec<String>,
}

impl Curation {
    pub fn is_excluded(&self, id: &str) -> bool {
        self.exclude.iter().any(|e| e == id)
    }

    pub fn group_of(&self) -> HashMap<String, String> {
        self.groups
            .iter()
            .flat_map(|g| g.skills.iter().map(|s| (s.clone(), g.name.clone())))
            .collect()
    }

    pub fn group_names(&self) -> Vec<String> {
        self.groups.iter().map(|g| g.name.clone()).collect()
    }
}
