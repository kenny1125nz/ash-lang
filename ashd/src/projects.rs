use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::execution_state::{load_execution_store, LastRun};

const SCAFFOLD_CONTAINERS: &[&str] = &[
    "goal",
    "design",
    "master-plan",
    "action-plan",
    "quality",
    "actors",
];

#[derive(Debug, Default, Serialize)]
pub struct ActorFrontmatter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub read: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct TreeNode {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<TreeNode>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_run: Option<LastRun>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<ActorFrontmatter>,
}

impl TreeNode {
    fn container(name: &str, children: Vec<TreeNode>) -> Self {
        TreeNode {
            name: name.to_string(),
            children: Some(children),
            status: None,
            last_run: None,
            metadata: None,
        }
    }

    fn file(name: &str) -> Self {
        TreeNode {
            name: name.to_string(),
            children: None,
            status: None,
            last_run: None,
            metadata: None,
        }
    }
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

    pub fn all(&self) -> HashMap<String, PathBuf> {
        self.projects.lock().unwrap().clone()
    }
}

pub fn derive_project_id(path: &Path) -> String {
    hex::encode(path.to_string_lossy().as_bytes())
}

pub fn projects_file_path() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let dir = PathBuf::from(home).join(".ashd");
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("failed to create ~/.ashd/: {}", e))?;
    Ok(dir.join("projects.json"))
}

pub fn load_persisted_projects() -> Result<Vec<(String, PathBuf)>, String> {
    let file_path = projects_file_path()?;
    if !file_path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(&file_path)
        .map_err(|e| format!("failed to read projects file: {}", e))?;
    let map: HashMap<String, String> = serde_json::from_str(&content)
        .map_err(|e| format!("failed to parse projects file: {}", e))?;
    let mut valid = Vec::new();
    for (id, path_str) in map {
        let pb = PathBuf::from(&path_str);
        if pb.exists() {
            valid.push((id, pb));
        }
    }
    Ok(valid)
}

pub fn save_project_to_file(id: &str, path: &Path) -> Result<(), String> {
    let file_path = projects_file_path()?;
    let mut map: HashMap<String, String> = if file_path.exists() {
        let content = std::fs::read_to_string(&file_path)
            .map_err(|e| format!("failed to read projects file: {}", e))?;
        if content.trim().is_empty() {
            HashMap::new()
        } else {
            serde_json::from_str(&content).unwrap_or_default()
        }
    } else {
        HashMap::new()
    };
    map.insert(id.to_string(), path.to_string_lossy().to_string());
    let json = serde_json::to_string_pretty(&map)
        .map_err(|e| format!("failed to serialize projects: {}", e))?;
    std::fs::write(&file_path, json)
        .map_err(|e| format!("failed to write projects file: {}", e))?;
    Ok(())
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
    let ash_path = project_root.join(".ash");
    if ash_path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&ash_path)
        .map_err(|e| format!("failed to create .ash/ directory: {}", e))?;
    for container in SCAFFOLD_CONTAINERS {
        std::fs::create_dir_all(ash_path.join(container))
            .map_err(|e| format!("failed to create .ash/{}/: {}", container, e))?;
    }
    let config_path = ash_path.join("config.yml");
    if !config_path.exists() {
        std::fs::write(&config_path, "# ash-studio configuration\n")
            .map_err(|e| format!("failed to write config: {}", e))?;
    }
    // Create .gitignore to ignore runtime artifacts
    let gitignore_path = ash_path.join(".gitignore");
    if !gitignore_path.exists() {
        let _ = std::fs::write(&gitignore_path, "execution_state.json\n");
    }
    Ok(())
}

fn derive_display_name(dir_name: &str) -> String {
    debug_assert!(!dir_name.is_empty(), "dir_name should not be empty");
    let mut chars = dir_name.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().to_string() + chars.as_str(),
    }
}

fn dir_has_subdirectories(dir: &Path) -> Result<bool, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory {:?}: {}", dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("failed to read entry in {:?}: {}", dir, e))?;
        if entry.path().is_dir() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn annotate_tree(
    node: &mut TreeNode,
    base_rel_path: &str,
    store: &crate::execution_state::ExecutionStore,
) {
    if let Some(ref mut children) = node.children {
        for child in children.iter_mut() {
            let child_path = format!("{}/{}", base_rel_path, child.name);
            annotate_tree(child, &child_path, store);
        }
    } else {
        // Lowercase the constructed path to match execution store entries,
        // which use actual filesystem paths (always lowercase).
        let lc_path = base_rel_path.to_lowercase();
        if let Some((status, last_run)) = store.status_for_path(&lc_path) {
            node.status = Some(status);
            node.last_run = last_run;
        }
    }
}

pub fn build_tree(project_root: &Path) -> Result<TreeNode, String> {
    let ash_path = project_root.join(".ash");
    if !ash_path.exists() || !ash_path.is_dir() {
        return Err("project does not contain .ash/ directory".into());
    }
    let root_name = project_root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| project_root.to_string_lossy().to_string());

    let mut entries: Vec<_> = std::fs::read_dir(&ash_path)
        .map_err(|e| format!("failed to read .ash/ directory: {}", e))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .collect();
    entries.sort_by_key(|e| e.file_name());

    let mut containers = Vec::new();
    for entry in entries {
        let dir_name = entry.file_name().to_string_lossy().to_string();
        let container_path = ash_path.join(&dir_name);
        let children = if dir_has_subdirectories(&container_path)? {
            list_actor_tree(&container_path)?
        } else {
            list_md_files(&container_path)?
        };
        let display_name = derive_display_name(&dir_name);
        containers.push(TreeNode::container(&display_name, children));
    }

    Ok(TreeNode {
        name: root_name,
        children: Some(containers),
        status: None,
        last_run: None,
        metadata: None,
    })
}

fn list_md_files(dir: &Path) -> Result<Vec<TreeNode>, String> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory {:?}: {}", dir, e))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry.path().extension().map(|ext| ext == "md").unwrap_or(false)
        })
        .collect();
    entries.sort_by_key(|e| e.file_name());
    Ok(entries
        .iter()
        .map(|entry| TreeNode::file(&entry.file_name().to_string_lossy()))
        .collect())
}

fn list_actor_tree(dir: &Path) -> Result<Vec<TreeNode>, String> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory {:?}: {}", dir, e))?
        .filter_map(|entry| entry.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());

    let mut nodes = Vec::new();
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            let children = list_actor_tree(&path)?;
            nodes.push(TreeNode::container(&name, children));
        } else if path.extension().map(|ext| ext == "md").unwrap_or(false) {
            let metadata = read_actor_metadata(&path);
            nodes.push(TreeNode {
                name,
                children: None,
                status: None,
                last_run: None,
                metadata: Some(metadata),
            });
        }
    }
    Ok(nodes)
}

fn read_actor_metadata(path: &Path) -> ActorFrontmatter {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return ActorFrontmatter::default(),
    };
    parse_actor_frontmatter(&content)
}

fn parse_actor_frontmatter(content: &str) -> ActorFrontmatter {
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return ActorFrontmatter::default();
    }
    let after_first = &trimmed[3..];
    let end = if let Some(pos) = after_first.find("\n---") {
        pos
    } else {
        return ActorFrontmatter::default();
    };
    let fm_block = &after_first[..end];
    parse_actor_frontmatter_lines(fm_block)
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
                "model" | "agent" | "role" => {
                    let val = val_raw.trim_matches('"').trim_matches('\'').to_string();
                    if val.is_empty() {
                        continue;
                    }
                    match key {
                        "model" => fm.model = Some(val),
                        "agent" => fm.agent = Some(val),
                        "role" => fm.role = Some(val),
                        _ => unreachable!(),
                    }
                }
                "read" => {
                    if val_raw.is_empty() {
                        fm.read = Vec::new();
                    } else {
                        fm.read = val_raw.split(',').map(|s| s.trim().to_string()).collect();
                    }
                }
                _ => {}
            }
        }
    }
    fm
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
    let ash_canonical = project_root
        .join(".ash")
        .canonicalize()
        .map_err(|_| ".ash/ directory not found or inaccessible".to_string())?;
    if !canonical.starts_with(&ash_canonical) {
        return Err("path traversal rejected".into());
    }
    if !canonical.is_file() {
        return Err("not a file".into());
    }
    std::fs::read_to_string(&canonical).map_err(|e| format!("failed to read file: {}", e))
}

pub fn read_assignments(project_root: &Path) -> Result<String, String> {
    let path = project_root.join(".ash/.assignments.json");
    if !path.exists() {
        return Ok("{}".to_string());
    }
    std::fs::read_to_string(&path).map_err(|e| format!("failed to read assignments: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_project(path: &Path) {
        let ash = path.join(".ash");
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
        let root_name = tmp.file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(tree.name, root_name);
        let containers = tree.children.as_ref().expect("root should have children");
        assert_eq!(containers.len(), 6, "should have 6 containers");

        let goal = containers.iter().find(|c| c.name == "Goal").expect("Goal container");
        let goal_children = goal.children.as_ref().expect("Goal should have children");
        assert_eq!(goal_children.len(), 1);
        assert_eq!(goal_children[0].name, "01-vision.md");

        let design = containers.iter().find(|c| c.name == "Design").expect("Design container");
        let design_children = design.children.as_ref().expect("Design should have children");
        assert_eq!(design_children.len(), 2);
        assert_eq!(design_children[0].name, "01-ui-ux.md");
        assert_eq!(design_children[1].name, "02-tech-decisions.md");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_tree_builder_handles_empty_containers() {
        let tmp = std::env::temp_dir().join("ashd-test-tree-empty");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        for dir in &["goal", "design", "master-plan", "action-plan", "quality", "actors"] {
            std::fs::create_dir_all(tmp.join(".ash").join(dir)).unwrap();
        }

        let tree = build_tree(&tmp).expect("tree should be built");
        let containers = tree.children.as_ref().expect("root should have children");
        assert_eq!(containers.len(), 6);
        let goal = containers.iter().find(|c| c.name == "Goal").expect("Goal container");
        let goal_children = goal.children.as_ref().expect("Goal should have children");
        assert!(goal_children.is_empty());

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
            .contains("does not contain .ash/ directory"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_tree_builder_sorts_files_numerically() {
        let tmp = std::env::temp_dir().join("ashd-test-sort");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("02-second.md"), "").unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("01-first.md"), "").unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("10-tenth.md"), "").unwrap();

        let tree = build_tree(&tmp).expect("tree should be built");
        let containers = tree.children.as_ref().expect("root should have children");
        let goal = containers.iter().find(|c| c.name == "Goal").expect("Goal container");
        let goal_children = goal.children.as_ref().expect("Goal should have children");
        assert_eq!(goal_children.len(), 3);
        assert_eq!(goal_children[0].name, "01-first.md");
        assert_eq!(goal_children[1].name, "02-second.md");
        assert_eq!(goal_children[2].name, "10-tenth.md");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_scaffolding_creates_all_containers() {
        let tmp = std::env::temp_dir().join("ashd-test-scaffold");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        scaffold_project(&tmp).expect("scaffolding should succeed");

        let ash = tmp.join(".ash");
        assert!(ash.exists());
        for container in SCAFFOLD_CONTAINERS {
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

        let content = read_file_content(&tmp, ".ash/goal/01-vision.md")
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
            err.contains("path traversal rejected"),
            "error should mention path traversal rejected, got: {}",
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
            &tmp.join(".ash").join("goal").join("01-vision.md").to_string_lossy(),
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

        let containers = tree.children.as_ref().expect("root should have children");
        assert_eq!(containers.len(), 6);
        for node in containers {
            let node_children = node.children.as_ref().expect("container should have children");
            assert!(node_children.is_empty(), "{} should be empty", node.name);
        }

        std::fs::write(tmp.join(".ash").join("goal").join("01-vision.md"), "# V").unwrap();
        std::fs::write(tmp.join(".ash").join("design").join("01-ui.md"), "# U").unwrap();

        let tree = build_tree(&tmp).expect("rebuild tree");
        let containers = tree.children.as_ref().expect("root should have children");
        let goal = containers.iter().find(|c| c.name == "Goal").expect("Goal container");
        assert_eq!(goal.children.as_ref().unwrap().len(), 1);
        let design = containers.iter().find(|c| c.name == "Design").expect("Design container");
        assert_eq!(design.children.as_ref().unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_derive_project_id_is_deterministic() {
        let path = PathBuf::from("/home/user/my-project");
        let id1 = derive_project_id(&path);
        let id2 = derive_project_id(&path);
        assert_eq!(id1, id2);
        assert!(!id1.is_empty());
    }

    #[test]
    fn test_derive_project_id_is_url_safe() {
        let path = PathBuf::from("/tmp/test proj!");
        let id = derive_project_id(&path);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    }

    static HOME_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn with_fake_home<F: FnOnce()>(f: F) {
        let _guard = HOME_MUTEX.lock().unwrap();
        let original_home = std::env::var("HOME").ok();
        let fake_home = std::env::temp_dir().join("ashd-test-home");
        let _ = std::fs::create_dir_all(&fake_home);
        std::env::set_var("HOME", fake_home.to_str().unwrap());
        f();
        match original_home {
            Some(h) => std::env::set_var("HOME", h),
            None => std::env::remove_var("HOME"),
        }
        let _ = std::fs::remove_dir_all(&fake_home);
    }

    #[test]
    fn test_persistence_save_and_load() {
        with_fake_home(|| {
            let tmp_dir = std::env::temp_dir().join("ashd-test-persistence");
            let _ = std::fs::remove_dir_all(&tmp_dir);
            std::fs::create_dir_all(&tmp_dir).unwrap();

            let project_path = tmp_dir.join("proj");
            std::fs::create_dir_all(project_path.join(".ash").join("goal")).unwrap();

            let id = derive_project_id(&project_path);
            save_project_to_file(&id, &project_path).expect("save should succeed");

            let loaded = load_persisted_projects().expect("load should succeed");
            assert!(loaded.iter().any(|(lid, lpath)| lid == &id && lpath == &project_path),
                "saved project should appear in loaded projects");

            let _ = std::fs::remove_dir_all(&tmp_dir);
        });
    }

    #[test]
    fn test_persistence_skips_missing_paths() {
        with_fake_home(|| {
            let tmp_dir = std::env::temp_dir().join("ashd-test-persistence-skip");
            let _ = std::fs::remove_dir_all(&tmp_dir);
            std::fs::create_dir_all(&tmp_dir).unwrap();

            let valid_path = tmp_dir.join("valid-proj");
            std::fs::create_dir_all(valid_path.join(".ash").join("goal")).unwrap();

            let missing_path = tmp_dir.join("gone-proj");

            let id_valid = derive_project_id(&valid_path);
            let id_missing = derive_project_id(&missing_path);

            save_project_to_file(&id_valid, &valid_path).unwrap();
            save_project_to_file(&id_missing, &missing_path).unwrap();

            let loaded = load_persisted_projects().expect("load should succeed");
            assert!(loaded.iter().any(|(id, _)| id == &id_valid));
            assert!(!loaded.iter().any(|(id, _)| id == &id_missing));

            let _ = std::fs::remove_dir_all(&tmp_dir);
        });
    }

    #[test]
    fn test_build_tree_root_shape() {
        let tmp = std::env::temp_dir().join("ashd-test-tree-shape");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        create_test_project(&tmp);

        let tree = build_tree(&tmp).expect("tree should be built");

        let json = serde_json::to_value(&tree).expect("should serialize");
        assert!(json.is_object());
        assert_eq!(json["name"].as_str().unwrap(), tmp.file_name().unwrap().to_str().unwrap());
        assert!(json["children"].is_array());

        let containers = json["children"].as_array().unwrap();
        assert_eq!(containers.len(), 6);

        // Check that file nodes have no "children" key
        let goal = containers.iter().find(|c| c["name"].as_str().unwrap() == "Goal").expect("Goal container");
        let goal_children = goal["children"].as_array().unwrap();
        if !goal_children.is_empty() {
            let file_node = &goal_children[0];
            assert!(file_node.is_object());
            assert!(file_node.get("children").is_none(), "file node should not have children");
            assert!(file_node["name"].as_str().unwrap().ends_with(".md"));
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_actor_hierarchy_with_nested_sets() {
        let tmp = std::env::temp_dir().join("ashd-test-actors");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let ash = tmp.join(".ash");
        std::fs::create_dir_all(ash.join("goal")).unwrap();

        // Create actor hierarchy: brainstorming/01-assess.md, planner/master_planning/01-validate.md
        std::fs::create_dir_all(ash.join("actors").join("brainstorming")).unwrap();
        std::fs::write(ash.join("actors").join("brainstorming").join("01-assess.md"), "x").unwrap();
        std::fs::write(ash.join("actors").join("brainstorming").join("02-expand.md"), "x").unwrap();
        std::fs::create_dir_all(ash.join("actors").join("planner").join("master_planning")).unwrap();
        std::fs::write(ash.join("actors").join("planner").join("master_planning").join("01-validate.md"), "x").unwrap();
        std::fs::write(ash.join("actors").join("planner").join("master_planning").join("02-optimize.md"), "x").unwrap();
        std::fs::create_dir_all(ash.join("actors").join("implementation")).unwrap();
        std::fs::write(ash.join("actors").join("implementation").join("01-review.md"), "x").unwrap();

        let tree = build_tree(&tmp).expect("tree should build");
        let actors = tree.children.as_ref().unwrap().iter().find(|c| c.name == "Actors").expect("should have Actors container");
        assert!(actors.children.is_some(), "Actors should have children");

        let brainstorming = actors.children.as_ref().unwrap().iter().find(|c| c.name == "brainstorming").expect("should have brainstorming set");
        assert!(brainstorming.children.is_some());
        assert!(brainstorming.children.as_ref().unwrap().iter().any(|f| f.name == "01-assess.md"));

        let planner = actors.children.as_ref().unwrap().iter().find(|c| c.name == "planner").expect("should have planner set");
        let master_planning = planner.children.as_ref().unwrap().iter().find(|c| c.name == "master_planning").expect("should have master_planning");
        assert!(master_planning.children.as_ref().unwrap().iter().any(|f| f.name == "01-validate.md"));
        assert!(master_planning.children.as_ref().unwrap().iter().any(|f| f.name == "02-optimize.md"));

        // Files with no frontmatter still carry metadata: {}
        let assess = brainstorming.children.as_ref().unwrap().iter().find(|f| f.name == "01-assess.md").unwrap();
        assert!(assess.metadata.is_some(), "actor file should have metadata field");
        let fm = assess.metadata.as_ref().unwrap();
        assert!(fm.agent.is_none());
        assert!(fm.model.is_none());
        assert!(fm.role.is_none());
        assert!(fm.read.is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_actor_frontmatter_parsed_into_metadata() {
        let tmp = std::env::temp_dir().join("ashd-test-actor-fm");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let ash = tmp.join(".ash");
        std::fs::create_dir_all(ash.join("goal")).unwrap();
        std::fs::create_dir_all(ash.join("actors").join("quality")).unwrap();

        // Full frontmatter
        std::fs::write(
            ash.join("actors").join("quality").join("01-assess.md"),
            "---\nagent: opencode\nmodel: gpt-4\nrole: reviewer\nread: Goal, Design\n---\n# Assess quality",
        ).unwrap();

        // Partial frontmatter
        std::fs::write(
            ash.join("actors").join("quality").join("02-minimal.md"),
            "---\nagent: claude\n---\n# Minimal",
        ).unwrap();

        // No frontmatter
        std::fs::write(
            ash.join("actors").join("quality").join("03-plain.md"),
            "# Plain markdown content",
        ).unwrap();

        // Empty value
        std::fs::write(
            ash.join("actors").join("quality").join("04-empty.md"),
            "---\nagent: foo\nmodel: \n---\n",
        ).unwrap();

        let tree = build_tree(&tmp).expect("tree should build");
        let actors = tree.children.as_ref().unwrap().iter().find(|c| c.name == "Actors").unwrap();
        let quality = actors.children.as_ref().unwrap().iter().find(|c| c.name == "quality").unwrap();

        let assess = quality.children.as_ref().unwrap().iter().find(|f| f.name == "01-assess.md").unwrap();
        let fm = assess.metadata.as_ref().expect("actor file should have metadata");
        assert_eq!(fm.agent.as_deref(), Some("opencode"));
        assert_eq!(fm.model.as_deref(), Some("gpt-4"));
        assert_eq!(fm.role.as_deref(), Some("reviewer"));
        assert_eq!(fm.read, vec!["Goal", "Design"]);

        let minimal = quality.children.as_ref().unwrap().iter().find(|f| f.name == "02-minimal.md").unwrap();
        let fm = minimal.metadata.as_ref().expect("actor file should have metadata");
        assert_eq!(fm.agent.as_deref(), Some("claude"));
        assert!(fm.model.is_none());
        assert!(fm.role.is_none());
        assert!(fm.read.is_empty());

        let plain = quality.children.as_ref().unwrap().iter().find(|f| f.name == "03-plain.md").unwrap();
        let fm = plain.metadata.as_ref().expect("actor file should have metadata");
        assert!(fm.agent.is_none());
        assert!(fm.model.is_none());
        assert!(fm.role.is_none());
        assert!(fm.read.is_empty());

        let empty = quality.children.as_ref().unwrap().iter().find(|f| f.name == "04-empty.md").unwrap();
        let fm = empty.metadata.as_ref().expect("actor file should have metadata");
        assert_eq!(fm.agent.as_deref(), Some("foo"));
        assert!(fm.model.is_none(), "empty values should be omitted");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_actor_metadata_absent_on_non_actor_files() {
        let tmp = std::env::temp_dir().join("ashd-test-non-actor-metadata");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let ash = tmp.join(".ash");
        std::fs::create_dir_all(ash.join("goal")).unwrap();
        std::fs::write(ash.join("goal").join("01-vision.md"), "# V").unwrap();
        std::fs::create_dir_all(ash.join("design")).unwrap();
        std::fs::write(ash.join("design").join("01-ui.md"), "# U").unwrap();
        // No actors/ directory

        let tree = build_tree(&tmp).expect("tree should build");
        let json = serde_json::to_value(&tree).expect("serialize");

        // Non-actor files should not have metadata field
        let goal_children = json["children"][0]["children"].as_array().unwrap();
        let file = &goal_children[0];
        assert!(file.get("metadata").is_none(), "non-actor file should not have metadata");

        // No Actors container at all
        assert!(json["children"].as_array().unwrap().iter().all(|c| c["name"].as_str().unwrap() != "Actors"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_no_actors_node_when_dir_absent() {
        let tmp = std::env::temp_dir().join("ashd-test-no-actors");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let ash = tmp.join(".ash");
        std::fs::create_dir_all(ash.join("goal")).unwrap();

        let tree = build_tree(&tmp).expect("tree should build");
        let actors = tree.children.as_ref().unwrap().iter().find(|c| c.name == "Actors");
        assert!(actors.is_none(), "Actors should not appear when directory is absent");
        assert!(tree.children.as_ref().unwrap().iter().any(|c| c.name == "Goal"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_read_assignments_file_present() {
        let tmp = std::env::temp_dir().join("ashd-test-assignments");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp.join(".ash")).unwrap();
        std::fs::write(
            tmp.join(".ash").join(".assignments.json"),
            r#"{"actors/brainstorming/01-assess.md": ["Goal", "Design"]}"#,
        )
        .unwrap();

        let result = read_assignments(&tmp).expect("should read assignments");
        assert_eq!(result, r#"{"actors/brainstorming/01-assess.md": ["Goal", "Design"]}"#);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_read_assignments_file_absent() {
        let tmp = std::env::temp_dir().join("ashd-test-assignments-absent");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp.join(".ash")).unwrap();

        let result = read_assignments(&tmp).expect("should return empty object");
        assert_eq!(result, "{}");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_no_regression_on_phase1_tree_shape() {
        let tmp = std::env::temp_dir().join("ashd-test-regression");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let ash = tmp.join(".ash");
        std::fs::create_dir_all(ash.join("goal")).unwrap();
        std::fs::create_dir_all(ash.join("design")).unwrap();
        std::fs::write(ash.join("goal").join("01-vision.md"), "# V").unwrap();
        std::fs::write(ash.join("design").join("01-ui-ux.md"), "# U").unwrap();

        let tree = build_tree(&tmp).expect("tree should build");
        let json = serde_json::to_value(&tree).expect("serialize");
        let containers = json["children"].as_array().unwrap();
        assert_eq!(containers.len(), 2);
        assert!(containers.iter().any(|c| c["name"].as_str().unwrap() == "Goal"));
        assert!(containers.iter().any(|c| c["name"].as_str().unwrap() == "Design"));
        assert!(containers.iter().all(|c| c["name"].as_str().unwrap() != "Actors"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_dynamic_container_discovery() {
        let tmp = std::env::temp_dir().join("ashd-test-dynamic-discovery");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let ash = tmp.join(".ash");
        std::fs::create_dir_all(ash.join("goal")).unwrap();
        std::fs::create_dir_all(ash.join("design")).unwrap();
        std::fs::create_dir_all(ash.join("observations")).unwrap();
        std::fs::create_dir_all(ash.join("extra-thing")).unwrap();

        let tree = build_tree(&tmp).expect("tree should build");
        let containers = tree.children.as_ref().expect("root should have children");
        assert_eq!(containers.len(), 4);

        let names: Vec<&str> = containers.iter().map(|c| c.name.as_str()).collect();
        assert!(names.contains(&"Goal"));
        assert!(names.contains(&"Design"));
        assert!(names.contains(&"Observations"));
        assert!(names.contains(&"Extra-thing"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_auto_detect_recursive_vs_flat() {
        let tmp = std::env::temp_dir().join("ashd-test-auto-detect");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let ash = tmp.join(".ash");

        // actors/ has subdirectory (recursive structure)
        std::fs::create_dir_all(ash.join("actors").join("common")).unwrap();
        std::fs::write(ash.join("actors").join("common").join("01-archive.md"), "x").unwrap();
        std::fs::write(ash.join("actors").join("01-export.md"), "x").unwrap();

        // observations/ has only .md files (flat structure)
        std::fs::create_dir_all(ash.join("observations")).unwrap();
        std::fs::write(ash.join("observations").join("01-note.md"), "y").unwrap();
        std::fs::write(ash.join("observations").join("02-thought.md"), "z").unwrap();

        let tree = build_tree(&tmp).expect("tree should build");
        let containers = tree.children.as_ref().expect("root should have children");

        // actors should be recursive (children with grandchildren)
        let actors = containers.iter().find(|c| c.name == "Actors").expect("Actors container");
        assert!(actors.children.is_some(), "Actors should have children");
        let common = actors.children.as_ref().unwrap().iter().find(|c| c.name == "common").expect("common subdirectory");
        assert!(common.children.is_some(), "common should have children (recursive)");

        // observations should be flat (direct .md children)
        let observations = containers.iter().find(|c| c.name == "Observations").expect("Observations container");
        assert!(observations.children.is_some(), "Observations should have children");
        for child in observations.children.as_ref().unwrap() {
            assert!(child.children.is_none(), "observations children should be flat (no subdirs)");
            assert!(child.name.ends_with(".md"), "observations children should be .md files");
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_scaffolding_produces_six_known_containers() {
        let tmp = std::env::temp_dir().join("ashd-test-scaffold-six");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        scaffold_project(&tmp).expect("scaffold should succeed");
        let tree = build_tree(&tmp).expect("build tree should succeed");

        let containers = tree.children.as_ref().expect("root should have children");
        assert_eq!(containers.len(), 6, "scaffolding should produce exactly 6 containers");

        let expected = ["Goal", "Design", "Master-plan", "Action-plan", "Quality", "Actors"];
        for name in &expected {
            assert!(
                containers.iter().any(|c| c.name == *name),
                "expected container {} not found",
                name
            );
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
