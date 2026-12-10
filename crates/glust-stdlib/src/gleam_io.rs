//! Rust implementation of `gleam/io`.

pub fn println(s: String) {
    println!("{s}");
}

pub fn print(s: String) {
    print!("{s}");
}

pub fn debug<T: std::fmt::Debug>(term: T) -> T {
    eprintln!("{term:?}");
    term
}

pub fn print_error(s: String) {
    eprint!("{s}");
}

pub fn println_error(s: String) {
    eprintln!("{s}");
}
