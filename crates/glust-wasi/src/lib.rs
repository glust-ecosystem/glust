//! Glust WASI Standard Library
//!
//! Provides Rust implementations of Gleam standard library functions
//! backed by WASI (WebAssembly System Interface) imports.
//!
//! This crate provides the runtime implementations that the WASM backend
//! calls into for standard library functions like I/O, file operations,
//! random numbers, etc.

use anyhow::Result;
use std::collections::HashMap;
use wasmtime::{Engine, Func, Instance, Linker, Module, Store};

/// WASI-backed standard library module.
/// Each function is backed by a WASI import or a pure Rust implementation.
pub struct WasiStdlib {
    engine: Engine,
    linker: Linker<WasiState>,
}

struct WasiState {
    env_vars: HashMap<String, String>,
    rng_state: u64,
}

impl WasiState {
    fn new() -> Self {
        Self {
            env_vars: HashMap::new(),
            rng_state: 0x1234_5678_9abc_def0,
        }
    }
}

impl WasiStdlib {
    /// Create a new WASI stdlib instance.
    pub fn new() -> Result<Self> {
        let engine = Engine::default();
        let linker = Linker::new(&engine);

        // Add basic WASI imports (fd_write, fd_read, proc_exit, etc.)
        // For now, we'll add them manually when needed
        // The actual WASI imports will be added by the WASM runtime

        Ok(Self { engine, linker })
    }

    /// Compile and instantiate a WASM module with WASI stdlib linked.
    pub fn instantiate(&self, wasm_bytes: &[u8]) -> Result<Instance> {
        let mut store = Store::new(&self.engine, WasiState::new());
        let module = Module::new(&self.engine, wasm_bytes)?;
        let instance = self.linker.instantiate(&mut store, &module)?;
        Ok(instance)
    }

    /// Get a function from an instantiated module.
    pub fn get_function(&self, instance: &Instance, name: &str) -> Result<Func> {
        instance
            .get_func(&mut Store::new(&self.engine, WasiState::new()), name)
            .ok_or_else(|| anyhow::anyhow!("function '{}' not found", name))
    }
}

// Pure Rust implementations for functions not directly provided by WASI
impl WasiStdlib {
    /// Generate random bytes using a simple LCG (for environments without WASI random)
    pub fn random_bytes(&self, len: usize) -> Vec<u8> {
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            out.push((state >> 32) as u8);
        }
        out
    }

    /// Current timestamp in milliseconds
    pub fn now_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }

    /// UUID v4 generation (simplified)
    pub fn uuid_v4(&self) -> String {
        use std::fmt::Write;
        let bytes = self.random_bytes(16);
        let mut uuid = String::with_capacity(36);
        for (i, b) in bytes.iter().enumerate() {
            if i == 4 || i == 6 || i == 8 || i == 10 {
                uuid.push('-');
            }
            write!(&mut uuid, "{:02x}", b).unwrap();
        }
        // Set version (4) and variant bits
        uuid.replace_range(14..15, "4");
        uuid.replace_range(19..20, &format!("{:x}", (bytes[8] & 0x3f) | 0x80));
        uuid
    }
}

// Higher-level stdlib functions that compose WASI calls
pub mod gleam_list {
    pub fn new<T>() -> Vec<T> {
        Vec::new()
    }
    pub fn push<T>(list: &mut Vec<T>, item: T) {
        list.push(item);
    }
    pub fn pop<T>(list: &mut Vec<T>) -> Option<T> {
        list.pop()
    }
    pub fn len<T>(list: &Vec<T>) -> i64 {
        list.len() as i64
    }
    pub fn get<T: Clone>(list: &Vec<T>, index: i64) -> Option<T> {
        if index >= 0 && (index as usize) < list.len() {
            Some(list[index as usize].clone())
        } else {
            None
        }
    }
}

pub mod gleam_string {
    pub fn concat(parts: &[String]) -> String {
        parts.join("")
    }
    pub fn length(s: &str) -> i64 {
        s.len() as i64
    }
    pub fn split(s: &str, delimiter: &str) -> Vec<String> {
        s.split(delimiter).map(|s| s.to_string()).collect()
    }
    pub fn trim(s: &str) -> String {
        s.trim().to_string()
    }
    pub fn to_uppercase(s: &str) -> String {
        s.to_uppercase()
    }
    pub fn to_lowercase(s: &str) -> String {
        s.to_lowercase()
    }
}

pub mod gleam_int {
    pub fn to_string(n: i64) -> String {
        n.to_string()
    }
    pub fn parse(s: &str) -> Result<i64, String> {
        s.parse().map_err(|_| "invalid int".to_string())
    }
    pub fn abs(n: i64) -> i64 {
        n.abs()
    }
    pub fn min(a: i64, b: i64) -> i64 {
        a.min(b)
    }
    pub fn max(a: i64, b: i64) -> i64 {
        a.max(b)
    }
}

pub mod gleam_float {
    pub fn to_string(f: f64) -> String {
        f.to_string()
    }
    pub fn parse(s: &str) -> Result<f64, String> {
        s.parse().map_err(|_| "invalid float".to_string())
    }
    pub fn abs(f: f64) -> f64 {
        f.abs()
    }
    pub fn floor(f: f64) -> i64 {
        f.floor() as i64
    }
    pub fn ceil(f: f64) -> i64 {
        f.ceil() as i64
    }
    pub fn round(f: f64) -> i64 {
        f.round() as i64
    }
    pub fn sqrt(f: f64) -> f64 {
        f.sqrt()
    }
    pub fn sin(f: f64) -> f64 {
        f.sin()
    }
    pub fn cos(f: f64) -> f64 {
        f.cos()
    }
}

pub mod gleam_io {
    use std::io::{self, Write};
    pub fn print(s: &str) {
        let _ = io::stdout().write_all(s.as_bytes());
    }
    pub fn println(s: &str) {
        println!("{}", s);
    }
    pub fn debug<T: std::fmt::Debug>(label: &str, value: &T) {
        eprintln!("{}: {:?}", label, value);
    }
}

pub mod gleam_random {
    use crate::WasiStdlib;
    static INSTANCE: std::sync::LazyLock<WasiStdlib> =
        std::sync::LazyLock::new(|| WasiStdlib::new().unwrap());

    pub fn uniform_int(min: i64, max: i64) -> i64 {
        let range = (max - min + 1) as u64;
        let bytes = INSTANCE.random_bytes(8);
        let val = u64::from_le_bytes(bytes[..8].try_into().unwrap());
        min + (val % range) as i64
    }
    pub fn uniform_float() -> f64 {
        let bytes = INSTANCE.random_bytes(8);
        let val = u64::from_le_bytes(bytes[..8].try_into().unwrap());
        (val as f64) / (u64::MAX as f64)
    }
    pub fn shuffle<T>(list: &mut [T]) {
        use rand::seq::SliceRandom;
        let mut rng = rand::thread_rng();
        list.shuffle(&mut rng);
    }
}

pub mod gleam_time {
    use crate::WasiStdlib;
    static INSTANCE: std::sync::LazyLock<WasiStdlib> =
        std::sync::LazyLock::new(|| WasiStdlib::new().unwrap());

    pub fn now() -> u64 {
        INSTANCE.now_ms()
    }
    pub fn sleep_ms(ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

pub mod gleam_uuid {
    use crate::WasiStdlib;
    static INSTANCE: std::sync::LazyLock<WasiStdlib> =
        std::sync::LazyLock::new(|| WasiStdlib::new().unwrap());

    pub fn new() -> String {
        INSTANCE.uuid_v4()
    }
}

pub mod gleam_file {
    use std::fs;
    use std::path::Path;

    pub fn read(path: &str) -> Result<String, String> {
        fs::read_to_string(Path::new(path)).map_err(|e| e.to_string())
    }
    pub fn write(path: &str, content: &str) -> Result<(), String> {
        fs::write(Path::new(path), content).map_err(|e| e.to_string())
    }
    pub fn append(path: &str, content: &str) -> Result<(), String> {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(Path::new(path))
            .map_err(|e| e.to_string())?;
        use std::io::Write;
        file.write_all(content.as_bytes())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    pub fn exists(path: &str) -> bool {
        Path::new(path).exists()
    }
    pub fn delete(path: &str) -> Result<(), String> {
        fs::remove_file(Path::new(path)).map_err(|e| e.to_string())
    }
    pub fn list_dir(path: &str) -> Result<Vec<String>, String> {
        Ok(fs::read_dir(Path::new(path))
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().and_then(|e| e.file_name().into_string().ok()))
            .collect::<Vec<_>>())
    }
}

pub mod gleam_process {
    use std::process::Command;

    pub fn run(cmd: &str, args: &[String]) -> Result<(i32, String, String), String> {
        let child = Command::new(cmd)
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;

        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        Ok((
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        ))
    }

    pub fn env_var(name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
    pub fn set_env_var(name: &str, value: &str) {
        std::env::set_var(name, value);
    }
}
