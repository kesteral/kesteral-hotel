//! Speicherorte, Backups und das Öffnen von Dateien mit dem System-Standardprogramm.

use hokesteral_core::Db;
use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("HOKESTERAL_HOME") {
        return PathBuf::from(p);
    }
    let dir = if cfg!(windows) {
        std::env::var("APPDATA").map(|p| PathBuf::from(p).join("HoKesteral"))
    } else if cfg!(target_os = "macos") {
        std::env::var("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/HoKesteral"))
    } else {
        std::env::var("XDG_DATA_HOME")
            .map(|p| PathBuf::from(p).join("hokesteral"))
            .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".local/share/hokesteral")))
    };
    dir.unwrap_or_else(|_| PathBuf::from("."))
}

pub fn db_path(demo: bool) -> PathBuf {
    if let Ok(p) = std::env::var("HOKESTERAL_DB") {
        return PathBuf::from(p);
    }
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    dir.join(if demo { "demo.db" } else { "hokesteral.db" })
}

pub fn docs_dir() -> PathBuf {
    let d = data_dir().join("Dokumente");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn backups_dir() -> PathBuf {
    data_dir().join("Backups")
}

/// Öffnet Datei oder Ordner mit dem Standardprogramm des Systems.
pub fn open_path(p: &Path) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut cmd = if cfg!(windows) {
        // explorer öffnet Dateien (Standardprogramm) und Ordner gleichermaßen, ohne cmd-Quoting-Probleme.
        let mut c = Command::new("explorer");
        c.arg(p);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(p);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(p);
        c
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ())
}

/// Legt höchstens ein Backup pro Tag an und behält die neuesten `keep`.
pub fn auto_backup(db: &Db, today: chrono::NaiveDate, keep: usize) -> Option<PathBuf> {
    let dir = backups_dir();
    let file = dir.join(format!("hokesteral-{}.db", today.format("%Y-%m-%d")));
    if file.exists() {
        return None;
    }
    db.backup_to(&file.to_string_lossy()).ok()?;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("hokesteral-") && n.ends_with(".db")))
            .collect();
        files.sort();
        while files.len() > keep {
            let _ = std::fs::remove_file(files.remove(0));
        }
    }
    Some(file)
}

/// "123,45" oder "123.45" → Cent. Auch mit Minuszeichen und Euro-Zeichen.
pub fn parse_euro(s: &str) -> Option<i64> {
    let s = s.trim().replace('€', "").replace(' ', "").replace(',', ".");
    if s.is_empty() {
        return None;
    }
    let neg = s.starts_with('-');
    let s = s.trim_start_matches('-');
    let (a, b) = s.split_once('.').unwrap_or((s, ""));
    if b.len() > 2 || !a.chars().all(|c| c.is_ascii_digit()) || !b.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let a: i64 = if a.is_empty() { 0 } else { a.parse().ok()? };
    let b: i64 = format!("{b:0<2}").parse().ok()?;
    let v = a.checked_mul(100)?.checked_add(b)?;
    Some(if neg { -v } else { v })
}

/// Cent → Eingabetext "123,45".
pub fn fmt_input(cents: i64) -> String {
    format!("{}{},{:02}", if cents < 0 { "-" } else { "" }, cents.abs() / 100, cents.abs() % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_amounts() {
        assert_eq!(parse_euro("12,5"), Some(1250));
        assert_eq!(parse_euro("12.05"), Some(1205));
        assert_eq!(parse_euro("7"), Some(700));
        assert_eq!(parse_euro(" 1 234,00 € "), Some(123400));
        assert_eq!(parse_euro("-3,20"), Some(-320));
        assert_eq!(parse_euro("abc"), None);
        assert_eq!(parse_euro("1,234"), None);
        assert_eq!(parse_euro(""), None);
        assert_eq!(parse_euro("1.2.3"), None);
    }

    #[test]
    fn formats_amounts() {
        assert_eq!(fmt_input(12345), "123,45");
        assert_eq!(fmt_input(-5), "-0,05");
        assert_eq!(parse_euro(&fmt_input(99901)), Some(99901));
    }

    #[test]
    fn auto_backup_once_per_day_and_prunes() {
        let home = std::env::temp_dir().join(format!("hok-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::env::set_var("HOKESTERAL_HOME", &home);
        let db = Db::open_memory().unwrap();
        let d0 = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        for i in 0..6 {
            assert!(auto_backup(&db, d0 + chrono::Duration::days(i), 3).is_some());
        }
        assert!(auto_backup(&db, d0 + chrono::Duration::days(5), 3).is_none(), "nur eines pro Tag");
        let n = std::fs::read_dir(backups_dir()).unwrap().count();
        assert_eq!(n, 3);
        let _ = std::fs::remove_dir_all(&home);
    }
}
