use std::fs;
use std::path::Path;

use crate::runtime::sections;
use crate::runtime::actor::Actor;
use crate::runtime::interpolation::Interpolation;
use crate::AshError;

pub fn assemble_prompt(actor: &Actor, leaf_path: &Path, root_dir: &Path) -> Result<String, String> {
    let file_name = leaf_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");

    let target_dir = root_dir
        .to_str()
        .unwrap_or(".");

    let actor_dir = actor
        .path
        .parent()
        .and_then(|p| p.to_str())
        .unwrap_or(".");

    let cwd = std::env::current_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| ".".to_string());

    let instruction_content = if actor.frontmatter.read.is_empty() {
        let content = fs::read_to_string(leaf_path)
            .map_err(|e| format!("failed to read leaf file '{}': {}", leaf_path.display(), e))?;
        strip_frontmatter(&content).to_string()
    } else {
        let sections_map = sections::extract_sections(leaf_path, &actor.frontmatter.read)?;
        let mut parts: Vec<String> = Vec::new();
        for section_name in &actor.frontmatter.read {
            if let Some(content) = sections_map.get(section_name) {
                parts.push(content.clone());
            }
        }
        parts.join("\n")
    };

    Interpolation::resolve(
        &actor.body,
        move |name| match name {
            "target_file_name" => Some(file_name.to_string()),
            "target_dir" => Some(target_dir.to_string()),
            "actor_dir" => Some(actor_dir.to_string()),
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("01-core.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("01-core.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &dir.path().join("leaf.md"), dir.path()).unwrap();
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
        let prompt = assemble_prompt(&actor, &master.join("01-core.md"), dir.path()).unwrap();
        assert!(prompt.contains("/action-plan"));
    }
}
