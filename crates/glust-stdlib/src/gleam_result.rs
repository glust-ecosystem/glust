//! Rust implementation of `gleam/result`. Errors are generic (`E`), matching
//! Gleam's `Result(a, e)`.

pub fn map<T, U, E>(result: Result<T, E>, fun: impl Fn(T) -> U) -> Result<U, E> {
    result.map(fun)
}

pub fn map_error<T, E, F>(result: Result<T, E>, fun: impl Fn(E) -> F) -> Result<T, F> {
    result.map_err(fun)
}

pub fn then<T, U, E>(result: Result<T, E>, fun: impl Fn(T) -> Result<U, E>) -> Result<U, E> {
    result.and_then(fun)
}

/// `try` is a Rust keyword, so the function is spelled `r#try` here; generated
/// code calls it as `result::r#try`.
pub fn r#try<T, U, E>(result: Result<T, E>, fun: impl Fn(T) -> Result<U, E>) -> Result<U, E> {
    result.and_then(fun)
}

pub fn unwrap<T, E>(result: Result<T, E>, default: T) -> T {
    result.unwrap_or(default)
}

pub fn unwrap_or<T, E>(result: Result<T, E>, default: T) -> T {
    result.unwrap_or(default)
}

pub fn or<T, E>(first: Result<T, E>, second: Result<T, E>) -> Result<T, E> {
    first.or(second)
}

pub fn and<T, U, E>(first: Result<T, E>, second: Result<U, E>) -> Result<U, E> {
    first.and(second)
}

pub fn is_ok<T, E>(result: Result<T, E>) -> bool {
    result.is_ok()
}

pub fn is_error<T, E>(result: Result<T, E>) -> bool {
    result.is_err()
}

pub fn replace<T, U, E>(result: Result<T, E>, value: U) -> Result<U, E> {
    result.map(|_| value)
}

pub fn map2<A, B, C, E>(
    first: Result<A, E>,
    second: Result<B, E>,
    fun: impl Fn(A, B) -> C,
) -> Result<C, E> {
    first.and_then(|a| second.map(|b| fun(a, b)))
}

pub fn all<T, E>(results: Vec<Result<T, E>>) -> Result<Vec<T>, E> {
    results.into_iter().collect()
}

pub fn values<T, E>(results: Vec<Result<T, E>>) -> Vec<T> {
    results.into_iter().filter_map(|r| r.ok()).collect()
}
