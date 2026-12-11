//! Rust implementation of `gleam/bool`.

/// Gleam's `bool.guard`: `consequence` is a value, so it is already built;
/// only `alternative` waits. (Before patch 0059 this took two functions,
/// which is `lazy_guard`.)
pub fn guard<T>(requirement: bool, consequence: T, alternative: impl Fn() -> T) -> T {
    if requirement {
        consequence
    } else {
        alternative()
    }
}

pub fn lazy_guard<T>(requirement: bool, consequence: impl Fn() -> T, alternative: impl Fn() -> T) -> T {
    if requirement {
        consequence()
    } else {
        alternative()
    }
}

pub fn to_string(x: bool) -> String {
    if x {
        "True".to_string()
    } else {
        "False".to_string()
    }
}

pub fn negate(x: bool) -> bool {
    !x
}
