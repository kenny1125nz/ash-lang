use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct FileSink {
    writer: Mutex<BufWriter<File>>,
    path: PathBuf,
    max_size: u64,
    max_files: u32,
    current_size: Mutex<u64>,
}

impl FileSink {
    pub fn new(path: &Path, max_size_mb: u64, max_files: u32) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("create telemetry dir: {err}"))?;
            }
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|err| format!("open telemetry file: {err}"))?;
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        let max_size = if max_size_mb == 0 {
            100 * 1024 * 1024
        } else {
            max_size_mb * 1024 * 1024
        };
        Ok(Self {
            writer: Mutex::new(BufWriter::new(file)),
            path: path.to_path_buf(),
            max_size,
            max_files: max_files.max(1),
            current_size: Mutex::new(size),
        })
    }

    pub fn write_line(&self, line: &str) {
        let bytes = line.as_bytes();
        let len = bytes.len() as u64 + 1;
        {
            let mut writer = self.writer.lock().unwrap();
            let _ = writer.write_all(bytes);
            let _ = writer.write_all(b"\n");
            let _ = writer.flush();
        }
        let should_rotate = {
            let mut size = self.current_size.lock().unwrap();
            *size += len;
            *size >= self.max_size
        };
        if should_rotate {
            self.rotate();
        }
    }

    fn rotate(&self) {
        let _ = self.rotate_files();
        if let Ok(file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            *self.writer.lock().unwrap() = BufWriter::new(file);
            *self.current_size.lock().unwrap() = 0;
        }
    }

    fn rotate_files(&self) -> std::io::Result<()> {
        let max = self.max_files.max(1);
        if max == 1 {
            let backup = backup_path(&self.path, 1);
            let _ = fs::remove_file(&backup);
            let _ = fs::rename(&self.path, &backup);
            return Ok(());
        }
        let oldest = backup_path(&self.path, max as usize - 1);
        let _ = fs::remove_file(&oldest);
        for index in (1..max as usize).rev() {
            let from = backup_path(&self.path, index);
            let to = backup_path(&self.path, index + 1);
            if from.exists() {
                let _ = fs::rename(from, to);
            }
        }
        let _ = fs::rename(&self.path, backup_path(&self.path, 1));
        Ok(())
    }

    pub fn flush(&self) {
        let _ = self.writer.lock().unwrap().flush();
    }
}

fn backup_path(path: &Path, index: usize) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("telemetry.jsonl");
    path.with_file_name(format!("{file_name}.{index}"))
}
