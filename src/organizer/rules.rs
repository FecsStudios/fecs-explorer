use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub name: String,
    pub keywords: Vec<String>,
    pub extensions: Vec<String>,
    pub destination: PathBuf,
    pub exclusions: Vec<String>,
    pub enabled: bool,
    pub priority: i32,
}

impl Rule {
    pub fn matches(&self, name: &str, extension: Option<&str>) -> bool {
        if !self.enabled {
            return false;
        }
        let lower_name = name.to_lowercase();
        if self
            .exclusions
            .iter()
            .any(|word| lower_name.contains(&word.to_lowercase()))
        {
            return false;
        }
        let keyword_match = self.keywords.is_empty()
            || self
                .keywords
                .iter()
                .any(|word| lower_name.contains(&word.to_lowercase()));
        let extension_match = self.extensions.is_empty()
            || extension.is_some_and(|ext| {
                let ext = ext.to_lowercase();
                self.extensions
                    .iter()
                    .any(|allowed| allowed.trim_start_matches('.').eq_ignore_ascii_case(&ext))
            });
        keyword_match && extension_match
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RuleSet {
    pub rules: Vec<Rule>,
}

impl RuleSet {
    pub fn load(path: &Path) -> io::Result<Self> {
        let contents = std::fs::read(path)?;
        serde_json::from_slice(&contents)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let contents = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        std::fs::write(path, contents)
    }

    pub fn extensions(&self) -> HashSet<String> {
        self.rules
            .iter()
            .flat_map(|rule| rule.extensions.iter().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_extension_and_keyword() {
        let rule = Rule {
            name: "Design".into(),
            keywords: vec!["interface".into()],
            extensions: vec!["png".into()],
            destination: "/tmp/design".into(),
            exclusions: vec!["draft".into()],
            enabled: true,
            priority: 10,
        };
        assert!(rule.matches("interface-preview.PNG", Some("png")));
        assert!(!rule.matches("interface-draft.png", Some("png")));
        assert!(!rule.matches("interface-preview.jpg", Some("jpg")));
    }

    #[test]
    fn disabled_rules_do_not_match() {
        let rule = Rule {
            name: "Disabled".into(),
            keywords: vec![],
            extensions: vec![],
            destination: "/tmp".into(),
            exclusions: vec![],
            enabled: false,
            priority: 100,
        };
        assert!(!rule.matches("anything.txt", Some("txt")));
    }

    #[test]
    fn extension_only_rule_matches_any_name() {
        let rule = Rule {
            name: "Images".into(),
            keywords: vec![],
            extensions: vec!["png".into(), "jpg".into()],
            destination: "/tmp/images".into(),
            exclusions: vec![],
            enabled: true,
            priority: 100,
        };
        assert!(rule.matches("vacaciones.png", Some("png")));
        assert!(rule.matches("sin-palabras.jpg", Some("jpg")));
        assert!(!rule.matches("document.pdf", Some("pdf")));
    }

    #[test]
    fn reports_invalid_rule_files_instead_of_silently_discarding_them() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("rules.json");
        std::fs::write(&path, b"{invalid").unwrap();

        assert_eq!(
            RuleSet::load(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
