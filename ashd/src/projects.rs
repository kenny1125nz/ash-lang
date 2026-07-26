use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use uuid::Uuid;

pub const CANONICAL_CONTAINERS: &[&str] = &[
    "goal",
    "design",
    "master-plan",
    "action-plan",
    "quality",
    "actors",
];

pub const CONTAINER_DISPLAY_NAMES: &[&str] = &[
    "Goal",
    "Design",
    "Master-plan",
    "Action-plan",
    "Quality",
    "Actors",
];

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TreeNode {
    Container {
        name: String,
        children: Vec<TreeNode>,
    },
    File {
        name: String,
        path: String,
    },
}

pub struct ProjectStore {
    projects: Mutex<HashMap<String, PathBuf>>,
}

impl ProjectStore {
    pub fn new() -> Self {
        ProjectStore {
            projects: Mutex::new(HashMap::new()),
        }
    }

    pub fn add(&self, id: String, path: PathBuf) {
        self.projects.lock().unwrap().insert(id, path);
    }

    pub fn get(&self, id: &str) -> Option<PathBuf> {
        self.projects.lock().unwrap().get(id).cloned()
    }
}

pub fn generate_project_id() -> String {
    Uuid::new_v4().to_string()
}

pub fn validate_and_canonicalize(raw_path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(raw_path);
    if !path.is_absolute() {
        return Err("path must be absolute".into());
    }
    if !path.exists() {
        return Err("path does not exist".into());
    }
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("cannot resolve path: {}", e))?;
    Ok(canonical)
}

pub fn scaffold_project(project_root: &Path) -> Result<(), String> {
    let ash_path = project_root.join("ash");
    if ash_path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&ash_path)
        .map_err(|e| format!("failed to create ash/ directory: {}", e))?;
    for container in CANONICAL_CONTAINERS {
        std::fs::create_dir_all(ash_path.join(container))
            .map_err(|e| format!("failed to create ash/{}/: {}", container, e))?;
    }
    let config_path = ash_path.join("config.yml");
    if !config_path.exists() {
        std::fs::write(&config_path, "# ash-studio configuration\n")
            .map_err(|e| format!("failed to write config: {}", e))?;
    }
    Ok(())
}

pub fn build_tree(project_root: &Path) -> Result<Vec<TreeNode>, String> {
    let ash_path = project_root.join("ash");
    if !ash_path.exists() || !ash_path.is_dir() {
        return Err("project does not contain ash/ directory".into());
    }
    let mut containers = Vec::new();
    for (dir_name, display_name) in CANONICAL_CONTAINERS.iter().zip(CONTAINER_DISPLAY_NAMES.iter())
    {
        let container_path = ash_path.join(dir_name);
        let children = if container_path.is_dir() {
            list_md_files(&container_path, project_root)?
        } else {
            Vec::new()
        };
        containers.push(TreeNode::Container {
            name: display_name.to_string(),
            children,
        });
    }
    Ok(containers)
}

fn list_md_files(dir: &Path, project_root: &Path) -> Result<Vec<TreeNode>, String> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory {:?}: {}", dir, e))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry.path().extension().map(|ext| ext == "md").unwrap_or(false)
        })
        .collect();
    entries.sort_by_key(|e| e.file_name());
    let mut files = Vec::new();
    for entry in entries {
        let file_name = entry.file_name().to_string_lossy().to_string();
        let rel_path = entry
            .path()
            .strip_prefix(project_root)
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|_| entry.path())
            .to_string_lossy()
            .to_string();
        files.push(TreeNode::File {
            name: file_name.trim_end_matches(".md").to_string(),
            path: rel_path,
        });
    }
    Ok(files)
}

pub fn read_file_content(project_root: &Path, rel_path: &str) -> Result<String, String> {
    let requested_path = PathBuf::from(rel_path);
    if requested_path.is_absolute() {
        return Err("path must be relative".into());
    }
    let full_path = project_root.join(&requested_path);
    let canonical = full_path
        .canonicalize()
        .map_err(|_| "file not found or inaccessible".to_string())?;
    let ash_canonical = project_root.join("ash").canonicalize().map_err(|_| {
        "ash/ directory not found or inaccessible".to_string()
    })?;
    if !canonical.starts_with(&ash_canonical) {
        return Err("path escapes ash/ directory".into());
    }
    if !canonical.is_file() {
        return Err("not a file".into());
    }
    std::fs::read_to_string(&canonical).map_err(|e| format!("failed to read file: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_project(path: &Path) {
        let ash = path.join("ash");
        std::fs::create_dir_all(ash.join("goal")).unwrap();
        std::fs::create_dir_all(ash.join("design")).unwrap();
        std::fs::create_dir_all(ash.join("master-plan")).unwrap();
        std::fs::create_dir_all(ash.join("action-plan")).unwrap();
        std::fs::create_dir_all(ash.join("quality")).unwrap();
        std::fs::create_dir_all(ash.join("actors")).unwrap();
        std::fs::write(
            ash.join("goal").join("01-vision.md"),
            "# Vision\n\nSample content",
        )
        .unwrap();
        std::fs::write(
            ash.join("design").join("01-ui-ux.md"),
            "# UI/UX\n\nDesign content",
        )
        .unwrap();
        std::fs::write(
            ash.join("design").join("02-tech-decisions.md"),
            "# Tech Decisions\n\nMore design",
        )
        .unwrap();
    }

    #[test]
    fn test_tree_builder_returns_correct_structure() {
        let tmp = std::env::temp_dir().join("ashd-test-tree-builder");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        create_test_project(&tmp);

        let tree = build_tree(&tmp).expect("tree should be built");
        assert_eq!(tree.len(), 6, "should have 6 containers");

        let goal = &tree[0];
        match goal {
            TreeNode::Container { name, children } => {
                assert_eq!(name, "Goal");
                assert_eq!(children.len(), 1);
                match &children[0] {
                    TreeNode::File { name, path } => {
                        assert_eq!(name, "01-vision");
                        assert!(path.ends_with("ash/goal/01-vision.md"));
                    }
                    _ => panic!("expected file node"),
                }
            }
            _ => panic!("expected container node"),
        }

        let design = &tree[1];
        match design {
            TreeNode::Container { name, children } => {
                assert_eq!(name, "Design");
                assert_eq!(children.len(), 2);
                match &children[0] {
                    TreeNode::File { name, .. } => assert_eq!(name, "01-ui-ux"),
                    _ => panic!("expected file node"),
                }
                match &children[1] {
                    TreeNode::File { name, .. } => assert_eq!(name, "02-tech-decisions"),
                    _ => panic!("expected file node"),
                }
            }
            _ => panic!("expected container node"),
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_tree_builder_handles_empty_containers() {
        let tmp = std::env::temp_dir().join("ashd-test-tree-empty");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::create_dir_all(tmp.join("ash").join("goal")).unwrap();

        let tree = build_tree(&tmp).expect("tree should be built");
        assert_eq!(tree.len(), 6);
        match &tree[0] {
            TreeNode::Container { name, children } => {
                assert_eq!(name, "Goal");
                assert!(children.is_empty());
            }
            _ => panic!("expected container"),
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_tree_builder_rejects_missing_ash() {
        let tmp = std::env::temp_dir().join("ashd-test-no-ash");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let result = build_tree(&tmp);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .contains("does not contain ash/ directory"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_tree_builder_sorts_files_numerically() {
        let tmp = std::env::temp_dir().join("ashd-test-sort");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("ash").join("goal")).unwrap();
        std::fs::write(tmp.join("ash").join("goal").join("02-second.md"), "").unwrap();
        std::fs::write(tmp.join("ash").join("goal").join("01-first.md"), "").unwrap();
        std::fs::write(tmp.join("ash").join("goal").join("10-tenth.md"), "").unwrap();

        let tree = build_tree(&tmp).expect("tree should be built");
        match &tree[0] {
            TreeNode::Container { children, .. } => {
                assert_eq!(children.len(), 3);
                match &children[0] {
                    TreeNode::File { name, .. } => assert_eq!(name, "01-first"),
                    _ => panic!("expected file"),
                }
                match &children[1] {
                    TreeNode::File { name, .. } => assert_eq!(name, "02-second"),
                    _ => panic!("expected file"),
                }
                match &children[2] {
                    TreeNode::File { name, .. } => assert_eq!(name, "10-tenth"),
                    _ => panic!("expected file"),
                }
            }
            _ => panic!("expected container"),
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_scaffolding_creates_all_containers() {
        let tmp = std::env::temp_dir().join("ashd-test-scaffold");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        scaffold_project(&tmp).expect("scaffolding should succeed");

        let ash = tmp.join("ash");
        assert!(ash.exists());
        for container in CANONICAL_CONTAINERS {
            let path = ash.join(container);
            assert!(path.exists(), "container {:?} should exist", path);
            assert!(path.is_dir(), "container {:?} should be a directory", path);
        }
        assert!(ash.join("config.yml").exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_scaffolding_is_idempotent() {
        let tmp = std::env::temp_dir().join("ashd-test-scaffold-idempotent");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        scaffold_project(&tmp).expect("first scaffold should succeed");
        let tree1 = build_tree(&tmp).expect("first tree should succeed");
        scaffold_project(&tmp).expect("second scaffold should succeed (idempotent)");
        let tree2 = build_tree(&tmp).expect("second tree should succeed");

        assert_eq!(
            format!("{:?}", tree1),
            format!("{:?}", tree2),
            "tree should be unchanged after idempotent scaffold"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_file_content_returns_exact_content() {
        let tmp = std::env::temp_dir().join("ashd-test-file-content");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        create_test_project(&tmp);

        let content = read_file_content(&tmp, "ash/goal/01-vision.md")
            .expect("should read file content");
        assert_eq!(content, "# Vision\n\nSample content");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_file_content_rejects_path_traversal() {
        let tmp = std::env::temp_dir().join("ashd-test-path-traversal");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        create_test_project(&tmp);

        let result = read_file_content(&tmp, "../../etc/passwd");
        assert!(result.is_err(), "path traversal should be rejected");
        let err = result.unwrap_err();
        assert!(
            err.contains("escapes") || err.contains("not found") || err.contains("inaccessible"),
            "error should mention escape/not found, got: {}",
            err
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_file_content_rejects_absolute_path() {
        let tmp = std::env::temp_dir().join("ashd-test-absolute-path");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        create_test_project(&tmp);

        let result = read_file_content(
            &tmp,
            &tmp.join("ash/goal/01-vision.md").to_string_lossy(),
        );
        assert!(result.is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_validate_and_canonicalize_rejects_relative() {
        let result = validate_and_canonicalize("relative/path");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("absolute"));
    }

    #[test]
    fn test_validate_and_canonicalize_rejects_nonexistent() {
        let result = validate_and_canonicalize("/tmp/ashd-nonexistent-path-12345");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("does not exist"));
    }

    #[test]
    fn test_validate_and_canonicalize_accepts_valid() {
        let tmp = std::env::temp_dir().join("ashd-test-validate-valid");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let result = validate_and_canonicalize(tmp.to_str().unwrap());
        assert!(result.is_ok());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_project_store_add_and_get() {
        let store = ProjectStore::new();
        let id = "test-id".to_string();
        let path = PathBuf::from("/tmp/test-path");
        store.add(id.clone(), path.clone());
        assert_eq!(store.get(&id), Some(path));
        assert_eq!(store.get("unknown"), None);
    }

    #[test]
    fn test_scaffold_and_build_tree_end_to_end() {
        let tmp = std::env::temp_dir().join("ashd-test-e2e");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        scaffold_project(&tmp).expect("scaffold");
        let tree = build_tree(&tmp).expect("build tree");

        // All 6 containers should exist, all empty
        assert_eq!(tree.len(), 6);
        for node in &tree {
            match node {
                TreeNode::Container { name, children } => {
                    assert!(children.is_empty(), "{} should be empty", name);
                }
                _ => panic!("expected container"),
            }
        }

        // Now add files
        std::fs::write(tmp.join("ash").join("goal").join("01-vision.md"), "# V").unwrap();
        std::fs::write(tmp.join("ash").join("design").join("01-ui.md"), "# U").unwrap();

        let tree = build_tree(&tmp).expect("rebuild tree");
        match &tree[0] {
            TreeNode::Container { name, children } => {
                assert_eq!(name, "Goal");
                assert_eq!(children.len(), 1);
            }
            _ => panic!("expected container"),
        }
        match &tree[1] {
            TreeNode::Container { name, children } => {
                assert_eq!(name, "Design");
                assert_eq!(children.len(), 1);
            }
            _ => panic!("expected container"),
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
