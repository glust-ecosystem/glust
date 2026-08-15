//! Rust implementation of `gleam/io`.

pub fn println(s: String) {
    println!("{s}");
}

pub fn print(s: String) {
    print!("{s}");
}

pub fn debug<T: std::fmt::Debug>(term: T, label: String) -> T {
    eprintln!("{label}: {term:?}");
    term
}
