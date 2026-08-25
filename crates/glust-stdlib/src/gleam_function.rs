//! Rust implementation of `gleam/function`.

pub fn identity<T>(x: T) -> T {
    x
}

pub fn compose<A, B, C>(fun1: impl Fn(A) -> B, fun2: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |a| fun2(fun1(a))
}

pub fn constant<A: Clone, B>(value: A) -> impl Fn(B) -> A {
    move |_| value.clone()
}

pub fn flip<A, B, C>(fun: impl Fn(A, B) -> C) -> impl Fn(B, A) -> C {
    move |b, a| fun(a, b)
}

pub fn negate<A>(predicate: impl Fn(A) -> bool) -> impl Fn(A) -> bool {
    move |a| !predicate(a)
}

pub fn tap<A: Clone, B>(value: A, side: impl Fn(A) -> B) -> A {
    let _ = side(value.clone());
    value
}

pub fn apply<A, B>(value: A, fun: impl Fn(A) -> B) -> B {
    fun(value)
}

pub fn once<A, B>(fun: impl Fn(A) -> B) -> impl Fn(A) -> B {
    move |a| fun(a)
}
