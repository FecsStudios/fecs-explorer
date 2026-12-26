use super::classifier;
use super::rules::RuleSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum PlanStatus {
    Ready,
    Conflict,
    NoMatch,
}

#[derive(Debug, Clone)]
pub struct PlanItem {
    pub source: PathBuf,
    pub destination: Option<PathBuf>,
    pub rule_name: Option<String>,
    pub status: PlanStatus,
}

pub fn build(source: &Path, rules: &RuleSet) -> std::io::Result<Vec<PlanItem>> {
    let mut items = Vec::new();
    for entry in fs::read_dir(source)? {
        let source = entry?.path();
        if source.is_dir() || source.is_symlink() {
            continue;
        }
        match classifier::classify(&source, rules) {
            Some(found) => {
                let destination = found
                    .destination
                    .join(source.file_name().unwrap_or_default());
                let status = if destination.exists() {
                    PlanStatus::Conflict
                } else {
                    PlanStatus::Ready
                };
                items.push(PlanItem {
                    source,
                    destination: Some(destination),
                    rule_name: Some(found.rule_name),
                    status,
                });
            }
            None => items.push(PlanItem {
                source,
                destination: None,
                rule_name: None,
                status: PlanStatus::NoMatch,
            }),
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organizing_a_category_folder_does_not_nest_it_into_itself() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("Vídeos");
        std::fs::create_dir(&source).unwrap();
        let movie = source.join("clip.mp4");
        std::fs::write(&movie, b"video").unwrap();

        let rules = crate::organizer::ui::default_rules(&source);
        let plan = build(&source, &rules).unwrap();
        let item = plan
            .iter()
            .find(|item| item.source == movie)
            .expect("el vídeo debe aparecer en la vista previa");

        assert_eq!(item.destination.as_deref(), Some(movie.as_path()));
        assert!(!source.join("Vídeos").exists());

        let result = crate::organizer::executor::execute(&plan).unwrap();
        assert_eq!(result.moved, 0);
        assert!(!source.join("Vídeos").exists());
        assert_eq!(std::fs::read(&movie).unwrap(), b"video");
    }
}
