//! Rust implementation of `gleam/set`.
//!
//! Uses `Vec<K>` internally for simplicity.

pub type Set<K> = Vec<K>;

pub fn new<K>() -> Vec<K> {
    Vec::new()
}

pub fn insert<K: PartialEq>(mut set: Vec<K>, member: K) -> Vec<K> {
    if !set.contains(&member) {
        set.push(member);
    }
    set
}

pub fn contains<K: PartialEq>(set: Vec<K>, member: K) -> bool {
    set.contains(&member)
}

pub fn delete<K: PartialEq>(mut set: Vec<K>, member: K) -> Vec<K> {
    set.retain(|e| *e != member);
    set
}

pub fn to_list<K>(set: Vec<K>) -> Vec<K> {
    set
}

pub fn from_list<K: PartialEq + Clone>(list: Vec<K>) -> Vec<K> {
    let mut set = Vec::new();
    for e in list {
        set = insert(set, e);
    }
    set
}

pub fn size<K>(set: Vec<K>) -> i64 {
    set.len() as i64
}

pub fn fold<K, T>(set: Vec<K>, initial: T, fun: impl Fn(T, K) -> T) -> T {
    set.into_iter().fold(initial, |acc, k| fun(acc, k))
}

pub fn any<K>(set: Vec<K>, predicate: impl Fn(K) -> bool) -> bool {
    set.into_iter().any(predicate)
}

pub fn all<K>(set: Vec<K>, predicate: impl Fn(K) -> bool) -> bool {
    set.into_iter().all(predicate)
}

pub fn map<K: PartialEq + Clone, U: PartialEq + Clone>(
    set: Vec<K>,
    fun: impl Fn(K) -> U,
) -> Vec<U> {
    // Two members can map to the same value; a set keeps it once.
    from_list(set.into_iter().map(fun).collect())
}

pub fn filter<K: PartialEq + Clone>(set: Vec<K>, predicate: impl Fn(K) -> bool) -> Vec<K> {
    set.into_iter().filter(|e| predicate(e.clone())).collect()
}

pub fn take<K: PartialEq + Clone>(set: Vec<K>, members: Vec<K>) -> Vec<K> {
    set.into_iter().filter(|e| members.contains(e)).collect()
}

pub fn drop<K: PartialEq + Clone>(set: Vec<K>, members: Vec<K>) -> Vec<K> {
    set.into_iter().filter(|e| !members.contains(e)).collect()
}

pub fn union<K: PartialEq + Clone>(mut set_a: Vec<K>, set_b: Vec<K>) -> Vec<K> {
    for e in set_b {
        if !set_a.contains(&e) {
            set_a.push(e);
        }
    }
    set_a
}

pub fn intersection<K: PartialEq + Clone>(set_a: Vec<K>, set_b: Vec<K>) -> Vec<K> {
    set_a.into_iter().filter(|e| set_b.contains(e)).collect()
}

pub fn difference<K: PartialEq + Clone>(set_a: Vec<K>, set_b: Vec<K>) -> Vec<K> {
    set_a.into_iter().filter(|e| !set_b.contains(e)).collect()
}

pub fn is_subset<K: PartialEq>(set_a: Vec<K>, set_b: Vec<K>) -> bool {
    set_a.iter().all(|e| set_b.contains(e))
}

pub fn is_disjoint<K: PartialEq>(set_a: Vec<K>, set_b: Vec<K>) -> bool {
    !set_a.iter().any(|e| set_b.contains(e))
}

pub fn symmetric_difference<K: PartialEq + Clone>(set_a: Vec<K>, set_b: Vec<K>) -> Vec<K> {
    let in_a_not_b: Vec<K> = set_a
        .iter()
        .filter(|e| !set_b.contains(e))
        .cloned()
        .collect();
    let in_b_not_a: Vec<K> = set_b.into_iter().filter(|e| !set_a.contains(e)).collect();
    in_a_not_b.into_iter().chain(in_b_not_a).collect()
}

pub fn is_empty<K>(set: Vec<K>) -> bool {
    set.is_empty()
}

pub fn each<K, T>(set: Vec<K>, fun: impl Fn(K) -> T) {
    for member in set {
        let _ = fun(member);
    }
}

#[cfg(test)]
mod empty_and_each_tests {
    use super::*;

    #[test]
    fn empty_and_each() {
        assert!(is_empty(Vec::<i64>::new()));
        assert!(!is_empty(vec![1]));
        let seen = std::cell::RefCell::new(Vec::new());
        each(vec![1, 2], |x| seen.borrow_mut().push(x));
        assert_eq!(seen.into_inner(), vec![1, 2]);
    }
}

#[cfg(test)]
mod map_tests {
    use super::*;

    #[test]
    fn map_keeps_each_value_once() {
        let mapped = map(vec![3, 1, 2], |x| x % 2);
        assert_eq!(size(mapped.clone()), 2);
        assert!(contains(mapped.clone(), 0) && contains(mapped, 1));
    }
}
