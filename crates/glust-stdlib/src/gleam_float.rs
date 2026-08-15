//! Rust implementation of `gleam/float`.

pub fn add(a: f64, b: f64) -> f64 {
    a + b
}

pub fn subtract(a: f64, b: f64) -> f64 {
    a - b
}

pub fn multiply(a: f64, b: f64) -> f64 {
    a * b
}

pub fn divide(a: f64, b: f64) -> f64 {
    a / b
}

pub fn to_string(x: f64) -> String {
    format!("{x}")
}

pub fn floor(x: f64) -> i64 {
    x.floor() as i64
}

pub fn ceiling(x: f64) -> i64 {
    x.ceil() as i64
}

pub fn round(x: f64) -> i64 {
    x.round() as i64
}

pub fn truncate(x: f64) -> i64 {
    x.trunc() as i64
}

pub fn absolute_value(x: f64) -> f64 {
    x.abs()
}
