use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct ActorFrontmatter {
    pub model: Option<String>,
    pub agent: Option<String>,
    pub role: Option<String>,
    pub read: Vec<String>,
    pub source: Vec<String>,
    pub target: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Actor {
    pub path: PathBuf,
    pub frontmatter: ActorFrontmatter,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct ActorPipeline {
    pub actors: Vec<Actor>,
}

impl ActorPipeline {
    pub fn new(actors: Vec<Actor>) -> Self {
        ActorPipeline { actors }
    }
}

fn extract_numeric_prefix(name: &str) -> Option<u64> {
    let digits: String = name.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

pub fn parse_actor_file(content: &str) -> Result<(ActorFrontmatter, &str), String> {
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return Ok((ActorFrontmatter::default(), content));
    }
    let after_first = &trimmed[3..];
    if let Some(end) = after_first.find("\n---") {
        let fm_block = &after_first[..end];
        let body_start = end + 4;
        let body = &after_first[body_start..];
        let fm = parse_actor_frontmatter_lines(fm_block);
        return Ok((fm, body));
    }
    if let Some(end) = after_first.find("\n---\n") {
        let fm_block = &after_first[..end];
        let body_start = end + 5;
        let body = &after_first[body_start..];
        let fm = parse_actor_frontmatter_lines(fm_block);
        return Ok((fm, body));
    }
    Ok((ActorFrontmatter::default(), content))
}

fn parse_actor_frontmatter_lines(block: &str) -> ActorFrontmatter {
    let mut fm = ActorFrontmatter::default();
    for line in block.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            let key = key.trim();
            let val_raw = value.trim();
            match key {
                "model" | "agent" | "role" | "target" => {
                    let val = val_raw.trim_matches('"').trim_matches('\'').to_string();
                    if val.is_empty() {
                        continue;
                    }
                    match key {
                        "model" => fm.model = Some(val),
                        "agent" => fm.agent = Some(val),
                        "role" => fm.role = Some(val),
                        "target" => fm.target = Some(val),
                        _ => unreachable!(),
                    }
                }
                "read" | "source" => {
                    let is_read = key == "read";
                    if val_raw.is_empty() {
                        if is_read {
                            fm.read = Vec::new();
                        } else {
                            fm.source = Vec::new();
                        }
                    } else {
                        let list: Vec<String> = val_raw.split(',').map(|s| s.trim().to_string()).collect();
                        if is_read {
                            fm.read = list;
                        } else {
                            fm.source = list;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    fm
}

pub fn load_actors(dir: &Path) -> Result<Vec<Actor>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(dir).map_err(|e| format!("failed to read directory: {}", e))?;
    let mut actors = Vec::new();

    for entry in entries {
        let entry = entry.map_err(|e| format!("failed to read entry: {}", e))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if extract_numeric_prefix(stem).is_none() {
            continue;
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("failed to read file '{}': {}", path.display(), e))?;
        let (frontmatter, body) = parse_actor_file(&content)?;
        actors.push(Actor {
            path,
            frontmatter,
            body: body.to_string(),
        });
    }

    actors.sort_by_key(|a| {
        let stem = a.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        extract_numeric_prefix(stem).unwrap_or(u64::MAX)
    });

    Ok(actors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TestDir {
        dir: PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let id = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("ash-actor-test-{}-{}", std::process::id(), id));
            fs::create_dir_all(&dir).unwrap();
            TestDir { dir }
        }

        fn file(&self, name: &str, content: &str) {
            fs::write(self.dir.join(name), content).unwrap();
        }

        fn path(&self) -> &Path {
            &self.dir
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn parse_with_all_fields() {
        let content = "---\nmodel: gpt-4\nagent: claude\nrole: reviewer\nread: Goal, Design\n---\nDo the thing";
        let (fm, body) = parse_actor_file(content).unwrap();
        assert_eq!(fm.model.as_deref(), Some("gpt-4"));
        assert_eq!(fm.agent.as_deref(), Some("claude"));
        assert_eq!(fm.role.as_deref(), Some("reviewer"));
        assert_eq!(fm.read, vec!["Goal", "Design"]);
        assert_eq!(body.trim(), "Do the thing");
    }

    #[test]
    fn parse_read_comma_separated() {
        let content = "---\nread: Goal, Design\n---\nbody";
        let (fm, _) = parse_actor_file(content).unwrap();
        assert_eq!(fm.read, vec!["Goal", "Design"]);
    }

    #[test]
    fn parse_read_single_item() {
        let content = "---\nread: Goal\n---\nbody";
        let (fm, _) = parse_actor_file(content).unwrap();
        assert_eq!(fm.read, vec!["Goal"]);
    }

    #[test]
    fn parse_read_empty() {
        let content = "---\nread:\n---\nbody";
        let (fm, _) = parse_actor_file(content).unwrap();
        assert!(fm.read.is_empty());
    }

    #[test]
    fn parse_no_frontmatter() {
        let content = "Just a body with no frontmatter";
        let (fm, body) = parse_actor_file(content).unwrap();
        assert!(fm.model.is_none());
        assert!(fm.agent.is_none());
        assert!(fm.role.is_none());
        assert!(fm.read.is_empty());
        assert_eq!(body, content);
    }

    #[test]
    fn parse_source_and_target() {
        let content = "---\nsource: goal, design\ntarget: master-plan\n---\nbody";
        let (fm, body) = parse_actor_file(content).unwrap();
        assert_eq!(fm.source, vec!["goal", "design"]);
        assert_eq!(fm.target.as_deref(), Some("master-plan"));
        assert_eq!(body.trim(), "body");
    }

    #[test]
    fn parse_source_single_item() {
        let content = "---\nsource: goal\n---\nbody";
        let (fm, _) = parse_actor_file(content).unwrap();
        assert_eq!(fm.source, vec!["goal"]);
    }

    #[test]
    fn parse_source_empty() {
        let content = "---\nsource:\n---\nbody";
        let (fm, _) = parse_actor_file(content).unwrap();
        assert!(fm.source.is_empty());
    }

    #[test]
    fn parse_target_only() {
        let content = "---\ntarget: master-plan\n---\nbody";
        let (fm, _) = parse_actor_file(content).unwrap();
        assert_eq!(fm.target.as_deref(), Some("master-plan"));
        assert!(fm.source.is_empty());
    }

    #[test]
    fn parse_unknown_keys_ignored() {
        let content = "---\nmodel: gpt-4\nunknown_field: whatever\nanother_unknown: value\n---\nbody";
        let (fm, _) = parse_actor_file(content).unwrap();
        assert_eq!(fm.model.as_deref(), Some("gpt-4"));
        assert!(fm.agent.is_none());
        assert!(fm.role.is_none());
        assert!(fm.read.is_empty());
    }

    #[test]
    fn parse_empty_file() {
        let content = "";
        let (fm, body) = parse_actor_file(content).unwrap();
        assert!(fm.model.is_none());
        assert!(fm.agent.is_none());
        assert!(fm.role.is_none());
        assert!(fm.read.is_empty());
        assert_eq!(body, "");
    }

    #[test]
    fn load_actors_sorted() {
        let dir = TestDir::new();
        dir.file("02-b.md", "---\n---\nfile b");
        dir.file("01-a.md", "---\n---\nfile a");

        let actors = load_actors(dir.path()).unwrap();
        assert_eq!(actors.len(), 2);
        assert!(actors[0].path.ends_with("01-a.md"));
        assert!(actors[1].path.ends_with("02-b.md"));
    }

    #[test]
    fn load_actors_skips_non_md() {
        let dir = TestDir::new();
        dir.file("01-valid.md", "---\n---\ncontent");
        dir.file("02-noext", "---\n---\ncontent");
        dir.file("readme.txt", "text");
        dir.file("readme.md", "---\n---\nno numeric prefix");

        let actors = load_actors(dir.path()).unwrap();
        assert_eq!(actors.len(), 1);
        assert!(actors[0].path.ends_with("01-valid.md"));
    }

    #[test]
    fn load_actors_nonexistent_dir() {
        let path = PathBuf::from("/tmp/does-not-exist-12345");
        let actors = load_actors(&path).unwrap();
        assert!(actors.is_empty());
    }
}
