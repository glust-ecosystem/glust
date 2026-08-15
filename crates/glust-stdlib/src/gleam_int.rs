//! Rust implementation of `gleam/int`.

pub fn add(a: i64, b: i64) -> i64 {
    a + b
}

pub fn subtract(a: i64, b: i64) -> i64 {
    a - b
}

pub fn multiply(a: i64, b: i64) -> i64 {
    a * b
}

pub fn divide(a: i64, b: i64) -> Result<i64, ()> {
    if b == 0 {
        Err(())
    } else {
        Ok(a / b)
    }
}

pub fn to_string(x: i64) -> String {
    x.to_string()
}

pub fn min(a: i64, b: i64) -> i64 {
    a.min(b)
}

pub fn max(a: i64, b: i64) -> i64 {
    a.max(b)
}
