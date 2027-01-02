use anyhow::Result;
use clap::Parser;
use rulesify::{
    llm::{Classifier, SkillClassification},
    models::{Curation, InstallAction, Registry, Skill, SkillMetadata},
    registry::{
        github::PathCommit, load_curation, GitHubClient, RegistryGenerator, SkillParser, SourceRepo,
    },
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

#[derive(Parser, Debug)]
#[command(name = "update-registry")]
#[command(about = "Update skill registry from GitHub sources")]
struct Args {
    #[arg(
        long,
        help = "Force re-classification of all skills (ignore cached domain/tags)"
    )]
    force: bool,

    #[arg(short, long, help = "Enable verbose/debug logging")]
    verbose: bool,
}

async fn fetch_skill(
    client: &GitHubClient,
    source: SourceRepo,
    path: &str,
    stars: u32,
) -> Result<SkillMetadata> {
    let content = client
        .fetch_file(source.owner(), source.repo(), path)
        .await?;
    let parsed = SkillParser::parse(&content)?;
    let skill_id = source.parse_skill_id(path).unwrap_or("unknown".into());
    let context_size = SkillParser::estimate_context_size(&content);
    let folder = source.parse_skill_folder(path).unwrap_or_default();

    let source_url = source.source_url_for(&folder);

    let commit = client
        .fetch_commit_for_path(source.owner(), source.repo(), &folder)
        .await?;

    Ok(SkillMetadata {
        skill_id,
        name: parsed.name,
        description: parsed.description,
        source_repo: source.full_name(),
        source_folder: folder.clone(),
        source_url,
        commit_sha: commit.sha,
        tags: parsed.tags,
        stars,
        context_size,
        domain: String::new(),
        last_updated: commit_date(commit.date.as_ref()),
        install_action: InstallAction::Copy { folder },
        is_mega_skill: parsed.is_mega_skill,
        dependencies: Vec::new(),
    })
}

fn commit_date(date: Option<&chrono::DateTime<chrono::Utc>>) -> String {
    date.copied()
        .unwrap_or_else(chrono::Utc::now)
        .format("%Y-%m-%d")
        .to_string()
}

fn get_hardcoded_mega_skill_stars(source: SourceRepo) -> Option<u32> {
    match source {
        SourceRepo::ObraSuperpowers => Some(166_899),
        SourceRepo::ObraSuperpowersLab => Some(302),
        SourceRepo::GsdSkills => Some(12_740),
        _ => None,
    }
}

fn create_synthetic_mega_skill(
    source: SourceRepo,
    stars: u32,
    commit: Option<PathCommit>,
) -> SkillMetadata {
    let skill_id = source.mega_skill_dest_name().to_string();
    let source_folder = source.mega_skill_source_folder();
    let source_url = format!(
        "https://github.com/{}/tree/{}/",
        source.full_name(),
        source.branch()
    );

    let stars = if stars == 0 {
        get_hardcoded_mega_skill_stars(source).unwrap_or(1000)
    } else {
        stars
    };

    let (description, install_action, dependencies) = match source {
        SourceRepo::ObraSuperpowers => (
            "Complete software development methodology for coding agents - brainstorming, test-driven development, systematic debugging, writing plans, executing plans, and more. Installs the skills only. In most tools, the official plugin also tells the agent to use them in every session.".to_string(),
            InstallAction::mega_skill_copy("skills", "superpowers"),
            Vec::new(),
        ),
        SourceRepo::ObraSuperpowersLab => (
            "Experimental skills for Claude Code Superpowers - finding-duplicate-functions, mcp-cli, using-tmux-for-interactive-commands, windows-vm. Under active development.".to_string(),
            InstallAction::mega_skill_copy("skills", "superpowers-lab"),
            Vec::new(),
        ),
        SourceRepo::GsdSkills => (
            "GSD Core - Spec-driven development system that takes coding agents from plan to verified ship, with context engineering and meta-prompting. Continues Get Shit Done.".to_string(),
            InstallAction::Npx {
                package: "@opengsd/gsd-core@latest".to_string(),
                args: Vec::new(),
                uninstall_flag: None,
            },
            vec!["node>=24".to_string(), "npx".to_string()],
        ),
        SourceRepo::LeonxlnxTasteSkill => (
            "Taste-Skill - gives your AI good taste. Stops the AI from generating boring, generic slop. Collection of skills for image generation, minimalism, output quality, and taste-aware prompting.".to_string(),
            InstallAction::mega_skill_copy("skills", "taste-skill"),
            Vec::new(),
        ),
        _ => (
            "Mega-skill collection".to_string(),
            InstallAction::mega_skill_copy(source_folder, &skill_id),
            Vec::new(),
        ),
    };

    SkillMetadata {
        skill_id: skill_id.clone(),
        name: skill_id,
        description,
        source_repo: source.full_name(),
        source_folder: source_folder.to_string(),
        source_url,
        last_updated: commit_date(commit.as_ref().and_then(|c| c.date.as_ref())),
        commit_sha: commit.map(|c| c.sha).unwrap_or_default(),
        tags: vec!["mega-skill".to_string()],
        stars,
        context_size: 0,
        domain: "development".to_string(),
        install_action,
        is_mega_skill: true,
        dependencies,
    }
}

fn load_previous_registry(path: &Path) -> Registry {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|content| toml::from_str(&content).ok())
        .unwrap_or_else(|| Registry {
            version: 0,
            updated: String::new(),
            skills: BTreeMap::new(),
        })
}

fn cached_classifications(registry: &Registry) -> HashMap<String, (String, Vec<String>)> {
    registry
        .skills
        .values()
        .filter(|skill| !skill.domain.is_empty() && !skill.tags.is_empty())
        .map(|skill| {
            (
                skill.source_url.clone(),
                (skill.domain.clone(), skill.tags.clone()),
            )
        })
        .collect()
}

fn resolve_id_collisions(skills: Vec<SkillMetadata>) -> Vec<SkillMetadata> {
    let mut owners: HashMap<String, String> = HashMap::new();
    let mut resolved = Vec::with_capacity(skills.len());
    for mut meta in skills {
        let owner = meta
            .source_repo
            .split('/')
            .next()
            .unwrap_or_default()
            .to_lowercase();
        if let Some(first_owner) = owners.get(&meta.skill_id) {
            if *first_owner == owner {
                log::warn!(
                    "Skill id '{}' from {} duplicates another {} skill, skipping it",
                    meta.skill_id,
                    meta.source_url,
                    owner
                );
                continue;
            }
            let namespaced = format!("{}-{}", owner, meta.skill_id);
            log::info!(
                "Skill id '{}' from {} is taken, listing it as '{}'",
                meta.skill_id,
                meta.source_url,
                namespaced
            );
            meta.skill_id = namespaced;
            if owners.contains_key(&meta.skill_id) {
                continue;
            }
        }
        owners.insert(meta.skill_id.clone(), owner);
        resolved.push(meta);
    }
    resolved
}

fn source_repo_of(skill: &Skill) -> String {
    skill
        .source_url
        .split('/')
        .skip(3)
        .take(2)
        .collect::<Vec<_>>()
        .join("/")
}

fn keep_unfetched_skills(
    final_skills: &mut BTreeMap<String, Skill>,
    previous: Registry,
    fetched_sources: &HashSet<String>,
    curation: &Curation,
) {
    for (id, skill) in previous.skills {
        if final_skills.contains_key(&id)
            || curation.is_excluded(&id)
            || fetched_sources.contains(&source_repo_of(&skill))
        {
            continue;
        }
        final_skills.insert(id, skill);
    }
}

fn apply_classification(meta: &mut SkillMetadata, classification: &SkillClassification) {
    meta.domain = classification.domain.to_string();
    meta.tags = classification.tags.clone();
}

fn apply_cache(meta: &mut SkillMetadata, cached: &HashMap<String, (String, Vec<String>)>) -> bool {
    if let Some((domain, tags)) = cached.get(&meta.source_url) {
        if !domain.is_empty() {
            meta.domain = domain.clone();
            meta.tags = tags.clone();
            return true;
        }
    }
    false
}

fn validate_registry_candidate(meta: &SkillMetadata) -> std::result::Result<(), String> {
    match &meta.install_action {
        InstallAction::Copy { folder } => {
            if folder.trim().is_empty() || meta.source_folder.trim().is_empty() {
                return Err("copy skill is missing a source folder".to_string());
            }
            if meta.commit_sha.trim().is_empty() {
                return Err("copy skill is missing commit_sha".to_string());
            }
        }
        InstallAction::MegaSkillCopy { source_folder, .. } => {
            if source_folder.trim().is_empty() {
                return Err("mega-skill copy is missing a source folder".to_string());
            }
            if meta.commit_sha.trim().is_empty() {
                return Err("mega-skill copy is missing commit_sha".to_string());
            }
        }
        InstallAction::Command { .. } | InstallAction::Npx { .. } => {}
    }

    Ok(())
}

fn insert_valid_skill(final_skills: &mut BTreeMap<String, Skill>, meta: SkillMetadata) {
    if let Err(error) = validate_registry_candidate(&meta) {
        log::warn!(
            "Skipping invalid registry candidate '{}': {}",
            meta.skill_id,
            error
        );
        return;
    }

    final_skills.insert(meta.skill_id.clone(), meta.to_skill());
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    if args.verbose {
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();
    } else {
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    }

    log::info!("Starting registry update");
    log::info!("Args: force={}, verbose={}", args.force, args.verbose);

    let token = std::env::var("GH_TOKEN").ok();
    let client = if let Some(t) = token {
        log::info!("Using authenticated GitHub API");
        GitHubClient::with_token(Some(t))
    } else {
        log::warn!("No GH_TOKEN set - using unauthenticated API (60 requests/hr rate limit)");
        GitHubClient::new()
    };
    let curation = load_curation()?;

    let registry_path = Path::new("registry.toml");
    let previous = load_previous_registry(registry_path);
    let cached = if args.force {
        log::info!("Force flag set - skipping cache");
        HashMap::new()
    } else {
        log::info!("Loading cached registry from {}", registry_path.display());
        let c = cached_classifications(&previous);
        log::info!("Found {} cached skill classifications", c.len());
        c
    };

    let mut all_skills: Vec<SkillMetadata> = vec![];
    let mut fetched_sources: HashSet<String> = HashSet::new();

    for source in SourceRepo::all() {
        log::info!("Processing {}", source.full_name());

        let stars = match client.fetch_repo(source.owner(), source.repo()).await {
            Ok(info) => info.stargazers_count,
            Err(e) => {
                log::warn!(
                    "Failed to fetch repo info for {}: {}",
                    source.full_name(),
                    e
                );
                0
            }
        };

        if source.is_mega_skill_collection() {
            match source {
                SourceRepo::ObraSuperpowers
                | SourceRepo::ObraSuperpowersLab
                | SourceRepo::GsdSkills
                | SourceRepo::LeonxlnxTasteSkill => {
                    log::info!("Creating synthetic mega-skill for {}", source.full_name());
                    let commit = if matches!(source, SourceRepo::GsdSkills) {
                        None
                    } else {
                        match client
                            .fetch_commit_for_path(
                                source.owner(),
                                source.repo(),
                                source.mega_skill_source_folder(),
                            )
                            .await
                        {
                            Ok(commit) => Some(commit),
                            Err(e) => {
                                log::warn!(
                                    "Failed to fetch latest commit of {}, keeping its previous entry: {}",
                                    source.full_name(),
                                    e
                                );
                                continue;
                            }
                        }
                    };
                    let meta = create_synthetic_mega_skill(source, stars, commit);
                    fetched_sources.insert(source.full_name());
                    all_skills.push(meta);
                }
                SourceRepo::CyxzdevUncodixfy => {
                    let pattern = source.skill_pattern();
                    match client
                        .fetch_file(source.owner(), source.repo(), pattern)
                        .await
                    {
                        Ok(content) => match SkillParser::parse(&content) {
                            Ok(parsed) => {
                                let skill_id =
                                    source.parse_skill_id(pattern).unwrap_or("uncodixfy".into());
                                let context_size = SkillParser::estimate_context_size(&content);
                                let source_url =
                                    format!("https://github.com/{}/tree/main", source.full_name());

                                let commit = client
                                    .fetch_commit_for_path(
                                        source.owner(),
                                        source.repo(),
                                        "SKILL.md",
                                    )
                                    .await
                                    .ok();

                                let meta = SkillMetadata {
                                    skill_id,
                                    name: parsed.name,
                                    description: parsed.description,
                                    source_repo: source.full_name(),
                                    source_folder: ".".to_string(),
                                    source_url,
                                    commit_sha: commit
                                        .as_ref()
                                        .map(|c| c.sha.clone())
                                        .unwrap_or_default(),
                                    tags: parsed.tags,
                                    stars,
                                    context_size,
                                    domain: String::new(),
                                    last_updated: commit_date(
                                        commit.as_ref().and_then(|c| c.date.as_ref()),
                                    ),
                                    install_action: InstallAction::Copy {
                                        folder: ".".to_string(),
                                    },
                                    is_mega_skill: false,
                                    dependencies: Vec::new(),
                                };
                                fetched_sources.insert(source.full_name());
                                all_skills.push(meta);
                            }
                            Err(e) => {
                                log::warn!("Failed to parse uncodixfy SKILL.md: {}", e)
                            }
                        },
                        Err(e) => {
                            log::warn!("Failed to fetch uncodixfy SKILL.md: {}", e)
                        }
                    }
                }
                SourceRepo::Op7418GuizangSocialCardSkill => {
                    let pattern = source.skill_pattern();
                    match client
                        .fetch_file(source.owner(), source.repo(), pattern)
                        .await
                    {
                        Ok(content) => match SkillParser::parse(&content) {
                            Ok(parsed) => {
                                let skill_id = source
                                    .parse_skill_id(pattern)
                                    .unwrap_or("guizang-social-card-skill".into());
                                let context_size = SkillParser::estimate_context_size(&content);
                                let source_url =
                                    format!("https://github.com/{}/tree/main", source.full_name());

                                let commit = client
                                    .fetch_commit_for_path(
                                        source.owner(),
                                        source.repo(),
                                        "SKILL.md",
                                    )
                                    .await
                                    .ok();

                                let meta = SkillMetadata {
                                    skill_id,
                                    name: parsed.name,
                                    description: parsed.description,
                                    source_repo: source.full_name(),
                                    source_folder: ".".to_string(),
                                    source_url,
                                    commit_sha: commit
                                        .as_ref()
                                        .map(|c| c.sha.clone())
                                        .unwrap_or_default(),
                                    tags: parsed.tags,
                                    stars,
                                    context_size,
                                    domain: String::new(),
                                    last_updated: commit_date(
                                        commit.as_ref().and_then(|c| c.date.as_ref()),
                                    ),
                                    install_action: InstallAction::Copy {
                                        folder: ".".to_string(),
                                    },
                                    is_mega_skill: false,
                                    dependencies: Vec::new(),
                                };
                                fetched_sources.insert(source.full_name());
                                all_skills.push(meta);
                            }
                            Err(e) => {
                                log::warn!(
                                    "Failed to parse guizang-social-card-skill SKILL.md: {}",
                                    e
                                )
                            }
                        },
                        Err(e) => {
                            log::warn!("Failed to fetch guizang-social-card-skill SKILL.md: {}", e)
                        }
                    }
                }
                _ => {}
            }
            continue;
        }

        let tree = match client
            .fetch_tree(source.owner(), source.repo(), source.branch())
            .await
        {
            Ok(t) => t,
            Err(e) => {
                log::warn!("Failed to fetch tree: {}", e);
                continue;
            }
        };
        fetched_sources.insert(source.full_name());

        for entry in tree.tree.iter().filter(|e| {
            source.matches_pattern(&e.path)
                && !source
                    .excluded_paths()
                    .iter()
                    .any(|p| e.path.starts_with(p))
        }) {
            match fetch_skill(&client, source, &entry.path, stars).await {
                Ok(meta) => all_skills.push(meta),
                Err(e) => {
                    log::warn!("Failed to fetch {}: {}", entry.path, e);
                    fetched_sources.remove(&source.full_name());
                }
            }
        }
    }

    let found = all_skills.len();
    let mut all_skills = resolve_id_collisions(all_skills);
    all_skills.retain(|meta| !curation.is_excluded(&meta.skill_id));
    log::info!(
        "Found {} skills, {} after curation exclusions",
        found,
        all_skills.len()
    );

    let mut pending_skills: HashMap<String, SkillMetadata> = HashMap::new();
    let mut skills_to_classify: Vec<(String, String)> = vec![];
    let mut final_skills: BTreeMap<String, Skill> = BTreeMap::new();
    let mut cached_count = 0;

    for mut meta in all_skills {
        if meta.is_mega_skill {
            insert_valid_skill(&mut final_skills, meta);
            continue;
        }

        let was_cached = apply_cache(&mut meta, &cached);

        if was_cached {
            cached_count += 1;
            log::debug!(
                "Using cached classification for {}: domain={}, tags={:?}",
                meta.skill_id,
                meta.domain,
                meta.tags
            );
            insert_valid_skill(&mut final_skills, meta);
        } else {
            log::debug!("Skill {} needs classification (no cache)", meta.skill_id);
            skills_to_classify.push((meta.skill_id.clone(), meta.description.clone()));
            pending_skills.insert(meta.skill_id.clone(), meta);
        }
    }

    log::info!(
        "Cached: {} skills, Need classification: {} skills",
        cached_count,
        skills_to_classify.len()
    );

    if skills_to_classify.is_empty() {
        log::info!("No skills need classification - all are cached");
    } else {
        let model = std::env::var("OPENROUTER_MODEL")
            .unwrap_or_else(|_| "anthropic/claude-3.5-haiku".to_string());
        log::info!(
            "Classifying {} skills with LLM (model: {})",
            skills_to_classify.len(),
            model
        );

        let classifier = Classifier::from_env()?;
        log::info!("Classifier initialized successfully");

        let classifications = classifier.classify(skills_to_classify.clone()).await?;
        log::info!(
            "Received {} classifications from LLM",
            classifications.len()
        );

        for (skill_id, classification) in classifications {
            log::debug!(
                "Classification for {}: domain={}, tags={:?}",
                skill_id,
                classification.domain,
                classification.tags
            );
            if let Some(mut meta) = pending_skills.remove(&skill_id) {
                apply_classification(&mut meta, &classification);
                insert_valid_skill(&mut final_skills, meta);
            }
        }

        for (skill_id, meta) in pending_skills {
            log::warn!("Skill '{}' not classified by LLM, using fallback", skill_id);
            let mut updated_meta = meta;
            updated_meta.domain = "development".to_string();
            updated_meta.tags = vec![];
            insert_valid_skill(&mut final_skills, updated_meta);
        }
    }

    log::info!("Generated {} skills", final_skills.len());
    keep_unfetched_skills(&mut final_skills, previous, &fetched_sources, &curation);
    log::info!(
        "Kept manually listed and unfetched skills, {} total",
        final_skills.len()
    );

    let gen = RegistryGenerator::new(1);
    let registry = gen.generate(final_skills);
    gen.write(&registry, registry_path)?;

    log::info!("Written to registry.toml");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_meta() -> SkillMetadata {
        SkillMetadata {
            skill_id: "handoff".to_string(),
            name: "handoff".to_string(),
            description: "Compact the current conversation into a handoff document.".to_string(),
            source_repo: "mattpocock/skills".to_string(),
            source_folder: "skills/in-progress/handoff".to_string(),
            source_url: "https://github.com/mattpocock/skills/tree/main/skills/in-progress/handoff"
                .to_string(),
            commit_sha: "abc123".to_string(),
            tags: vec!["old-tag".to_string()],
            stars: 10,
            context_size: 100,
            domain: "development".to_string(),
            last_updated: "2026-05-20".to_string(),
            install_action: InstallAction::Copy {
                folder: "skills/in-progress/handoff".to_string(),
            },
            is_mega_skill: false,
            dependencies: Vec::new(),
        }
    }

    #[test]
    fn test_apply_cache_preserves_source_metadata() {
        let mut meta = make_meta();
        let source_url = meta.source_url.clone();
        let commit_sha = meta.commit_sha.clone();
        let install_action = meta.install_action.clone();
        let mut cached = HashMap::new();
        cached.insert(
            source_url.clone(),
            ("productivity".to_string(), vec!["cached-tag".to_string()]),
        );

        assert!(apply_cache(&mut meta, &cached));

        assert_eq!(meta.domain, "productivity");
        assert_eq!(meta.tags, vec!["cached-tag".to_string()]);
        assert_eq!(meta.source_url, source_url);
        assert_eq!(meta.commit_sha, commit_sha);
        assert!(matches!(meta.install_action, InstallAction::Copy { .. }));
        assert_eq!(
            toml::to_string(&meta.install_action).unwrap(),
            toml::to_string(&install_action).unwrap()
        );
    }

    #[test]
    fn cache_survives_id_rename_and_skips_fallback_classifications() {
        let classified = make_meta();
        let mut fallback = make_meta();
        fallback.skill_id = "triage".to_string();
        fallback.source_url =
            "https://github.com/mattpocock/skills/tree/main/skills/engineering/triage".to_string();
        fallback.tags = vec![];
        let mut skills = BTreeMap::new();
        insert_valid_skill(&mut skills, classified.clone());
        insert_valid_skill(&mut skills, fallback.clone());
        let registry = RegistryGenerator::new(1).generate(skills);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("registry.toml");
        RegistryGenerator::new(1).write(&registry, &path).unwrap();

        let cached = cached_classifications(&load_previous_registry(&path));

        let mut renamed = classified;
        renamed.skill_id = "handoff-renamed".to_string();
        renamed.domain = String::new();
        assert!(apply_cache(&mut renamed, &cached));
        assert_eq!(renamed.domain, "development");

        let mut retry = fallback;
        retry.domain = String::new();
        assert!(!apply_cache(&mut retry, &cached));
    }

    #[test]
    fn skills_deleted_from_a_fetched_source_are_dropped() {
        let curation: Curation =
            toml::from_str("exclude = [\"retired-manual\"]\ngroups = []").unwrap();
        let deleted = make_meta();
        let mut manual = make_meta();
        manual.source_url = "https://github.com/someone/else/tree/main/skills/x".to_string();
        let mut retired = manual.clone();
        retired.skill_id = "retired-manual".to_string();
        let mut previous = BTreeMap::new();
        previous.insert("handoff".to_string(), deleted.to_skill());
        previous.insert("manual".to_string(), manual.to_skill());
        previous.insert("retired-manual".to_string(), retired.to_skill());
        let previous = RegistryGenerator::new(1).generate(previous);
        let fetched: HashSet<String> = ["mattpocock/skills".to_string()].into_iter().collect();

        let mut final_skills = BTreeMap::new();
        keep_unfetched_skills(&mut final_skills, previous.clone(), &fetched, &curation);
        assert_eq!(final_skills.keys().collect::<Vec<_>>(), vec!["manual"]);

        let mut final_skills = BTreeMap::new();
        keep_unfetched_skills(&mut final_skills, previous, &HashSet::new(), &curation);
        assert_eq!(
            final_skills.keys().collect::<Vec<_>>(),
            vec!["handoff", "manual"]
        );
    }

    #[test]
    fn colliding_ids_are_namespaced_across_owners_and_deduped_within_one() {
        let skill = |repo: &str, folder: &str| {
            let mut meta = make_meta();
            meta.skill_id = folder.rsplit('/').next().unwrap().to_string();
            meta.source_repo = repo.to_string();
            meta.source_url = format!("https://github.com/{repo}/tree/main/{folder}");
            meta
        };
        let resolved = resolve_id_collisions(vec![
            skill("anthropics/skills", "skills/pdf"),
            skill("openai/skills", "skills/.curated/pdf"),
            skill("openai/skills", "skills/.curated/openai-docs"),
            skill("openai/skills", "skills/.system/openai-docs"),
            skill("MiniMax-AI/skills", "skills/pdf"),
        ]);

        let ids: Vec<_> = resolved
            .iter()
            .map(|m| (m.skill_id.as_str(), m.source_url.as_str()))
            .collect();
        assert_eq!(
            ids,
            vec![
                (
                    "pdf",
                    "https://github.com/anthropics/skills/tree/main/skills/pdf"
                ),
                (
                    "openai-pdf",
                    "https://github.com/openai/skills/tree/main/skills/.curated/pdf"
                ),
                (
                    "openai-docs",
                    "https://github.com/openai/skills/tree/main/skills/.curated/openai-docs"
                ),
                (
                    "minimax-ai-pdf",
                    "https://github.com/MiniMax-AI/skills/tree/main/skills/pdf"
                ),
            ]
        );
    }

    #[test]
    fn test_invalid_copy_candidate_is_skipped() {
        let mut meta = make_meta();
        meta.commit_sha = String::new();
        let mut final_skills = BTreeMap::new();

        insert_valid_skill(&mut final_skills, meta);

        assert!(final_skills.is_empty());
    }

    #[test]
    fn test_generated_registry_entry_retains_commit_sha() {
        let meta = make_meta();
        let mut final_skills = BTreeMap::new();

        insert_valid_skill(&mut final_skills, meta);

        assert_eq!(
            final_skills.get("handoff").unwrap().commit_sha,
            "abc123".to_string()
        );
    }
}
