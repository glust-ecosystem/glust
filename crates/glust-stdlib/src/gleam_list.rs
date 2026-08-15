//! Rust implementation of `gleam/list`.

pub fn map<T, U>(list: Vec<T>, fun: impl Fn(T) -> U) -> Vec<U> {
    list.into_iter().map(fun).collect()
}

pub fn filter<T: Clone>(list: Vec<T>, fun: impl Fn(T) -> bool) -> Vec<T> {
    list.into_iter().filter(|item| fun(item.clone())).collect()
}

pub fn append<T>(xs: Vec<T>, ys: Vec<T>) -> Vec<T> {
    let mut out = xs;
    out.extend(ys);
    out
}

pub fn length<T>(list: Vec<T>) -> i64 {
    list.len() as i64
}

pub fn reverse<T>(list: Vec<T>) -> Vec<T> {
    list.into_iter().rev().collect()
}

pub fn contains<T: PartialEq>(list: Vec<T>, value: T) -> bool {
    list.contains(&value)
}

pub fn first<T>(list: Vec<T>) -> Result<T, ()> {
    list.into_iter().next().ok_or(())
}

pub fn fold<T, U>(list: Vec<T>, initial: U, fun: impl Fn(U, T) -> U) -> U {
    list.into_iter().fold(initial, fun)
}

pub fn each<T, U>(list: Vec<T>, fun: impl Fn(T) -> U) {
    for item in list {
        let _ = fun(item);
    }
}

pub fn find<T: Clone>(list: Vec<T>, fun: impl Fn(T) -> bool) -> Result<T, ()> {
    list.into_iter().find(|item| fun(item.clone())).ok_or(())
}

pub fn drop<T>(list: Vec<T>, n: i64) -> Vec<T> {
    list.into_iter().skip(n.max(0) as usize).collect()
}

pub fn take<T>(list: Vec<T>, n: i64) -> Vec<T> {
    list.into_iter().take(n.max(0) as usize).collect()
}

pub fn index<T>(list: Vec<T>, i: i64) -> Result<T, ()> {
    if i < 0 {
        return Err(());
    }
    list.into_iter().nth(i as usize).ok_or(())
}
