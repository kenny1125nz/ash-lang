use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AshdConfig {
    pub daemon: DaemonConfig,
    #[serde(default)]
    pub sources: Vec<SourceConfig>,
    #[serde(default)]
    pub telemetry_relay: Option<TelemetryRelayConfig>,
    #[serde(default)]
    pub staging_dir: Option<PathBuf>,
}

impl AshdConfig {
    pub fn load() -> Result<Self> {
        let path = resolve_config_path()?;
        let contents = std::fs::read_to_string(&path)
            .with_context(|| format!("failed to read config from {}", path.display()))?;
        let config: AshdConfig = serde_yaml::from_str(&contents)
            .with_context(|| format!("failed to parse config from {}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<()> {
        if self.sources.is_empty() {
            return Err(anyhow!("at least one source must be defined"));
        }

        let ws = &self.daemon.ws_listen;
        let is_tcp = ws.parse::<SocketAddr>().is_ok();
        let is_unix = ws.starts_with('/') || ws.starts_with('.');
        if !is_tcp && !is_unix {
            return Err(anyhow!(
                "invalid ws_listen '{}': must be a TCP socket address (e.g. 127.0.0.1:9877) or Unix socket path (e.g. /tmp/ashd.sock)",
                ws
            ));
        }

        if self.daemon.grace_period_secs == 0 {
            return Err(anyhow!("grace_period_secs must be > 0"));
        }

        for source in &self.sources {
            if source.source_type == "folder" && source.path.is_none() {
                return Err(anyhow!(
                    "folder source '{}' must have a 'path' field set",
                    source.name
                ));
            }
            for wf in &source.workflows {
                if !wf.path.exists() {
                    return Err(anyhow!(
                        "workflow path '{}' in source '{}' does not exist",
                        wf.path.display(),
                        source.name
                    ));
                }
            }
        }

        Ok(())
    }
}

fn resolve_config_path() -> Result<PathBuf> {
    if let Ok(path) = std::env::var("ASHD_CONFIG") {
        return Ok(PathBuf::from(path));
    }

    let local = PathBuf::from("ashd.yml");
    if local.exists() {
        return Ok(local);
    }

    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let p = PathBuf::from(xdg).join("ash").join("ashd.yml");
        if p.exists() {
            return Ok(p);
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join(".ash").join("ashd.yml");
        if p.exists() {
            return Ok(p);
        }
    }

    Err(anyhow!(
        "no config found: checked ASHD_CONFIG env, ./ashd.yml, ~/.ash/ashd.yml"
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonConfig {
    #[serde(default = "default_log_level")]
    pub log_level: String,
    #[serde(default = "default_ws_listen")]
    pub ws_listen: String,
    #[serde(default)]
    pub http: Option<HttpConfig>,
    #[serde(default = "default_grace_period_secs")]
    pub grace_period_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpConfig {
    #[serde(default = "default_http_listen")]
    pub listen: String,
    #[serde(default = "default_pwa_path")]
    pub pwa_path: String,
}

fn default_log_level() -> String {
    "info".into()
}

fn default_ws_listen() -> String {
    "127.0.0.1:9877".into()
}

fn default_http_listen() -> String {
    "127.0.0.1:9878".into()
}

fn default_pwa_path() -> String {
    "./pwa".into()
}

fn default_grace_period_secs() -> u64 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceConfig {
    #[serde(rename = "type")]
    pub source_type: String,
    pub name: String,
    pub path: Option<PathBuf>,
    #[serde(default = "default_concurrency")]
    pub concurrency: ConcurrencyMode,
    pub workflows: Vec<WorkflowConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConcurrencyMode {
    Parallel,
    Sequential,
}

impl Default for ConcurrencyMode {
    fn default() -> Self {
        ConcurrencyMode::Parallel
    }
}

fn default_concurrency() -> ConcurrencyMode {
    ConcurrencyMode::Parallel
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowConfig {
    pub path: PathBuf,
    #[serde(default)]
    pub flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryRelayConfig {
    #[serde(default)]
    pub kafka: Option<KafkaConfig>,
    #[serde(default)]
    pub splunk: Option<SplunkConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KafkaConfig {
    pub enabled: bool,
    pub brokers: Vec<String>,
    pub topic: String,
    #[serde(default = "default_batch_size")]
    pub batch_size: usize,
    #[serde(default = "default_flush_interval_ms")]
    pub flush_interval_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplunkConfig {
    pub enabled: bool,
    pub endpoint: String,
    pub token: String,
    #[serde(default = "default_batch_size")]
    pub batch_size: usize,
    #[serde(default = "default_flush_interval_ms")]
    pub flush_interval_ms: u64,
}

fn default_batch_size() -> usize {
    100
}

fn default_flush_interval_ms() -> u64 {
    5000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_log_level() {
        assert_eq!(default_log_level(), "info");
    }

    #[test]
    fn test_default_ws_listen() {
        assert_eq!(default_ws_listen(), "127.0.0.1:9877");
    }

    #[test]
    fn test_default_grace_period_secs() {
        assert_eq!(default_grace_period_secs(), 30);
    }

    #[test]
    fn test_default_batch_size() {
        assert_eq!(default_batch_size(), 100);
    }

    #[test]
    fn test_default_flush_interval_ms() {
        assert_eq!(default_flush_interval_ms(), 5000);
    }

    #[test]
    fn test_default_concurrency_is_parallel() {
        let mode: ConcurrencyMode = serde_yaml::from_str("parallel").unwrap();
        assert!(matches!(mode, ConcurrencyMode::Parallel));
    }

    #[test]
    fn test_concurrency_sequential() {
        let mode: ConcurrencyMode = serde_yaml::from_str("sequential").unwrap();
        assert!(matches!(mode, ConcurrencyMode::Sequential));
    }

    #[test]
    fn test_validate_rejects_empty_sources() {
        let cfg = AshdConfig {
            daemon: DaemonConfig {
                log_level: "info".into(),
                ws_listen: "127.0.0.1:9877".into(),
                http: None,
                grace_period_secs: 30,
            },
            sources: vec![],
            telemetry_relay: None,
            staging_dir: None,
        };
        let result = cfg.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("at least one source"));
    }

    #[test]
    fn test_validate_rejects_invalid_ws_listen() {
        let cfg = AshdConfig {
            daemon: DaemonConfig {
                log_level: "info".into(),
                ws_listen: "not-a-valid-address".into(),
                http: None,
                grace_period_secs: 30,
            },
            sources: vec![SourceConfig {
                source_type: "folder".into(),
                name: "test".into(),
                path: Some(PathBuf::from("/tmp")),
                concurrency: ConcurrencyMode::Parallel,
                workflows: vec![],
            }],
            telemetry_relay: None,
            staging_dir: None,
        };
        let result = cfg.validate();
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("invalid ws_listen"), "got: {}", msg);
    }

    #[test]
    fn test_validate_rejects_zero_grace_period() {
        let cfg = AshdConfig {
            daemon: DaemonConfig {
                log_level: "info".into(),
                ws_listen: "127.0.0.1:9877".into(),
                http: None,
                grace_period_secs: 0,
            },
            sources: vec![SourceConfig {
                source_type: "folder".into(),
                name: "test".into(),
                path: Some(PathBuf::from("/tmp")),
                concurrency: ConcurrencyMode::Parallel,
                workflows: vec![],
            }],
            telemetry_relay: None,
            staging_dir: None,
        };
        let result = cfg.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("grace_period_secs"));
    }

    #[test]
    fn test_validate_rejects_folder_source_without_path() {
        let cfg = AshdConfig {
            daemon: DaemonConfig {
                log_level: "info".into(),
                ws_listen: "127.0.0.1:9877".into(),
                http: None,
                grace_period_secs: 30,
            },
            sources: vec![SourceConfig {
                source_type: "folder".into(),
                name: "nopath".into(),
                path: None,
                concurrency: ConcurrencyMode::Parallel,
                workflows: vec![],
            }],
            telemetry_relay: None,
            staging_dir: None,
        };
        let result = cfg.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("must have a 'path' field"));
    }

    #[test]
    fn test_validate_accepts_valid_tcp_ws() {
        let cfg = AshdConfig {
            daemon: DaemonConfig {
                log_level: "info".into(),
                ws_listen: "0.0.0.0:9877".into(),
                http: None,
                grace_period_secs: 30,
            },
            sources: vec![SourceConfig {
                source_type: "command".into(),
                name: "test".into(),
                path: None,
                concurrency: ConcurrencyMode::Parallel,
                workflows: vec![],
            }],
            telemetry_relay: None,
            staging_dir: None,
        };
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn test_validate_accepts_valid_unix_ws() {
        let cfg = AshdConfig {
            daemon: DaemonConfig {
                log_level: "info".into(),
                ws_listen: "/tmp/ashd-test.sock".into(),
                http: None,
                grace_period_secs: 30,
            },
            sources: vec![SourceConfig {
                source_type: "command".into(),
                name: "test".into(),
                path: None,
                concurrency: ConcurrencyMode::Parallel,
                workflows: vec![],
            }],
            telemetry_relay: None,
            staging_dir: None,
        };
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn test_validate_rejects_nonexistent_workflow_path() {
        let tmp = std::env::temp_dir().join("ashd-test-nonexistent");
        let _ = std::fs::remove_dir_all(&tmp);
        let wf_path = tmp.join("nonexistent.ash");

        let cfg = AshdConfig {
            daemon: DaemonConfig {
                log_level: "info".into(),
                ws_listen: "127.0.0.1:9877".into(),
                http: None,
                grace_period_secs: 30,
            },
            sources: vec![SourceConfig {
                source_type: "folder".into(),
                name: "test".into(),
                path: Some(PathBuf::from("/tmp")),
                concurrency: ConcurrencyMode::Parallel,
                workflows: vec![WorkflowConfig {
                    path: wf_path,
                    flags: vec![],
                }],
            }],
            telemetry_relay: None,
            staging_dir: None,
        };
        let result = cfg.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("does not exist"));
    }

    #[test]
    fn test_validate_accepts_valid_workflow_path() {
        let tmp = std::env::temp_dir().join("ashd-test-valid");
        let _ = std::fs::create_dir_all(&tmp);
        let wf_path = tmp.join("test.ash");
        std::fs::write(&wf_path, "").unwrap();

        let cfg = AshdConfig {
            daemon: DaemonConfig {
                log_level: "info".into(),
                ws_listen: "127.0.0.1:9877".into(),
                http: None,
                grace_period_secs: 30,
            },
            sources: vec![SourceConfig {
                source_type: "folder".into(),
                name: "test".into(),
                path: Some(PathBuf::from("/tmp")),
                concurrency: ConcurrencyMode::Parallel,
                workflows: vec![WorkflowConfig {
                    path: wf_path.clone(),
                    flags: vec![],
                }],
            }],
            telemetry_relay: None,
            staging_dir: None,
        };
        assert!(cfg.validate().is_ok());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_resolve_config_path_uses_env() {
        let tmp = std::env::temp_dir().join("ashd-test-resolve");
        let _ = std::fs::create_dir_all(&tmp);
        let cfg_path = tmp.join("custom.yml");
        std::fs::write(&cfg_path, "").unwrap();

        std::env::set_var("ASHD_CONFIG", cfg_path.to_str().unwrap());
        let result = resolve_config_path();
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), cfg_path);

        std::env::remove_var("ASHD_CONFIG");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_serde_full_config_roundtrip() {
        let yaml = r#"
daemon:
  log_level: debug
  ws_listen: 127.0.0.1:9877
  grace_period_secs: 60
sources:
  - type: folder
    name: logs
    path: /var/log/app
    workflows:
      - path: /etc/ash/process.ash
        flags: ["--verbose"]
  - type: command
    name: cron
    workflows: []
telemetry_relay:
  kafka:
    enabled: true
    brokers: ["localhost:9092"]
    topic: ash-telemetry
    batch_size: 500
    flush_interval_ms: 2000
"#;
        let cfg: AshdConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.daemon.log_level, "debug");
        assert_eq!(cfg.daemon.ws_listen, "127.0.0.1:9877");
        assert_eq!(cfg.daemon.grace_period_secs, 60);
        assert_eq!(cfg.sources.len(), 2);
        assert_eq!(cfg.sources[0].source_type, "folder");
        assert_eq!(cfg.sources[0].name, "logs");
        assert_eq!(cfg.telemetry_relay.as_ref().unwrap().kafka.as_ref().unwrap().batch_size, 500);
        assert_eq!(cfg.telemetry_relay.as_ref().unwrap().kafka.as_ref().unwrap().flush_interval_ms, 2000);
    }
}
