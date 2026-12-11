//! Rust implementation of `gleam/pair`. As in Gleam, a pair is a 2-tuple
//! (`#(a, b)` is `(A, B)`), not a struct of its own.

pub fn new<A, B>(first: A, second: B) -> (A, B) {
    (first, second)
}

pub fn first<A, B>(pair: (A, B)) -> A {
    pair.0
}

pub fn second<A, B>(pair: (A, B)) -> B {
    pair.1
}

pub fn swap<A, B>(pair: (A, B)) -> (B, A) {
    (pair.1, pair.0)
}

pub fn map_first<A, B, C>(pair: (A, B), fun: impl Fn(A) -> C) -> (C, B) {
    (fun(pair.0), pair.1)
}

pub fn map_second<A, B, C>(pair: (A, B), fun: impl Fn(B) -> C) -> (A, C) {
    (pair.0, fun(pair.1))
}

/// Glust-only.
pub fn map_both<A, B, C, D>(pair: (A, B), fun: impl Fn(A) -> C, other: impl Fn(B) -> D) -> (C, D) {
    (fun(pair.0), other(pair.1))
}

/// Glust-only.
pub fn fold<A, B, C>(pair: (A, B), with: impl Fn(A, B) -> C) -> C {
    with(pair.0, pair.1)
}

/// Glust-only.
pub fn from<A, B>(a: A, b: B) -> (A, B) {
    (a, b)
}

/// Glust-only.
pub fn inspect<A: std::fmt::Debug, B: std::fmt::Debug>(pair: (A, B), _label: String) -> (A, B) {
    eprintln!("{:?}", pair);
    pair
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_are_tuples() {
        assert_eq!(swap((1, "a")), ("a", 1));
        assert_eq!(map_first((1, "a"), |x| x + 1), (2, "a"));
        assert_eq!(map_second((1, 2), |x| x * 10), (1, 20));
        assert_eq!(first(new(3, 4)), 3);
        assert_eq!(second((3, 4)), 4);
    }
}
