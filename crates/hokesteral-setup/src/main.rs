//! HoKesteral Setup: installiert pro Benutzer nach %LOCALAPPDATA%\Programs\HoKesteral
//! (keine Administratorrechte nötig), legt Startmenü- und Desktop-Verknüpfung an und trägt
//! das Programm unter „Apps & Features“ zur Deinstallation ein. Aufruf mit /uninstall entfernt es wieder.
//! Daten (Datenbank, Sicherungen, Dokumente) bleiben bei der Deinstallation erhalten.
//! Schalter: /S oder /silent = ohne Rückfragen.

mod payload {
    include!(concat!(env!("OUT_DIR"), "/payload.rs"));
}

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const NAME: &str = "HoKesteral";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const REG: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\HoKesteral";

fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\HoKesteral"));
    base.join("Programs").join(NAME)
}

fn quiet() -> bool {
    std::env::args().any(|a| matches!(a.to_lowercase().as_str(), "/s" | "/silent" | "--silent"))
}

fn ask(q: &str) -> bool {
    if quiet() {
        return true;
    }
    print!("{q} [J/n] ");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
    !s.trim().to_lowercase().starts_with('n')
}

fn pause() {
    if !quiet() {
        println!("\nEnter drücken zum Schließen …");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
}

fn run(cmd: &str, args: &[&str]) -> bool {
    hidden(Command::new(cmd).args(args)).status().map(|s| s.success()).unwrap_or(false)
}

#[cfg(windows)]
fn hidden(c: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000)
}
#[cfg(not(windows))]
fn hidden(c: &mut Command) -> &mut Command {
    c
}

fn shortcut(lnk: &Path, target: &Path, dir: &Path) -> bool {
    let ps = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Description='Hotelverwaltung';$s.Save()",
        lnk.display().to_string().replace('\'', "''"),
        target.display().to_string().replace('\'', "''"),
        dir.display().to_string().replace('\'', "''")
    );
    run("powershell", &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
}

fn start_menu() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{NAME}.lnk")))
}
fn desktop() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|a| PathBuf::from(a).join("Desktop").join(format!("{NAME}.lnk")))
}

fn install() -> Result<(), String> {
    if payload::APP.is_empty() {
        return Err("Dieses Setup enthält kein Programm (Build-Fehler).".into());
    }
    println!("{NAME} {VERSION} – Installation\n");
    let dir = install_dir();
    println!("Zielordner: {}", dir.display());
    if !ask("Jetzt installieren?") {
        return Err("Abgebrochen.".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("Ordner kann nicht angelegt werden: {e}"))?;
    let exe = dir.join("HoKesteral.exe");
    // Läuft das Programm noch? Dann lässt sich die Datei nicht ersetzen.
    let tmp = dir.join("HoKesteral.exe.new");
    std::fs::write(&tmp, payload::APP).map_err(|e| format!("Schreiben fehlgeschlagen: {e}"))?;
    if exe.exists() && std::fs::remove_file(&exe).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err("HoKesteral läuft noch. Bitte das Programm schließen und Setup erneut starten.".into());
    }
    std::fs::rename(&tmp, &exe).map_err(|e| e.to_string())?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let un = dir.join("Deinstallieren.exe");
    if me != un {
        std::fs::copy(&me, &un).map_err(|e| format!("Deinstallationsprogramm: {e}"))?;
    }
    if let Some(l) = start_menu() {
        shortcut(&l, &exe, &dir);
    }
    if ask("Verknüpfung auf dem Desktop anlegen?") {
        if let Some(l) = desktop() {
            shortcut(&l, &exe, &dir);
        }
    }
    let size_kb = (payload::APP.len() as u64 * 2 / 1024).to_string();
    let uninstall = format!("\"{}\" /uninstall", un.display());
    for (k, t, v) in [
        ("DisplayName", "REG_SZ", NAME),
        ("DisplayVersion", "REG_SZ", VERSION),
        ("Publisher", "REG_SZ", NAME),
        ("DisplayIcon", "REG_SZ", &exe.display().to_string()),
        ("InstallLocation", "REG_SZ", &dir.display().to_string()),
        ("UninstallString", "REG_SZ", &uninstall),
        ("QuietUninstallString", "REG_SZ", &format!("{uninstall} /S")),
        ("EstimatedSize", "REG_DWORD", &size_kb),
        ("NoModify", "REG_DWORD", "1"),
        ("NoRepair", "REG_DWORD", "1"),
    ] {
        run("reg", &["add", REG, "/v", k, "/t", t, "/d", v, "/f"]);
    }
    println!("\nInstallation abgeschlossen. HoKesteral finden Sie im Startmenü.");
    if ask("HoKesteral jetzt starten?") {
        let _ = Command::new(&exe).current_dir(&dir).spawn();
    }
    Ok(())
}

fn uninstall() -> Result<(), String> {
    println!("{NAME} – Deinstallation\n");
    println!("Ihre Daten (Datenbank, Sicherungen, Rechnungen) bleiben erhalten.");
    if !ask("HoKesteral wirklich entfernen?") {
        return Err("Abgebrochen.".into());
    }
    let dir = install_dir();
    if std::fs::remove_file(dir.join("HoKesteral.exe")).is_err() && dir.join("HoKesteral.exe").exists() {
        return Err("HoKesteral läuft noch. Bitte schließen und erneut versuchen.".into());
    }
    for l in [start_menu(), desktop()].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    run("reg", &["delete", REG, "/f"]);
    // Das laufende Deinstallationsprogramm kann sich nicht selbst löschen: verzögert über cmd entfernen.
    let me = std::env::current_exe().unwrap_or_default();
    let cmd = format!("ping 127.0.0.1 -n 3 > nul & del /f /q \"{}\" & rmdir \"{}\"", me.display(), dir.display());
    let _ = hidden(Command::new("cmd").args(["/C", &cmd])).spawn();
    println!("HoKesteral wurde entfernt.");
    Ok(())
}

fn main() {
    let un = std::env::args().any(|a| a.eq_ignore_ascii_case("/uninstall"))
        || std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase())).is_some_and(|s| s.starts_with("deinstall"));
    let res = if un { uninstall() } else { install() };
    if let Err(e) = res {
        println!("\n{e}");
        pause();
        std::process::exit(1);
    }
    pause();
}
