//! Rust implementation of `gleam/pair`.

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pair<A, B> {
    pub first: A,
    pub second: B,
}

pub fn new<A, B>(first: A, second: B) -> Pair<A, B> {
    Pair { first, second }
}

pub fn first<A, B>(pair: Pair<A, B>) -> A {
    pair.first
}

pub fn second<A, B>(pair: Pair<A, B>) -> B {
    pair.second
}

pub fn swap<A, B>(pair: Pair<A, B>) -> Pair<B, A> {
    Pair {
        first: pair.second,
        second: pair.first,
    }
}

pub fn map_first<A, B, C>(pair: Pair<A, B>, fun: impl Fn(A) -> C) -> Pair<C, B> {
    Pair {
        first: fun(pair.first),
        second: pair.second,
    }
}

pub fn map_second<A, B, C>(pair: Pair<A, B>, fun: impl Fn(B) -> C) -> Pair<A, C> {
    Pair {
        first: pair.first,
        second: fun(pair.second),
    }
}

pub fn map_both<A, B, C, D>(
    pair: Pair<A, B>,
    fun: impl Fn(A) -> C,
    other: impl Fn(B) -> D,
) -> Pair<C, D> {
    Pair {
        first: fun(pair.first),
        second: other(pair.second),
    }
}

pub fn fold<A, B, C>(pair: Pair<A, B>, with: impl Fn(A, B) -> C) -> C {
    with(pair.first, pair.second)
}

pub fn from<A, B>(a: A, b: B) -> Pair<A, B> {
    Pair {
        first: a,
        second: b,
    }
}

pub fn inspect<A: std::fmt::Debug, B: std::fmt::Debug>(
    pair: Pair<A, B>,
    _label: String,
) -> Pair<A, B> {
    eprintln!("{:?}", pair);
    pair
}
