use crate::models::{Curation, Registry};
use crate::utils::Result;

pub fn load_builtin() -> Result<Registry> {
    let content = include_str!("../../registry.toml");
    let registry: Registry = toml::from_str(content)?;
    Ok(registry)
}

pub fn load_curation() -> Result<Curation> {
    let content = include_str!("../../curation.toml");
    Ok(toml::from_str(content)?)
}
