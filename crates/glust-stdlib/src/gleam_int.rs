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

pub fn remainder(a: i64, b: i64) -> Result<i64, ()> {
    if b == 0 {
        Err(())
    } else {
        Ok(a % b)
    }
}

pub fn to_string(x: i64) -> String {
    x.to_string()
}

pub fn to_float(x: i64) -> f64 {
    x as f64
}

pub fn absolute_value(x: i64) -> i64 {
    x.abs()
}

pub fn min(a: i64, b: i64) -> i64 {
    a.min(b)
}

pub fn max(a: i64, b: i64) -> i64 {
    a.max(b)
}

pub fn compare(a: i64, b: i64) -> crate::gleam_order::Order {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => crate::gleam_order::Order::Lt,
        std::cmp::Ordering::Equal => crate::gleam_order::Order::Eq,
        std::cmp::Ordering::Greater => crate::gleam_order::Order::Gt,
    }
}

pub fn clamp(x: i64, from: i64, to: i64) -> i64 {
    x.max(from).min(to)
}

pub fn parse(string: String) -> Result<i64, ()> {
    string.parse().map_err(|_| ())
}

pub fn power(base: i64, exp: i64) -> Result<f64, ()> {
    if exp < 0 {
        Ok((base as f64).powf(exp as f64))
    } else {
        Ok((base as f64).powi(exp as i32))
    }
}

pub fn random() -> i64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let s = RandomState::new();
    let mut hasher = s.build_hasher();
    hasher.write_u64(0);
    hasher.finish() as i64
}

pub fn digits(x: i64) -> Vec<i64> {
    if x == 0 {
        return vec![0];
    }
    let mut n = x.unsigned_abs();
    let mut digits = Vec::new();
    while n > 0 {
        digits.push((n % 10) as i64);
        n /= 10;
    }
    digits.reverse();
    digits
}

pub fn undigits(digit_list: Vec<i64>) -> Result<i64, ()> {
    let mut result: i64 = 0;
    for d in &digit_list {
        if *d < 0 || *d > 9 {
            return Err(());
        }
        result = result
            .checked_mul(10)
            .and_then(|r| r.checked_add(*d))
            .ok_or(())?;
    }
    Ok(result)
}

pub fn to_base(x: i64, base: i64) -> String {
    if x == 0 {
        return "0".to_string();
    }
    let negative = x < 0;
    let mut n = x.unsigned_abs();
    let b = base as u64;
    let mut digits = Vec::new();
    while n > 0 {
        let digit = (n % b) as u8;
        let ch = if digit < 10 {
            b'0' + digit
        } else {
            b'a' + digit - 10
        };
        digits.push(ch as char);
        n /= b;
    }
    if negative {
        digits.push('-');
    }
    digits.reverse();
    digits.into_iter().collect()
}

pub fn byte_size(_x: i64) -> i64 {
    std::mem::size_of::<i64>() as i64
}

pub fn bit_size(_x: i64) -> i64 {
    std::mem::size_of::<i64>() as i64 * 8
}
