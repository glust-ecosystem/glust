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

// Added in patch 0033: the rest of Gleam's `gleam/option`.

/// `Some` of every value when all are `Some`, otherwise `None`.
pub fn all<T>(list: Vec<Option<T>>) -> Option<Vec<T>> {
    list.into_iter().collect()
}

pub fn values<T>(options: Vec<Option<T>>) -> Vec<T> {
    options.into_iter().flatten().collect()
}

pub fn to_result<T, E>(option: Option<T>, e: E) -> Result<T, E> {
    option.ok_or(e)
}

pub fn lazy_unwrap<T>(option: Option<T>, default: impl Fn() -> T) -> T {
    option.unwrap_or_else(default)
}

pub fn lazy_or<T>(first: Option<T>, second: impl Fn() -> Option<T>) -> Option<T> {
    first.or_else(second)
}

#[cfg(test)]
mod added_tests {
    use super::*;

    #[test]
    fn collections_and_laziness() {
        assert_eq!(all(vec![Some(1), Some(2)]), Some(vec![1, 2]));
        assert_eq!(all(vec![Some(1), None]), None);
        assert_eq!(values(vec![Some(1), None, Some(3)]), vec![1, 3]);
        assert_eq!(to_result(Some(1), "no"), Ok(1));
        assert_eq!(to_result(None::<i64>, "no"), Err("no"));
        assert_eq!(lazy_unwrap(None, || 7), 7);
        assert_eq!(lazy_or(None, || Some(2)), Some(2));
        assert_eq!(lazy_or(Some(1), || Some(2)), Some(1));
    }
}
