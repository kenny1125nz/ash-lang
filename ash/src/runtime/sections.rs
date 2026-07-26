use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

pub fn extract_sections(path: &Path, read: &[String]) -> Result<HashMap<String, String>, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("failed to read file '{}': {}", path.display(), e))?;

    let read_set: HashSet<&str> = read.iter().map(|s| s.as_str()).collect();
    let mut result: HashMap<String, String> = HashMap::new();

    let mut current_heading: Option<String> = None;
    let mut current_content = String::new();

    for line in content.lines() {
        if let Some(heading_text) = line.strip_prefix("## ") {
            if let Some(heading) = current_heading.take() {
                let trimmed = heading.trim().to_string();
                if read_set.contains(trimmed.as_str()) {
                    result.insert(trimmed, current_content);
                }
                current_content = String::new();
            }
            current_heading = Some(heading_text.trim().to_string());
            current_content.push_str(line);
            current_content.push('\n');
        } else if current_heading.is_some() {
            current_content.push_str(line);
            current_content.push('\n');
        }
    }

    if let Some(heading) = current_heading {
        let trimmed = heading.trim().to_string();
        if read_set.contains(trimmed.as_str()) {
            result.insert(trimmed, current_content);
        }
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TestDir {
        dir: std::path::PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let id = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("ash-sections-test-{}-{}", std::process::id(), id));
            fs::create_dir_all(&dir).unwrap();
            TestDir { dir }
        }

        fn file(&self, name: &str, content: &str) {
            fs::write(self.dir.join(name), content).unwrap();
        }

        fn path(&self) -> &std::path::Path {
            &self.dir
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn extract_single_section() {
        let dir = TestDir::new();
        dir.file("test.md", "## Goal\nDo the thing\n");
        let mut result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string()],
        )
        .unwrap();
        let content = result.remove("Goal").unwrap();
        assert!(content.starts_with("## Goal\n"));
        assert!(content.contains("Do the thing"));
    }

    #[test]
    fn extract_multiple_sections() {
        let dir = TestDir::new();
        dir.file("test.md", "## Goal\nDo the thing\n## Design\nMake it good\n");
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string(), "Design".to_string()],
        )
        .unwrap();
        assert_eq!(result.len(), 2);
        assert!(result.contains_key("Goal"));
        assert!(result.contains_key("Design"));
    }

    #[test]
    fn extract_subset() {
        let dir = TestDir::new();
        dir.file(
            "test.md",
            "## Goal\nDo the thing\n## Design\nMake it good\n## Notes\nSome notes\n",
        );
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Design".to_string()],
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        assert!(result.contains_key("Design"));
    }

    #[test]
    fn missing_section_skipped() {
        let dir = TestDir::new();
        dir.file("test.md", "## Goal\nDo the thing\n");
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string(), "Missing".to_string()],
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        assert!(result.contains_key("Goal"));
    }

    #[test]
    fn empty_read_returns_empty_map() {
        let dir = TestDir::new();
        dir.file("test.md", "## Goal\nDo the thing\n");
        let result: HashMap<String, String> = extract_sections(
            &dir.path().join("test.md"),
            &[],
        )
        .unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn no_headings_in_file() {
        let dir = TestDir::new();
        dir.file("test.md", "Just a paragraph.\nNo headings here.\n");
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string()],
        )
        .unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn empty_file() {
        let dir = TestDir::new();
        dir.file("test.md", "");
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string()],
        )
        .unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn heading_whitespace_trimmed() {
        let dir = TestDir::new();
        dir.file("test.md", "## Goal  \nContent\n");
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string()],
        )
        .unwrap();
        assert!(result.contains_key("Goal"));
    }

    #[test]
    fn h1_and_h3_ignored() {
        let dir = TestDir::new();
        dir.file(
            "test.md",
            "# Title\nIntro\n### Subheading\n## Goal\nGoal content\n",
        );
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string()],
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        let content = result.get("Goal").unwrap();
        assert!(content.starts_with("## Goal\n"));
        assert!(content.contains("Goal content"));
    }

    #[test]
    fn hash_without_space_ignored() {
        let dir = TestDir::new();
        dir.file(
            "test.md",
            "##NotAHeading\nsome content\n## Goal\nactual goal content\n",
        );
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string()],
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        let content = result.get("Goal").unwrap();
        assert!(content.starts_with("## Goal"));
        assert!(content.contains("actual goal content"));
    }

    #[test]
    fn h3_inside_section_included() {
        let dir = TestDir::new();
        dir.file(
            "test.md",
            "## Goal\nContent\n### Sub\nmore content\n",
        );
        let result = extract_sections(
            &dir.path().join("test.md"),
            &["Goal".to_string()],
        )
        .unwrap();
        assert_eq!(result.len(), 1);
        let content = result.get("Goal").unwrap();
        assert!(content.contains("### Sub"));
        assert!(content.contains("more content"));
    }
}
