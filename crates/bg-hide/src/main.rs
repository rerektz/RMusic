// GUI-subsystem shim that hides the rustypipe-botguard.exe console flash.
// Forwards args to the real botguard exe spawned with CREATE_NO_WINDOW and
// pipes stdin/stdout/stderr byte-for-byte (RustyPipe reads JSON from stdout).
#![windows_subsystem = "windows"]

use std::io::{Read, Write};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

// CREATE_NO_WINDOW without pulling in the `windows` crate.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn real_botguard_path() -> std::path::PathBuf {
    // Wrapper is installed as "rustypipe-botguard.exe"; the real binary is renamed
    // to "rustypipe-botguard-real.exe" next to it.
    let mut p = std::env::current_exe().unwrap_or_default();
    p.pop();
    p.join("rustypipe-botguard-real.exe")
}

fn main() {
    let real = real_botguard_path();
    let target = if real.exists() {
        real
    } else {
        // Dev fallback: PATH lookup; window may flash only in dev builds.
        std::path::PathBuf::from("rustypipe-botguard.exe")
    };

    let mut cmd = Command::new(&target);
    cmd.args(std::env::args_os().skip(1))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            // RustyPipe only reads stdout; report failure on stderr like the real exe would.
            let _ = std::io::stderr().write_all(format!("{e}\n").as_bytes());
            std::process::exit(1);
        }
    };

    // Forward stdin (request JSON from RustyPipe), then collect stdout/stderr.
    let mut stdin_buf = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut stdin_buf);
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(&stdin_buf);
    }

    // Drain stderr on a dedicated thread so a chatty child cannot deadlock stdout pipes.
    let stderr_handle = child.stderr.take().map(|mut s| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = s.read_to_end(&mut buf);
            buf
        })
    });
    let stdout = child.stdout.take().map(|mut s| {
        let mut buf = Vec::new();
        let _ = s.read_to_end(&mut buf);
        buf
    });
    let stderr = stderr_handle.and_then(|h| h.join().ok());
    let status = child.wait();

    if let Some(Some(out)) = stdout.map(|o| if o.is_empty() { None } else { Some(o) }) {
        let _ = std::io::stdout().write_all(&out);
    }
    if let Some(Some(err)) = stderr.map(|o| if o.is_empty() { None } else { Some(o) }) {
        let _ = std::io::stderr().write_all(&err);
    }
    let code = status.map(|s| s.code().unwrap_or(1)).unwrap_or(1);
    std::process::exit(code);
}
