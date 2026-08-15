//! Rust implementation of `gleam/option`.

pub fn map<T, U>(option: Option<T>, fun: impl Fn(T) -> U) -> Option<U> {
    option.map(fun)
}

pub fn from_result<T, E>(result: Result<T, E>) -> Option<T> {
    result.ok()
}

pub fn then<T, U>(option: Option<T>, fun: impl Fn(T) -> Option<U>) -> Option<U> {
    option.and_then(fun)
}

pub fn unwrap<T>(option: Option<T>, default: T) -> T {
    option.unwrap_or(default)
}

pub fn unwrap_or<T>(option: Option<T>, default: T) -> T {
    option.unwrap_or(default)
}

pub fn is_some<T>(option: Option<T>) -> bool {
    option.is_some()
}

pub fn is_none<T>(option: Option<T>) -> bool {
    option.is_none()
}

pub fn or<T>(first: Option<T>, second: Option<T>) -> Option<T> {
    first.or(second)
}

pub fn and<T, U>(first: Option<T>, second: Option<U>) -> Option<U> {
    first.and(second)
}

pub fn flatten<T>(option: Option<Option<T>>) -> Option<T> {
    option.flatten()
}

pub fn value<T>(option: Option<T>, default: T) -> T {
    option.unwrap_or(default)
}
