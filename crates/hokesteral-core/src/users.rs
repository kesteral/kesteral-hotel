//! Benutzerverwaltung mit Rollen (Supervisor, Leitung, Rezeption, Hausdame/Aushilfe) und Argon2-Passwörtern.

use crate::db::*;
use crate::model::*;
use argon2::Argon2;
use rusqlite::{params, OptionalExtension};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect()
}
fn hash(pw: &str, salt: &[u8]) -> Result<String> {
    let mut out = [0u8; 32];
    Argon2::default().hash_password_into(pw.as_bytes(), salt, &mut out).map_err(|e| Error::Invalid(format!("Passwort-Hash: {e}")))?;
    Ok(hex(&out))
}

impl Db {
    /// Gibt es überhaupt Benutzer? Ohne Benutzer läuft das Programm im Einzelplatzmodus ohne Anmeldung.
    pub fn users_enabled(&self) -> Result<bool> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM users WHERE active=1", [], |r| r.get(0))?;
        Ok(n > 0)
    }
    pub fn users(&self) -> Result<Vec<User>> {
        let mut s = self.conn.prepare("SELECT id,login,name,role,active FROM users ORDER BY login")?;
        let v = s
            .query_map([], |r| {
                Ok(User { id: r.get(0)?, login: r.get(1)?, name: r.get(2)?, role: Role::from_code(&r.get::<_, String>(3)?), active: r.get::<_, i64>(4)? != 0 })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Legt einen Benutzer an. Der erste Benutzer muss Supervisor sein.
    pub fn add_user(&self, login: &str, name: &str, role: Role, password: &str) -> Result<i64> {
        let login = login.trim().to_lowercase();
        if login.is_empty() || name.trim().is_empty() {
            return invalid("Anmeldename und Name sind Pflicht");
        }
        if password.chars().count() < 8 {
            return invalid("Passwort muss mindestens 8 Zeichen haben");
        }
        if !self.users_enabled()? && role != Role::Supervisor {
            return invalid("Der erste Benutzer muss Supervisor sein");
        }
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|e| Error::Invalid(format!("Zufallszahlen: {e}")))?;
        let h = hash(password, &salt)?;
        self.conn
            .execute(
                "INSERT INTO users(login,name,role,pw_hash,pw_salt,active) VALUES(?,?,?,?,?,1)",
                params![login, name.trim(), role.code(), h, hex(&salt)],
            )
            .map_err(|_| Error::Invalid("Anmeldename ist bereits vergeben".into()))?;
        let id = self.conn.last_insert_rowid();
        self.log("Benutzer", &format!("angelegt: {login} ({})", role.label()));
        Ok(id)
    }
    pub fn set_password(&self, user_id: i64, password: &str) -> Result<()> {
        if password.chars().count() < 8 {
            return invalid("Passwort muss mindestens 8 Zeichen haben");
        }
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|e| Error::Invalid(format!("Zufallszahlen: {e}")))?;
        self.conn.execute("UPDATE users SET pw_hash=?, pw_salt=? WHERE id=?", params![hash(password, &salt)?, hex(&salt), user_id])?;
        self.log("Benutzer", &format!("Passwort geändert: {user_id}"));
        Ok(())
    }
    pub fn update_user(&self, user_id: i64, name: &str, role: Role, active: bool) -> Result<()> {
        let users = self.users()?;
        let supervisors = users.iter().filter(|u| u.active && u.role == Role::Supervisor && u.id != user_id).count();
        if supervisors == 0 && (role != Role::Supervisor || !active) {
            return invalid("Es muss mindestens ein aktiver Supervisor bleiben");
        }
        self.conn.execute("UPDATE users SET name=?, role=?, active=? WHERE id=?", params![name.trim(), role.code(), active as i64, user_id])?;
        self.log("Benutzer", &format!("geändert: {user_id}"));
        Ok(())
    }
    /// Anmeldung. Gibt den Benutzer zurück und setzt ihn als aktuellen Benutzer für das Protokoll.
    pub fn login(&self, login: &str, password: &str) -> Result<User> {
        let row: Option<(i64, String, String, String, String, i64)> = self
            .conn
            .query_row(
                "SELECT id,name,role,pw_hash,pw_salt,active FROM users WHERE login=?",
                [login.trim().to_lowercase()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()?;
        let fail = || Error::Invalid("Anmeldename oder Passwort falsch".into());
        let (id, name, role, h, salt, active) = row.ok_or_else(fail)?;
        if active == 0 || hash(password, &unhex(&salt))? != h {
            self.log("Anmeldung", &format!("fehlgeschlagen: {}", login.trim()));
            return Err(fail());
        }
        self.set_current_user(&name)?;
        self.log("Anmeldung", &format!("{name} angemeldet"));
        Ok(User { id, login: login.trim().to_lowercase(), name, role: Role::from_code(&role), active: true })
    }
}
