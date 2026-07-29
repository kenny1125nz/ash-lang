use std::fs;
use std::path::Path;

use crate::runtime::sections;
use crate::runtime::actor::Actor;
use crate::runtime::interpolation::Interpolation;
use crate::AshError;

pub fn assemble_prompt(actor: &Actor, leaf_path: Option<&Path>, root_dir: &Path) -> Result<String, String> {
    let file_name = leaf_path
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("");

    let target_dir = match (leaf_path, &actor.frontmatter.target) {
        (Some(_), _) => root_dir.to_str().unwrap_or(".").to_string(),
        (None, Some(t)) => {
            let path = root_dir.join(".ash").join(t);
            path.to_str().unwrap_or(".").to_string()
        }
        (None, None) => String::new(),
    };

    let actor_dir = actor
        .path
        .parent()
        .and_then(|p| p.to_str())
        .unwrap_or(".")
        .to_string();

    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| ".".to_string());

    let instruction_content = if !actor.frontmatter.source.is_empty() {
        let mut parts: Vec<String> = Vec::new();
        for src in &actor.frontmatter.source {
            let src_dir = root_dir.join(".ash").join(src);
            if !src_dir.is_dir() {
                continue;
            }
            let entries = fs::read_dir(&src_dir)
                .map_err(|e| format!("failed to read source dir '{}': {}", src_dir.display(), e))?;
            let mut file_contents: Vec<(String, String)> = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("md") {
                    continue;
                }
                let content = fs::read_to_string(&path)
                    .map_err(|e| format!("failed to read '{}': {}", path.display(), e))?;
                let stripped = strip_frontmatter(&content).trim().to_string();
                if !stripped.is_empty() {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                    file_contents.push((name, stripped));
                }
            }
            file_contents.sort_by(|(a, _), (b, _)| a.cmp(b));
            for (_, content) in file_contents {
                parts.push(content);
            }
        }
        parts.join("\n\n")
    } else if !actor.frontmatter.read.is_empty() {
        match leaf_path {
            Some(lp) => {
                let sections_map = sections::extract_sections(lp, &actor.frontmatter.read)?;
                let mut parts: Vec<String> = Vec::new();
                for section_name in &actor.frontmatter.read {
                    if let Some(content) = sections_map.get(section_name) {
                        parts.push(content.clone());
                    }
                }
                parts.join("\n")
            }
            None => {
                return Err("actor has read frontmatter but no target file context".to_string());
            }
        }
    } else {
        match leaf_path {
            Some(lp) => {
                let content = fs::read_to_string(lp)
                    .map_err(|e| format!("failed to read leaf file '{}': {}", lp.display(), e))?;
                strip_frontmatter(&content).to_string()
            }
            None => {
                return Err("actor has no source frontmatter and no target file context".to_string());
            }
        }
    };

    Interpolation::resolve(
        &actor.body,
        move |name| match name {
            "target_file_name" => Some(file_name.to_string()),
            "target_dir" => Some(target_dir.clone()),
            "actor_dir" => Some(actor_dir.clone()),
            "cwd" => Some(cwd.clone()),
            "instruction_content" => Some(instruction_content.clone()),
            _ => None,
        },
        |_| Err(AshError::Msg("command substitution not supported in actor bodies".to_string())),
    )
    .map_err(|e| format!("actor interpolation failed: {}", e))
}

fn strip_frontmatter(content: &str) -> &str {
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return content;
    }
    let after_first = &trimmed[3..];
    if let Some(end) = after_first.find("\n---\n") {
        return &after_first[end + 5..];
    }
    if let Some(end) = after_first.find("\n---") {
        return &after_first[end + 4..];
    }
    content
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::actor::{Actor, ActorFrontmatter};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TestDir {
        dir: PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let id = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("ash-assembly-test-{}-{}", std::process::id(), id));
            fs::create_dir_all(&dir).unwrap();
            TestDir { dir }
        }

        fn file(&self, name: &str, content: &str) {
            if let Some(parent) = Path::new(name).parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(self.dir.join(parent)).unwrap();
                }
            }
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

    fn leaf(leaf_path: &Path) -> Option<&Path> {
        Some(leaf_path)
    }

    #[test]
    fn assemble_with_read_sections() {
        let dir = TestDir::new();
        dir.file("leaf.md", "## Goal\nDo the thing\n## Design\nMake it good\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter {
                read: vec!["Goal".to_string(), "Design".to_string()],
                ..Default::default()
            },
            body: "Instructions\n\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert_eq!(prompt, "Instructions\n\n## Goal\nDo the thing\n\n## Design\nMake it good\n");
    }

    #[test]
    fn assemble_section_order_follows_read() {
        let dir = TestDir::new();
        dir.file("leaf.md", "## Goal\nGoal content\n## Design\nDesign content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter {
                read: vec!["Design".to_string(), "Goal".to_string()],
                ..Default::default()
            },
            body: "Body\n\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert_eq!(prompt, "Body\n\n## Design\nDesign content\n\n## Goal\nGoal content\n");
    }

    #[test]
    fn assemble_missing_section_skipped() {
        let dir = TestDir::new();
        dir.file("leaf.md", "## Goal\nGoal content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter {
                read: vec!["Goal".to_string(), "Nonexistent".to_string()],
                ..Default::default()
            },
            body: "Body\n\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert_eq!(prompt, "Body\n\n## Goal\nGoal content\n");
    }

    #[test]
    fn assemble_empty_read_forwards_full_body() {
        let dir = TestDir::new();
        dir.file("leaf.md", "---\ntitle: Test\n---\nLeaf body content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "Actor body\n\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert_eq!(prompt, "Actor body\n\nLeaf body content\n");
    }

    #[test]
    fn assemble_empty_read_empty_file() {
        let dir = TestDir::new();
        dir.file("leaf.md", "");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "Body\n\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert_eq!(prompt, "Body\n\n");
    }

    #[test]
    fn assemble_read_section_includes_heading() {
        let dir = TestDir::new();
        dir.file("leaf.md", "## Goal\nGoal content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter {
                read: vec!["Goal".to_string()],
                ..Default::default()
            },
            body: "Body\n\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert!(prompt.contains("## Goal"));
    }

    #[test]
    fn assemble_strips_frontmatter() {
        let dir = TestDir::new();
        dir.file("leaf.md", "---\ntitle: Test\n---\nReal content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "Body\n\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert!(!prompt.contains("title: Test"));
        assert!(prompt.contains("Real content"));
    }

    #[test]
    fn assemble_target_file_name_variable() {
        let dir = TestDir::new();
        dir.file("01-core.md", "Leaf content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter {
                read: vec![],
                ..Default::default()
            },
            body: "File: ${target_file_name}\n\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("01-core.md")), dir.path()).unwrap();
        assert_eq!(prompt, "File: 01-core.md\n\nLeaf content\n");
    }

    #[test]
    fn assemble_filename_without_extension_prefix() {
        let dir = TestDir::new();
        dir.file("01-core.md", "Content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "Target: ${target_file_name}\n".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("01-core.md")), dir.path()).unwrap();
        assert_eq!(prompt, "Target: 01-core.md\n");
    }

    #[test]
    fn assemble_undefined_variable_left_unchanged() {
        let dir = TestDir::new();
        dir.file("leaf.md", "Content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "Hello ${UNDEFINED}\n${instruction_content}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert_eq!(prompt, "Hello ${UNDEFINED}\nContent\n");
    }

    #[test]
    fn assemble_target_dir_variable() {
        let dir = TestDir::new();
        dir.file("leaf.md", "Content\n");
        let actor = Actor {
            path: PathBuf::from("actors/actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "Target dir: ${target_dir}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert!(prompt.contains(dir.path().to_str().unwrap()));
    }

    #[test]
    fn assemble_cwd_variable() {
        let dir = TestDir::new();
        dir.file("leaf.md", "Content\n");
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "CWD: ${cwd}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert!(prompt.starts_with("CWD: "));
    }

    #[test]
    fn assemble_actor_dir_variable() {
        let dir = TestDir::new();
        dir.file("leaf.md", "Content\n");
        let actor = Actor {
            path: PathBuf::from("actors/planning/actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "Actor dir: ${actor_dir}".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&dir.path().join("leaf.md")), dir.path()).unwrap();
        assert_eq!(prompt, "Actor dir: actors/planning");
    }

    #[test]
    fn assemble_target_dir_with_sibling_path() {
        let dir = TestDir::new();
        let master = dir.path().join("master-plan");
        fs::create_dir_all(&master).unwrap();
        fs::write(master.join("01-core.md"), "Content\n").unwrap();
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "Output: ${target_dir}/../action-plan".to_string(),
        };
        let prompt = assemble_prompt(&actor, leaf(&master.join("01-core.md")), dir.path()).unwrap();
        assert!(prompt.contains("/action-plan"));
    }

    #[test]
    fn assemble_self_contained_with_source() {
        let dir = TestDir::new();
        dir.file(".ash/goal/01-vision.md", "# Vision\nBuild great things\n");
        let actor = Actor {
            path: PathBuf::from("actors/scaffold/01-plan.md"),
            frontmatter: ActorFrontmatter {
                source: vec!["goal".to_string()],
                ..Default::default()
            },
            body: "Plan: ${instruction_content}\nTarget: ${target_dir}".to_string(),
        };
        let prompt = assemble_prompt(&actor, None, dir.path()).unwrap();
        assert!(prompt.contains("Build great things"));
    }

    #[test]
    fn assemble_self_contained_target_dir_for_target() {
        let dir = TestDir::new();
        let actor = Actor {
            path: PathBuf::from("actors/plan.md"),
            frontmatter: ActorFrontmatter {
                source: vec!["goal".to_string()],
                target: Some("master-plan".to_string()),
                ..Default::default()
            },
            body: "Write to ${target_dir}".to_string(),
        };
        let prompt = assemble_prompt(&actor, None, dir.path()).unwrap();
        let expected = dir.path().join(".ash").join("master-plan").to_string_lossy().to_string();
        assert!(prompt.contains(&expected));
    }

    #[test]
    fn assemble_no_source_no_leaf_errors() {
        let dir = TestDir::new();
        let actor = Actor {
            path: PathBuf::from("actor.md"),
            frontmatter: ActorFrontmatter::default(),
            body: "body".to_string(),
        };
        let result = assemble_prompt(&actor, None, dir.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("no source"));
    }
}
