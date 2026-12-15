// Bindet das fertige HoKesteral.exe in den Installer ein (Pfad über HOKESTERAL_EXE).
fn main() {
    println!("cargo:rerun-if-env-changed=HOKESTERAL_EXE");
    let p = std::env::var("HOKESTERAL_EXE").unwrap_or_default();
    if !p.is_empty() {
        println!("cargo:rerun-if-changed={p}");
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("payload.rs");
    let code = if p.is_empty() { "pub const APP: &[u8] = &[];".to_string() } else { format!("pub const APP: &[u8] = include_bytes!({p:?});") };
    std::fs::write(out, code).unwrap();
}
