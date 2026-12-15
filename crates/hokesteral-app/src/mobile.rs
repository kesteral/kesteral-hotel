//! Handy-Ansicht für Housekeeping und Rezeption im Hausnetz (WLAN): kleiner eingebauter Webserver,
//! geschützt mit einer PIN. Keine App-Installation nötig, jeder Handy-Browser genügt.

use hokesteral_core::*;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct Server {
    stop: Arc<AtomicBool>,
    pub port: u16,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// IP-Adresse dieses PCs im lokalen Netz (es wird kein Paket gesendet).
pub fn local_ip() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.168.1.1:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

pub fn start(db_path: std::path::PathBuf, port: u16, pin: String) -> std::io::Result<Server> {
    let listener = TcpListener::bind(("0.0.0.0", port))?;
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::spawn(move || {
        let Ok(db) = Db::open(&db_path.to_string_lossy()) else { return };
        while !flag.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((s, _)) => {
                    let _ = s.set_nonblocking(false);
                    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
                    let _ = handle(&db, s, &pin);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(150)),
            }
        }
    });
    Ok(Server { stop, port })
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn query(path: &str, key: &str) -> Option<String> {
    let q = path.split_once('?')?.1;
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| v.replace('+', " "))
    })
}

fn respond(mut s: TcpStream, status: &str, headers: &str, body: &str) -> std::io::Result<()> {
    write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{headers}\r\n{body}", body.len())
}

const STYLE: &str = "<meta name=viewport content='width=device-width,initial-scale=1'><style>body{font-family:sans-serif;font-size:20px;margin:12px;background:#fafafa;color:#111}a.b,button{display:inline-block;padding:12px 14px;margin:3px;border-radius:8px;border:0;font-size:18px;text-decoration:none;color:#fff}.clean{background:#2e7d32}.dirty{background:#e08a00}.inspected{background:#1565c0}.ooo{background:#666}.room{background:#fff;border:1px solid #ddd;border-radius:10px;padding:10px;margin:10px 0}h1{font-size:24px}input{font-size:24px;padding:8px;width:8em}</style>";

fn handle(db: &Db, s: TcpStream, pin: &str) -> std::io::Result<()> {
    let mut r = BufReader::new(s.try_clone()?);
    let mut first = String::new();
    r.read_line(&mut first)?;
    let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
    let mut authed = false;
    loop {
        let mut l = String::new();
        if r.read_line(&mut l)? == 0 || l.trim().is_empty() {
            break;
        }
        if l.to_ascii_lowercase().starts_with("cookie:") && l.contains(&format!("hkpin={pin}")) && !pin.is_empty() {
            authed = true;
        }
    }
    if path.starts_with("/login") {
        if query(&path, "pin").as_deref() == Some(pin) && !pin.is_empty() {
            return respond(s, "303 See Other", &format!("Set-Cookie: hkpin={pin}; HttpOnly; SameSite=Strict; Max-Age=2592000\r\nLocation: /\r\n"), "");
        }
        std::thread::sleep(Duration::from_secs(2)); // bremst Durchprobieren
    }
    if !authed {
        let body = format!("<!doctype html><html><head>{STYLE}<title>HoKesteral</title></head><body><h1>HoKesteral Housekeeping</h1><form action=/login><p>PIN:</p><input name=pin type=password inputmode=numeric autofocus> <button class=inspected>Anmelden</button></form></body></html>");
        return respond(s, "200 OK", "", &body);
    }
    if path.starts_with("/set") {
        if let (Some(room), Some(hk)) = (query(&path, "room").and_then(|v| v.parse::<i64>().ok()), query(&path, "hk")) {
            let _ = db.set_housekeeping(room, Housekeeping::from_code(&hk));
        }
        return respond(s, "303 See Other", "Location: /\r\n", "");
    }
    let today = chrono::Local::now().date_naive();
    let arr: Vec<Option<i64>> = db.arrivals_on(today).unwrap_or_default().iter().map(|r| r.room_id).collect();
    let dep: Vec<Option<i64>> = db.departures_on(today).unwrap_or_default().iter().map(|r| r.room_id).collect();
    let mut body = format!("<!doctype html><html><head>{STYLE}<title>Zimmer</title></head><body><h1>Zimmerstatus {}</h1><a class='b inspected' href=/>Aktualisieren</a>", date_de(today));
    for room in db.rooms().unwrap_or_default() {
        let mut info = vec![];
        if dep.contains(&Some(room.id)) {
            info.push("Abreise heute");
        }
        if arr.contains(&Some(room.id)) {
            info.push("Anreise heute");
        }
        body += &format!("<div class=room><b>Zimmer {}</b> – <span class='{}' style='padding:2px 8px;border-radius:6px;color:#fff'>{}</span> <small>{}</small><br>", esc(&room.number), room.hk.code(), room.hk.label(), info.join(", "));
        for h in [Housekeeping::Clean, Housekeeping::Dirty, Housekeeping::Inspected, Housekeeping::OutOfOrder] {
            if h != room.hk {
                body += &format!("<a class='b {}' href='/set?room={}&hk={}'>{}</a>", h.code(), room.id, h.code(), h.label());
            }
        }
        body += "</div>";
    }
    body += "</body></html>";
    respond(s, "200 OK", "", &body)
}

impl crate::App {
    pub fn mobile_section(&mut self, ui: &mut eframe::egui::Ui) {
        let get = |db: &Db, k: &str| db.setting(k).ok().flatten().unwrap_or_default();
        let mut port: u16 = get(&self.db, "mobile_port").parse().unwrap_or(8088);
        let mut on = self.x.mobile.is_some();
        ui.label("Housekeeping und Rezeption können den Zimmerstatus im Handy-Browser sehen und ändern (gleiches WLAN wie dieser PC).");
        ui.horizontal(|ui| {
            ui.label("Port");
            if ui.add(eframe::egui::DragValue::new(&mut port).range(1024..=65000)).changed() {
                let _ = self.db.set_setting("mobile_port", &port.to_string());
            }
            if ui.checkbox(&mut on, "Handy-Ansicht aktiv").changed() {
                let _ = self.db.set_setting("mobile_on", if on { "1" } else { "" });
                if on {
                    self.start_mobile();
                } else {
                    self.x.mobile = None;
                }
            }
        });
        if let Some(srv) = &self.x.mobile {
            let pin = get(&self.db, "mobile_pin");
            ui.strong(format!("Im Handy-Browser öffnen: http://{}:{}", local_ip(), srv.port));
            ui.label(format!("PIN: {pin}"));
            if ui.button("Neue PIN erzeugen").on_hover_text("alle Handys müssen sich neu anmelden").clicked() {
                let _ = self.db.set_setting("mobile_pin", "");
                self.x.mobile = None;
                self.start_mobile();
            }
            ui.small("Windows fragt beim ersten Start, ob der Zugriff im privaten Netzwerk erlaubt wird: bitte zulassen.");
        }
    }

    pub fn start_mobile(&mut self) {
        if self.demo_or_test() {
            return;
        }
        let mut pin = self.db.setting("mobile_pin").ok().flatten().unwrap_or_default();
        if pin.len() < 6 {
            let mut b = [0u8; 4];
            let _ = getrandom::fill(&mut b);
            pin = format!("{:06}", u32::from_le_bytes(b) % 1_000_000);
            let _ = self.db.set_setting("mobile_pin", &pin);
        }
        let port: u16 = self.db.setting("mobile_port").ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(8088);
        match start(crate::paths::db_path(self.demo), port, pin) {
            Ok(s) => self.x.mobile = Some(s),
            Err(e) => self.err(&format!("Handy-Ansicht konnte nicht starten (Port {port}): {e}")),
        }
    }

    fn demo_or_test(&self) -> bool {
        cfg!(test)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn get(port: u16, path: &str, cookie: Option<&str>) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let c = cookie.map(|c| format!("Cookie: hkpin={c}\r\n")).unwrap_or_default();
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n{c}\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn pin_protected_housekeeping_page() {
        let dir = std::env::temp_dir().join(format!("hk-mobile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("m.db");
        let _ = std::fs::remove_file(&path);
        let mut db = Db::open(&path.to_string_lossy()).unwrap();
        db.seed_demo(chrono::Local::now().date_naive()).unwrap();
        let room = db.rooms().unwrap()[0].clone();
        let port = 39000 + (std::process::id() % 2000) as u16;
        let _srv = start(path.clone(), port, "123456".into()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(get(port, "/", None).contains("PIN"));
        assert!(!get(port, "/", Some("000000")).contains("Zimmerstatus"));
        assert!(get(port, "/login?pin=123456", None).contains("Set-Cookie: hkpin=123456"));
        assert!(get(port, "/", Some("123456")).contains("Zimmerstatus"));
        get(port, &format!("/set?room={}&hk=ooo", room.id), Some("123456"));
        assert_eq!(db.rooms().unwrap()[0].hk, Housekeeping::OutOfOrder);
        get(port, &format!("/set?room={}&hk=clean", room.id), None); // ohne PIN: keine Wirkung
        assert_eq!(db.rooms().unwrap()[0].hk, Housekeeping::OutOfOrder);
    }
}
