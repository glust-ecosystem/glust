//! Rust implementation of `gleam/result`.

pub fn map<T, U>(
    result: Result<T, Box<dyn std::any::Any>>,
    fun: impl Fn(T) -> U,
) -> Result<U, Box<dyn std::any::Any>> {
    result.map(fun)
}

pub fn map_error<T, E, F>(result: Result<T, E>, fun: impl Fn(E) -> F) -> Result<T, F> {
    result.map_err(fun)
}

pub fn then<T, U>(
    result: Result<T, Box<dyn std::any::Any>>,
    fun: impl Fn(T) -> Result<U, Box<dyn std::any::Any>>,
) -> Result<U, Box<dyn std::any::Any>> {
    result.and_then(fun)
}

pub fn unwrap<T: Default>(result: Result<T, Box<dyn std::any::Any>>, default: T) -> T {
    result.unwrap_or(default)
}

pub fn unwrap_or<T>(result: Result<T, Box<dyn std::any::Any>>, default: T) -> T {
    result.unwrap_or(default)
}

pub fn or<T>(
    first: Result<T, Box<dyn std::any::Any>>,
    second: Result<T, Box<dyn std::any::Any>>,
) -> Result<T, Box<dyn std::any::Any>> {
    first.or(second)
}

pub fn and<T, U>(
    first: Result<T, Box<dyn std::any::Any>>,
    second: Result<U, Box<dyn std::any::Any>>,
) -> Result<U, Box<dyn std::any::Any>> {
    first.and(second)
}

pub fn is_ok<T>(result: Result<T, Box<dyn std::any::Any>>) -> bool {
    result.is_ok()
}

pub fn is_error<T>(result: Result<T, Box<dyn std::any::Any>>) -> bool {
    result.is_err()
}

pub fn replace<T, U>(
    result: Result<T, Box<dyn std::any::Any>>,
    value: U,
) -> Result<U, Box<dyn std::any::Any>> {
    result.map(|_| value)
}

pub fn map2<A, B, C>(
    first: Result<A, Box<dyn std::any::Any>>,
    second: Result<B, Box<dyn std::any::Any>>,
    fun: impl Fn(A, B) -> C,
) -> Result<C, Box<dyn std::any::Any>> {
    first.and_then(|a| second.map(|b| fun(a, b)))
}
