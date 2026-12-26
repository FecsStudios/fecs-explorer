use super::rules::RuleSet;

pub struct Match {
    pub rule_name: String,
    pub destination: std::path::PathBuf,
}

pub fn classify(path: &std::path::Path, rules: &RuleSet) -> Option<Match> {
    if path.is_symlink() || path.is_dir() {
        return None;
    }
    let name = path.file_name()?.to_string_lossy();
    let extension = path.extension().and_then(|ext| ext.to_str());
    let mut candidates: Vec<_> = rules
        .rules
        .iter()
        .filter(|rule| rule.matches(&name, extension))
        .collect();
    candidates.sort_by(|a, b| b.priority.cmp(&a.priority));
    candidates.first().map(|rule| Match {
        rule_name: rule.name.clone(),
        destination: rule.destination.clone(),
    })
}
