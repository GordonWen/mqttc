//! Continuous log capture to daily files under `logs/`.
//!
//! Manual "Save" exports the in-memory ring buffer once; a 24/7 debugging
//! session needs every row as it arrives, independent of the row cap. Rows are
//! queued to a background writer so disk I/O and payload formatting never
//! block the UI thread. Files are separated per connection label and local day
//! (`mqttc-<label>-YYYYMMDD.log`), and roll over to `-1`, `-2`, … once a file
//! reaches [`LOG_FILE_SIZE_LIMIT`].

use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};

use chrono::Local;

use crate::export;
use crate::i18n;
use crate::model::{LogRecord, PayloadFormat};

/// Per-file size cap before rolling over to the next `-N` suffix.
pub const LOG_FILE_SIZE_LIMIT: u64 = 64 * 1024 * 1024;
const QUEUE_CAPACITY: usize = 4096;

/// Handle owned by the runtime. Dropping it closes the queue and waits for the
/// writer thread to drain and flush what is already queued, so a clean exit
/// does not lose the last rows.
pub struct LogFileSink {
    tx: Option<SyncSender<Row>>,
    handle: Option<std::thread::JoinHandle<()>>,
    dropped: Arc<AtomicU64>,
    error: Arc<Mutex<Option<String>>>,
}

impl Drop for LogFileSink {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

struct Row {
    label: String,
    format: i32,
    record: LogRecord,
}

impl LogFileSink {
    pub fn spawn(dir: PathBuf) -> Self {
        Self::spawn_with_limit(dir, LOG_FILE_SIZE_LIMIT)
    }

    pub(crate) fn spawn_with_limit(dir: PathBuf, limit: u64) -> Self {
        let (tx, rx) = mpsc::sync_channel::<Row>(QUEUE_CAPACITY);
        let dropped = Arc::new(AtomicU64::new(0));
        let error = Arc::new(Mutex::new(None));
        let thread_error = Arc::clone(&error);
        let spawned = std::thread::Builder::new()
            .name("mqttc-log-file".into())
            .spawn(move || {
                let mut writer = FileWriter::new(dir, limit);
                while let Ok(row) = rx.recv() {
                    let format = PayloadFormat::from_index(row.format);
                    if let Err(err) = writer.write(&row.label, &row.record, format) {
                        if let Ok(mut slot) = thread_error.lock() {
                            *slot = Some(err);
                        }
                    }
                }
                writer.flush();
            });
        let handle = match spawned {
            Ok(handle) => Some(handle),
            Err(err) => {
                if let Ok(mut slot) = error.lock() {
                    *slot = Some(i18n::t(
                        &format!("启动日志写入线程失败: {err}"),
                        &format!("Failed to start log writer thread: {err}"),
                    ));
                }
                None
            }
        };
        Self {
            tx: Some(tx),
            handle,
            dropped,
            error,
        }
    }

    /// Queue one row. Full queue (disk stalled) drops the row and bumps the
    /// counter instead of blocking the UI thread.
    pub fn record(&self, label: &str, record: LogRecord, format: i32) {
        let row = Row {
            label: label.to_string(),
            format,
            record,
        };
        let Some(tx) = &self.tx else {
            return;
        };
        if let Err(TrySendError::Full(_)) = tx.try_send(row) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Last write failure reported by the writer thread, if any.
    pub fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|slot| slot.clone())
    }
}

struct OpenFile {
    base: String,
    file: BufWriter<std::fs::File>,
    size: u64,
}

struct FileWriter {
    dir: PathBuf,
    limit: u64,
    current: Option<OpenFile>,
}

impl FileWriter {
    fn new(dir: PathBuf, limit: u64) -> Self {
        Self {
            dir,
            limit: limit.max(1),
            current: None,
        }
    }

    fn flush(&mut self) {
        if let Some(cur) = self.current.as_mut() {
            let _ = cur.file.flush();
        }
    }

    fn write(&mut self, label: &str, log: &LogRecord, format: PayloadFormat) -> Result<(), String> {
        let slug = export::sanitize_label(label);
        let day = day_from_timestamp(&log.timestamp);
        let base = if slug.is_empty() {
            format!("mqttc-{day}")
        } else {
            format!("mqttc-{slug}-{day}")
        };
        let needs_open = self
            .current
            .as_ref()
            .is_none_or(|cur| cur.base != base || cur.size >= self.limit);
        if needs_open {
            self.open(&base)?;
        }
        let mut line = export::log_line(log, format);
        line.push('\n');
        let cur = self.current.as_mut().expect("file opened above");
        if let Err(err) = cur
            .file
            .write_all(line.as_bytes())
            .and_then(|()| cur.file.flush())
        {
            return Err(write_error(&err));
        }
        cur.size += line.len() as u64;
        Ok(())
    }

    fn open(&mut self, base: &str) -> Result<(), String> {
        self.flush();
        self.current = None;
        fs::create_dir_all(&self.dir).map_err(|err| {
            i18n::t(
                &format!("创建日志目录失败: {err}"),
                &format!("Failed to create log directory: {err}"),
            )
        })?;
        let mut part = 0u32;
        loop {
            let name = if part == 0 {
                format!("{base}.log")
            } else {
                format!("{base}-{part}.log")
            };
            let path = self.dir.join(name);
            let existing = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if existing >= self.limit {
                part = part.saturating_add(1);
                if part > 100_000 {
                    return Err(i18n::t(
                        "日志文件分卷过多，已停止写入",
                        "Too many rotated log files; giving up",
                    ));
                }
                continue;
            }
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(|err| write_error(&err))?;
            let size = file.metadata().map(|m| m.len()).unwrap_or(existing);
            self.current = Some(OpenFile {
                base: base.to_string(),
                file: BufWriter::new(file),
                size,
            });
            return Ok(());
        }
    }
}

fn write_error(err: &std::io::Error) -> String {
    i18n::t(
        &format!("写入日志文件失败: {err}"),
        &format!("Failed to write log file: {err}"),
    )
}

/// `YYYY-MM-DD HH:MM:SS.mmm` → `YYYYMMDD`; falls back to today's local date.
fn day_from_timestamp(timestamp: &str) -> String {
    let digits: String = timestamp
        .chars()
        .filter(|ch| ch.is_ascii_digit())
        .take(8)
        .collect();
    if digits.len() == 8 {
        digits
    } else {
        Local::now().format("%Y%m%d").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LogMeta, LogRecord};
    use std::sync::Arc;

    fn sample(kind: &str, topic: &str, payload: &str) -> LogRecord {
        let mut log = LogRecord::new(
            kind,
            topic,
            Arc::from(payload.as_bytes()),
            LogMeta::default(),
        );
        log.timestamp = "2026-01-01 12:00:00.000".into();
        log
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mqttc-live-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn appends_day_file_named_by_label() {
        let dir = temp_dir("day");
        let mut writer = FileWriter::new(dir.clone(), LOG_FILE_SIZE_LIMIT);
        writer
            .write(
                "Local demo",
                &sample("RECV", "a/b", "one"),
                PayloadFormat::Text,
            )
            .unwrap();
        writer
            .write(
                "Local demo",
                &sample("SEND", "c/d", "two"),
                PayloadFormat::Text,
            )
            .unwrap();
        writer.flush();

        let path = dir.join("mqttc-Local_demo-20260101.log");
        let text = fs::read_to_string(&path).expect("day file");
        assert_eq!(
            text,
            "[2026-01-01 12:00:00.000] [RECV] a/b one\n[2026-01-01 12:00:00.000] [SEND] c/d two\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reopens_existing_file_in_append_mode() {
        let dir = temp_dir("append");
        let row = sample("SYS", "", "first");
        let mut writer = FileWriter::new(dir.clone(), LOG_FILE_SIZE_LIMIT);
        writer.write("", &row, PayloadFormat::Text).unwrap();
        writer.flush();
        drop(writer);

        let mut writer = FileWriter::new(dir.clone(), LOG_FILE_SIZE_LIMIT);
        writer.write("", &row, PayloadFormat::Text).unwrap();
        writer.flush();
        let path = dir.join("mqttc-20260101.log");
        let text = fs::read_to_string(&path).expect("day file");
        assert_eq!(text.matches("[SYS] first").count(), 2, "{text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotates_when_size_limit_is_reached() {
        let dir = temp_dir("rotate");
        let first = sample("RECV", "a/b", "one");
        let line_len = export::log_line(&first, PayloadFormat::Text).len() as u64 + 1;
        let mut writer = FileWriter::new(dir.clone(), line_len);
        writer.write("demo", &first, PayloadFormat::Text).unwrap();
        writer
            .write("demo", &sample("RECV", "a/b", "two"), PayloadFormat::Text)
            .unwrap();
        writer.flush();

        let base = dir.join("mqttc-demo-20260101.log");
        let rolled = dir.join("mqttc-demo-20260101-1.log");
        assert_eq!(fs::read_to_string(&base).unwrap().lines().count(), 1);
        assert_eq!(fs::read_to_string(&rolled).unwrap().lines().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn labels_get_separate_files() {
        let dir = temp_dir("labels");
        let mut writer = FileWriter::new(dir.clone(), LOG_FILE_SIZE_LIMIT);
        writer
            .write("Broker A", &sample("RECV", "t", "a"), PayloadFormat::Text)
            .unwrap();
        writer
            .write("Broker B", &sample("RECV", "t", "b"), PayloadFormat::Text)
            .unwrap();
        writer.flush();
        assert!(dir.join("mqttc-Broker_A-20260101.log").exists());
        assert!(dir.join("mqttc-Broker_B-20260101.log").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sink_writes_from_background_thread() {
        let dir = temp_dir("sink");
        let sink = LogFileSink::spawn_with_limit(dir.clone(), LOG_FILE_SIZE_LIMIT);
        sink.record("bg", sample("RECV", "t", "hello"), 0);
        drop(sink);
        let path = dir.join("mqttc-bg-20260101.log");
        let mut waited = 0;
        while !path.exists() && waited < 200 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            waited += 1;
        }
        // Dropping the sink only closes the queue; the writer drains it first.
        let text = fs::read_to_string(&path).expect("written after drain");
        assert!(text.contains("[RECV] t hello"), "{text}");
        let _ = fs::remove_dir_all(&dir);
    }
}
