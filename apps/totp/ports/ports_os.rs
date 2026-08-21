// OS utilities for the Glust TOTP manager.
// Called from Gleam via `@external(erlang, "ports_os", ...)`.

pub fn unix_time_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system time before unix epoch")
        .as_secs() as i64
}

pub fn args() -> Vec<String> {
    std::env::args().skip(1).collect()
}

pub fn home_dir() -> Result<String, String> {
    std::env::var("HOME").map_err(|_| "cannot determine home directory".to_string())
}

pub fn env_var(name: String) -> Result<String, String> {
    std::env::var(&name).map_err(|_| format!("environment variable {name} is not set"))
}

pub fn read_line(prompt: String) -> String {
    use std::io::Write;
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    line.trim_end().to_string()
}

pub fn parse_int(s: String) -> Result<i64, String> {
    s.trim()
        .parse::<i64>()
        .map_err(|e| format!("cannot parse {s:?} as an integer: {e}"))
}

pub fn percent_decode(s: String) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}