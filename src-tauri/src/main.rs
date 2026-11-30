#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("RMusic Panic Hook:\n{info}\n");
        eprintln!("{msg}");
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let log_dir = std::path::PathBuf::from(appdata).join("RMusic");
            let _ = std::fs::create_dir_all(&log_dir);
            let _ = std::fs::write(log_dir.join("crash.log"), &msg);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let _ = std::fs::write(dir.join("crash.log"), &msg);
            }
        }
    }));

    rmusic_lib::run();
}
