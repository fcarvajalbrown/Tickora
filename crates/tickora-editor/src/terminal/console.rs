use std::path::Path;
use std::sync::Once;

const FILES: [(&str, &[u8]); 2] = [
    (
        "conpty.dll",
        include_bytes!("../../../../assets/conpty/conpty.dll"),
    ),
    (
        "OpenConsole.exe",
        include_bytes!("../../../../assets/conpty/OpenConsole.exe"),
    ),
];

pub fn put_beside_the_program() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let program = std::env::current_exe().ok();
        if let Some(folder) = program.as_deref().and_then(Path::parent) {
            for (name, bytes) in FILES {
                let _ = put(folder, name, bytes);
            }
        }
    });
}

fn put(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    let file = folder.join(name);
    if std::fs::read(&file).is_ok_and(|there| there == bytes) {
        return Ok(());
    }
    let first = folder.join(format!("{name}.{}", std::process::id()));
    let written = std::fs::write(&first, bytes).and_then(|()| std::fs::rename(&first, &file));
    if written.is_err() {
        let _ = std::fs::remove_file(&first);
    }
    written
}
