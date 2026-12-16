use std::path::PathBuf;

#[derive(Debug, Clone, Default)]
pub struct TelemetryConfig {
    pub file_path: Option<PathBuf>,
    pub max_size_mb: u64,
    pub max_files: u32,
    pub filter: Option<String>,
    pub capture_payload: bool,
    pub master_url: Option<String>,
    pub instance_id: Option<String>,
    pub workflow_path: String,
}
