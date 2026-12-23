//! Всё, что касается файлов. Пути считаются от папки exe, а не от текущей:
//! планировщик задач запускает программы из C:\Windows\System32.

use chrono::{Local, SecondsFormat};
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

pub const LEVELS: [&str; 5] = ["критический", "низкий", "средний", "высокий", "полный"];

const DEFAULT_CONFIG: &str = "# Как часто показывать окно, в минутах (1..10080).\n\
# Изменения применяются на ходу, перезапуск не нужен.\n\
interval_minutes = 60\n";

pub fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Интервал из config.toml. Любая проблема с файлом -> 60 минут, программа не падает.
pub fn interval(dir: &Path) -> Duration {
    let path = dir.join("config.toml");
    if !path.exists() {
        let _ = fs::write(&path, DEFAULT_CONFIG);
    }
    // lossy + BOM: Блокнот может сохранить файл в ANSI или с BOM
    let text = String::from_utf8_lossy(&fs::read(&path).unwrap_or_default()).into_owned();
    let minutes = toml::from_str::<toml::Table>(text.trim_start_matches('\u{feff}'))
        .ok()
        .and_then(|table| table.get("interval_minutes")?.as_integer())
        .filter(|m| (1..=10_080).contains(m))
        .unwrap_or(60);
    Duration::from_secs(minutes as u64 * 60)
}

/// Добавляет выбор (0..5) в energy_log.json. Запись атомарная: tmp + rename.
pub fn save(dir: &Path, level: usize) -> io::Result<()> {
    let path = dir.join("energy_log.json");
    let mut log: Vec<Value> = match fs::read(&path) {
        Ok(bytes) => {
            let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
            match serde_json::from_slice(bytes) {
                Ok(log) => log,
                Err(_) => {
                    // Повреждённый файл не затираем, а откладываем в сторону.
                    let name =
                        format!("energy_log.broken-{}.json", Local::now().timestamp_millis());
                    fs::rename(&path, dir.join(name))?;
                    Vec::new()
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    log.push(json!({
        "time": Local::now().to_rfc3339_opts(SecondsFormat::Secs, false),
        "level": level + 1,
        "name": LEVELS[level],
    }));

    let tmp = dir.join("energy_log.json.tmp");
    let mut file = File::create(&tmp)?;
    file.write_all(&serde_json::to_vec_pretty(&log)?)?;
    file.sync_all()?;
    drop(file);
    // Антивирус или индексатор могут на миг держать файл — несколько попыток.
    for _ in 0..4 {
        if fs::rename(&tmp, &path).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(150));
    }
    fs::rename(&tmp, &path)
}

/// У программы нет консоли, поэтому ошибки пишем в error.log (не больше ~1 МБ).
pub fn log_error(dir: &Path, message: &str) {
    let path = dir.join("error.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = fs::remove_file(&path);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {message}", Local::now().format("%F %T"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cat-energy-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn entries(dir: &Path) -> Vec<Value> {
        serde_json::from_slice(&fs::read(dir.join("energy_log.json")).unwrap()).unwrap()
    }

    #[test]
    fn save_appends() {
        let dir = temp("append");
        save(&dir, 0).unwrap();
        save(&dir, 4).unwrap();
        let log = entries(&dir);
        assert_eq!(log.len(), 2);
        assert_eq!(log[0]["level"], 1);
        assert_eq!(log[1]["name"], "полный");
    }

    #[test]
    fn broken_log_is_kept_aside() {
        let dir = temp("broken");
        fs::write(dir.join("energy_log.json"), "[{ оборвано").unwrap();
        save(&dir, 2).unwrap();
        assert_eq!(entries(&dir).len(), 1);
        let kept = fs::read_dir(&dir).unwrap().flatten().any(|f| {
            f.file_name()
                .to_string_lossy()
                .starts_with("energy_log.broken-")
        });
        assert!(kept);
    }

    #[test]
    fn config_default_custom_and_bad() {
        let dir = temp("config");
        assert_eq!(interval(&dir).as_secs(), 3600);
        assert!(dir.join("config.toml").exists());
        for (text, secs) in [
            ("\u{feff}interval_minutes = 2", 120),
            ("interval_minutes = 0", 3600),
            ("interval_minutes = \"5\"", 3600),
            ("мусор", 3600),
        ] {
            fs::write(dir.join("config.toml"), text).unwrap();
            assert_eq!(interval(&dir).as_secs(), secs, "{text}");
        }
    }
}
