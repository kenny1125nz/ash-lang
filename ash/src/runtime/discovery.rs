use std::fs;
use std::path::Path;

use crate::runtime::actor::{self, Actor, ActorPipeline};

pub fn resolve_actors(
    leaf_path: Option<&Path>,
    actors_opt_out: bool,
    cli_actor_file: Option<&Path>,
    cli_actors_dir: Option<&Path>,
    root: &Path,
) -> Result<Option<ActorPipeline>, String> {
    if actors_opt_out {
        return Ok(None);
    }

    if let Some(file) = cli_actor_file {
        if !file.exists() {
            return Err(format!("actor file not found: {}", file.display()));
        }
        let content = fs::read_to_string(file)
            .map_err(|e| format!("failed to read actor file '{}': {}", file.display(), e))?;
        let (frontmatter, body) = actor::parse_actor_file(&content)?;
        let a = Actor {
            path: file.to_path_buf(),
            frontmatter,
            body: body.to_string(),
        };
        return Ok(Some(ActorPipeline::new(vec![a])));
    }

    if let Some(dir) = cli_actors_dir {
        let actors = actor::load_actors(dir)?;
        if actors.is_empty() {
            return Ok(None);
        }
        return Ok(Some(ActorPipeline::new(actors)));
    }

    let leaf_dir = match leaf_path {
        Some(lp) => lp.parent().unwrap_or(Path::new(".")),
        None => root,
    };
    let mut current = Some(leaf_dir);
    while let Some(dir) = current {
        let actors_dir = dir.join("actors");
        if actors_dir.is_dir() {
            let actors = actor::load_actors(&actors_dir)?;
            if !actors.is_empty() {
                return Ok(Some(ActorPipeline::new(actors)));
            }
        }
        if same_path(dir, root) {
            break;
        }
        current = dir.parent();
    }

    Ok(None)
}

fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    if let (Ok(ca), Ok(cb)) = (a.canonicalize(), b.canonicalize()) {
        return ca == cb;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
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
                .join(format!("ash-discovery-test-{}-{}", std::process::id(), id));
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

    #[test]
    fn opt_out_returns_none() {
        let d = TestDir::new();
        d.file("01-task.md", "# task");
        let leaf = d.path().join("01-task.md");
        let result = resolve_actors(Some(&leaf), true, None, None, d.path());
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn cli_single_actor_file() {
        let d = TestDir::new();
        d.file("actor.md", "---\nagent: opencode\n---\nReview this");
        let leaf = d.path().join("01-task.md");
        d.file("01-task.md", "# task");
        let actor_path = d.path().join("actor.md");
        let result = resolve_actors(Some(&leaf), false, Some(&actor_path), None, d.path());
        let pipeline = result.unwrap().unwrap();
        assert_eq!(pipeline.actors.len(), 1);
        assert!(pipeline.actors[0].path.ends_with("actor.md"));
    }

    #[test]
    fn cli_single_actor_file_missing() {
        let d = TestDir::new();
        let leaf = d.path().join("01-task.md");
        let missing = Path::new("/nonexistent/actor.md");
        let result = resolve_actors(Some(&leaf), false, Some(missing), None, d.path());
        assert!(result.is_err());
    }

    #[test]
    fn cli_actors_dir() {
        let d = TestDir::new();
        let actors_dir = d.path().join("my-actors");
        fs::create_dir_all(&actors_dir).unwrap();
        fs::write(actors_dir.join("01-a.md"), "---\n---\nactor a").unwrap();
        fs::write(actors_dir.join("02-b.md"), "---\n---\nactor b").unwrap();
        let leaf = d.path().join("01-task.md");
        d.file("01-task.md", "# task");
        let result = resolve_actors(Some(&leaf), false, None, Some(&actors_dir), d.path());
        let pipeline = result.unwrap().unwrap();
        assert_eq!(pipeline.actors.len(), 2);
        assert!(pipeline.actors[0].path.ends_with("01-a.md"));
        assert!(pipeline.actors[1].path.ends_with("02-b.md"));
    }

    #[test]
    fn cli_actors_dir_empty() {
        let d = TestDir::new();
        let actors_dir = d.path().join("empty-actors");
        fs::create_dir_all(&actors_dir).unwrap();
        let leaf = d.path().join("01-task.md");
        d.file("01-task.md", "# task");
        let result = resolve_actors(Some(&leaf), false, None, Some(&actors_dir), d.path());
        let pipeline = result.unwrap();
        assert!(pipeline.is_none());
    }

    #[test]
    fn nearest_actors_folder() {
        let d = TestDir::new();
        let tasks_dir = d.path().join("tasks").join("01-foo");
        fs::create_dir_all(&tasks_dir).unwrap();
        fs::write(tasks_dir.join("01-leaf.md"), "# leaf").unwrap();
        let actors_dir = tasks_dir.join("actors");
        fs::create_dir_all(&actors_dir).unwrap();
        fs::write(actors_dir.join("01-x.md"), "---\n---\nactor x").unwrap();
        let leaf = tasks_dir.join("01-leaf.md");
        let result = resolve_actors(Some(&leaf), false, None, None, d.path());
        let pipeline = result.unwrap().unwrap();
        assert_eq!(pipeline.actors.len(), 1);
        assert!(pipeline.actors[0].path.ends_with("01-x.md"));
    }

    #[test]
    fn nearest_actors_walks_up() {
        let d = TestDir::new();
        let actors_dir = d.path().join("actors");
        fs::create_dir_all(&actors_dir).unwrap();
        fs::write(actors_dir.join("01-root.md"), "---\n---\nroot actor").unwrap();
        let deep_dir = d.path().join("a").join("b").join("c");
        fs::create_dir_all(&deep_dir).unwrap();
        let leaf = deep_dir.join("01-leaf.md");
        fs::write(&leaf, "# leaf").unwrap();
        let result = resolve_actors(Some(&leaf), false, None, None, d.path());
        let pipeline = result.unwrap().unwrap();
        assert_eq!(pipeline.actors.len(), 1);
        assert!(pipeline.actors[0].path.ends_with("01-root.md"));
    }

    #[test]
    fn nearest_actors_stops_at_root() {
        let d = TestDir::new();
        let outside = d.path().parent().unwrap().join("actors");
        let _ = fs::create_dir_all(&outside);
        fs::write(outside.join("01-outside.md"), "---\n---\noutside").unwrap();
        let leaf = d.path().join("01-task.md");
        fs::write(&leaf, "# task").unwrap();
        let result = resolve_actors(Some(&leaf), false, None, None, d.path());
        let pipeline = result.unwrap();
        assert!(pipeline.is_none());
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn nearest_actors_overrides_parent() {
        let d = TestDir::new();
        let parent_actors = d.path().join("actors");
        fs::create_dir_all(&parent_actors).unwrap();
        fs::write(parent_actors.join("01-a.md"), "---\n---\nparent actor").unwrap();
        let sub_dir = d.path().join("01-sub");
        fs::create_dir_all(&sub_dir).unwrap();
        let sub_actors = sub_dir.join("actors");
        fs::create_dir_all(&sub_actors).unwrap();
        fs::write(sub_actors.join("01-b.md"), "---\n---\nsub actor").unwrap();
        let leaf = sub_dir.join("01-leaf.md");
        fs::write(&leaf, "# leaf").unwrap();
        let result = resolve_actors(Some(&leaf), false, None, None, d.path());
        let pipeline = result.unwrap().unwrap();
        assert_eq!(pipeline.actors.len(), 1);
        assert!(pipeline.actors[0].path.ends_with("01-b.md"));
    }

    #[test]
    fn no_actors_anywhere_returns_none() {
        let d = TestDir::new();
        let leaf = d.path().join("01-task.md");
        fs::write(&leaf, "# task").unwrap();
        let result = resolve_actors(Some(&leaf), false, None, None, d.path());
        let pipeline = result.unwrap();
        assert!(pipeline.is_none());
    }

    #[test]
    fn cli_overrides_tree_actors() {
        let d = TestDir::new();
        let tree_actors = d.path().join("actors");
        fs::create_dir_all(&tree_actors).unwrap();
        fs::write(tree_actors.join("01-tree.md"), "---\n---\ntree actor").unwrap();
        let cli_dir = d.path().join("cli-actors");
        fs::create_dir_all(&cli_dir).unwrap();
        fs::write(cli_dir.join("01-cli.md"), "---\n---\ncli actor").unwrap();
        let leaf = d.path().join("01-task.md");
        fs::write(&leaf, "# task").unwrap();
        let result = resolve_actors(Some(&leaf), false, None, Some(&cli_dir), d.path());
        let pipeline = result.unwrap().unwrap();
        assert_eq!(pipeline.actors.len(), 1);
        assert!(pipeline.actors[0].path.ends_with("01-cli.md"));
    }

    #[test]
    fn backward_compat_resolve_actors_with_leaf() {
        let d = TestDir::new();
        let actors_dir = d.path().join("actors");
        fs::create_dir_all(&actors_dir).unwrap();
        fs::write(actors_dir.join("01-plan.md"), "---\nagent: opencode\n---\nPlan step").unwrap();
        fs::write(actors_dir.join("02-exec.md"), "---\n---\nExecute step").unwrap();
        let leaf = d.path().join("01-task.md");
        fs::write(&leaf, "# task").unwrap();
        let result = resolve_actors(Some(&leaf), false, None, None, d.path());
        let pipeline = result.unwrap().unwrap();
        assert_eq!(pipeline.actors.len(), 2);
        assert!(pipeline.actors[0].path.ends_with("01-plan.md"));
        assert!(pipeline.actors[1].path.ends_with("02-exec.md"));
        assert_eq!(pipeline.actors[0].frontmatter.agent.as_deref(), Some("opencode"));
    }

    #[test]
    fn resolve_actors_without_leaf_uses_root() {
        let d = TestDir::new();
        let actors_dir = d.path().join("actors");
        fs::create_dir_all(&actors_dir).unwrap();
        fs::write(actors_dir.join("01-root.md"), "---\n---\nroot actor").unwrap();
        let result = resolve_actors(None, false, None, None, d.path());
        let pipeline = result.unwrap().unwrap();
        assert_eq!(pipeline.actors.len(), 1);
        assert!(pipeline.actors[0].path.ends_with("01-root.md"));
    }

    #[test]
    fn resolve_actors_without_leaf_no_actors() {
        let d = TestDir::new();
        let result = resolve_actors(None, false, None, None, d.path());
        let pipeline = result.unwrap();
        assert!(pipeline.is_none());
    }
}
