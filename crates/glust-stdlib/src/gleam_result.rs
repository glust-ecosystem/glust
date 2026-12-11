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

pub fn unwrap_both<T>(result: Result<T, T>) -> T {
    match result {
        Ok(value) | Err(value) => value,
    }
}

pub fn unwrap_error<T, E>(result: Result<T, E>, default: E) -> E {
    match result {
        Ok(_) => default,
        Err(error) => error,
    }
}

pub fn lazy_unwrap<T, E>(result: Result<T, E>, default: impl Fn() -> T) -> T {
    result.unwrap_or_else(|_| default())
}

pub fn lazy_or<T, E>(first: Result<T, E>, second: impl Fn() -> Result<T, E>) -> Result<T, E> {
    first.or_else(|_| second())
}

pub fn flatten<T, E>(result: Result<Result<T, E>, E>) -> Result<T, E> {
    result.and_then(|inner| inner)
}

pub fn replace_error<T, E, F>(result: Result<T, E>, error: F) -> Result<T, F> {
    result.map_err(|_| error)
}

pub fn try_recover<T, E, F>(result: Result<T, E>, fun: impl Fn(E) -> Result<T, F>) -> Result<T, F> {
    result.or_else(fun)
}

#[cfg(test)]
mod added_tests {
    use super::*;

    #[test]
    fn functions_added_in_patch_0060() {
        assert_eq!(unwrap_both::<i64>(Err(3)), 3);
        assert_eq!(unwrap_error::<i64, &str>(Ok(1), "d"), "d");
        assert_eq!(lazy_unwrap::<i64, ()>(Err(()), || 7), 7);
        assert_eq!(lazy_or::<i64, ()>(Err(()), || Ok(2)), Ok(2));
        assert_eq!(flatten::<i64, ()>(Ok(Ok(5))), Ok(5));
        assert_eq!(replace_error::<i64, (), &str>(Err(()), "e"), Err("e"));
        assert_eq!(try_recover::<i64, (), ()>(Err(()), |_| Ok(9)), Ok(9));
    }
}

/// Gleam's `result.partition`: values and errors, each in reverse order,
/// as gleam_stdlib documents.
pub fn partition<T, E>(results: Vec<Result<T, E>>) -> (Vec<T>, Vec<E>) {
    let mut oks = Vec::new();
    let mut errors = Vec::new();
    for result in results.into_iter().rev() {
        match result {
            Ok(value) => oks.push(value),
            Err(error) => errors.push(error),
        }
    }
    (oks, errors)
}

#[cfg(test)]
mod partition_tests {
    use super::*;

    #[test]
    fn partition_reverses_both_lists() {
        let results: Vec<Result<i64, &str>> = vec![Ok(1), Err("a"), Err("b"), Ok(2)];
        assert_eq!(partition(results), (vec![2, 1], vec!["b", "a"]));
    }
}
