use std::process::Command;

pub fn check_dependency(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Returns a description of each dependency that is not met. A dependency is a
/// command name, optionally with a minimum major version, such as `node>=24`.
pub fn check_all_dependencies(deps: &[String]) -> Vec<String> {
    deps.iter()
        .filter_map(|dep| match dep.split_once(">=") {
            Some((name, minimum)) => unmet_version(dep, minimum, version_of(name).as_deref()),
            None => (!check_dependency(dep)).then(|| dep.clone()),
        })
        .collect()
}

/// Describes a dependency for people: `node>=24` becomes `node 24 or newer`.
pub fn describe_dependency(dep: &str) -> String {
    match dep.split_once(">=") {
        Some((name, minimum)) => format!("{} {} or newer", name, minimum),
        None => dep.to_string(),
    }
}

fn version_of(name: &str) -> Option<String> {
    let output = Command::new(name).arg("--version").output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn unmet_version(dep: &str, minimum: &str, found: Option<&str>) -> Option<String> {
    let major = |version: &str| -> Option<u32> {
        version
            .trim_start_matches('v')
            .split('.')
            .next()?
            .parse()
            .ok()
    };
    let Some(found) = found else {
        return Some(describe_dependency(dep));
    };
    let met = major(found).is_some_and(|version| Some(version) >= major(minimum));
    (!met).then(|| format!("{} (found {})", describe_dependency(dep), found))
}

pub fn check_npx_available() -> bool {
    check_dependency("npx")
}

pub fn check_node_available() -> bool {
    check_dependency("node")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimum_version_is_compared_as_a_number() {
        let unmet = |found| unmet_version("node>=24", "24", found);

        assert_eq!(unmet(Some("v24.0.0")), None);
        assert_eq!(unmet(Some("v100.1.0")), None);
        assert_eq!(
            unmet(Some("v23.11.1")).as_deref(),
            Some("node 24 or newer (found v23.11.1)")
        );
        assert!(unmet(Some("v9.0.0")).is_some());
        assert_eq!(unmet(None).as_deref(), Some("node 24 or newer"));
    }
}
