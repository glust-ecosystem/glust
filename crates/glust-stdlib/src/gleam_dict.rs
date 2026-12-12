//! Rust implementation of `gleam/dict`.
//!
//! Uses `Vec<(K, V)>` to maintain insertion order and match Gleam's semantics.

pub type Dict<K, V> = Vec<(K, V)>;

pub fn new<K, V>() -> Vec<(K, V)> {
    Vec::new()
}

pub fn insert<K: PartialEq, V>(mut dict: Vec<(K, V)>, key: K, value: V) -> Vec<(K, V)> {
    if let Some(pos) = dict.iter().position(|(k, _)| *k == key) {
        dict[pos].1 = value;
    } else {
        dict.push((key, value));
    }
    dict
}

pub fn get<K: PartialEq, V: Clone>(dict: Vec<(K, V)>, key: K) -> Result<V, ()> {
    dict.into_iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
        .ok_or(())
}

pub fn keys<K: Clone, V>(dict: Vec<(K, V)>) -> Vec<K> {
    dict.into_iter().map(|(k, _)| k).collect()
}

pub fn values<K, V: Clone>(dict: Vec<(K, V)>) -> Vec<V> {
    dict.into_iter().map(|(_, v)| v).collect()
}

pub fn size<K, V>(dict: Vec<(K, V)>) -> i64 {
    dict.len() as i64
}

pub fn to_list<K, V>(dict: Vec<(K, V)>) -> Vec<(K, V)> {
    dict
}

pub fn from_list<K: PartialEq, V>(list: Vec<(K, V)>) -> Vec<(K, V)> {
    let mut dict = Vec::new();
    for (k, v) in list {
        dict = insert(dict, k, v);
    }
    dict
}

pub fn has_key<K: PartialEq, V>(dict: Vec<(K, V)>, key: K) -> bool {
    dict.iter().any(|(k, _)| *k == key)
}

pub fn delete<K: PartialEq, V>(mut dict: Vec<(K, V)>, key: K) -> Vec<(K, V)> {
    dict.retain(|(k, _)| *k != key);
    dict
}

pub fn merge<K: PartialEq, V>(mut base: Vec<(K, V)>, override_dict: Vec<(K, V)>) -> Vec<(K, V)> {
    for (k, v) in override_dict {
        if let Some(pos) = base.iter().position(|(bk, _)| *bk == k) {
            base[pos].1 = v;
        } else {
            base.push((k, v));
        }
    }
    base
}

pub fn fold<K, V, T>(dict: Vec<(K, V)>, initial: T, fun: impl Fn(T, K, V) -> T) -> T {
    dict.into_iter().fold(initial, |acc, (k, v)| fun(acc, k, v))
}

pub fn map_values<K: Clone, V, U>(dict: Vec<(K, V)>, fun: impl Fn(K, V) -> U) -> Vec<(K, U)> {
    dict.into_iter()
        .map(|(k, v)| {
            let u = fun(k.clone(), v);
            (k, u)
        })
        .collect()
}

pub fn filter<K: Clone, V: Clone>(dict: Vec<(K, V)>, fun: impl Fn(K, V) -> bool) -> Vec<(K, V)> {
    dict.into_iter()
        .filter(|(k, v)| fun(k.clone(), v.clone()))
        .collect()
}

pub fn take<K: PartialEq, V>(mut dict: Vec<(K, V)>, keys: Vec<K>) -> Vec<(K, V)> {
    dict.retain(|(k, _)| keys.contains(k));
    dict
}

pub fn drop<K: PartialEq, V>(mut dict: Vec<(K, V)>, keys: Vec<K>) -> Vec<(K, V)> {
    dict.retain(|(k, _)| !keys.contains(k));
    dict
}

pub fn flip<K: PartialEq + Clone, V: PartialEq + Clone>(dict: Vec<(K, V)>) -> Vec<(V, K)> {
    // Two keys can share a value; the flipped dict keeps that key once.
    from_list(dict.into_iter().map(|(k, v)| (v, k)).collect())
}

pub fn any<K, V>(dict: Vec<(K, V)>, predicate: impl Fn(K, V) -> bool) -> bool {
    dict.into_iter().any(|(k, v)| predicate(k, v))
}

pub fn all<K, V>(dict: Vec<(K, V)>, predicate: impl Fn(K, V) -> bool) -> bool {
    dict.into_iter().all(|(k, v)| predicate(k, v))
}

pub fn singleton<K, V>(key: K, value: V) -> Vec<(K, V)> {
    vec![(key, value)]
}

pub fn update<K: PartialEq, V>(
    mut dict: Vec<(K, V)>,
    key: K,
    with: impl Fn(Result<V, ()>) -> V,
) -> Vec<(K, V)> {
    match dict.iter().position(|(k, _)| *k == key) {
        Some(pos) => {
            let (k, v) = dict.remove(pos);
            let new = with(Ok(v));
            dict.insert(pos, (k, new));
        }
        None => {
            let new = with(Err(()));
            dict.push((key, new));
        }
    }
    dict
}

pub fn combine<K: PartialEq, V>(
    mut dict: Vec<(K, V)>,
    other: Vec<(K, V)>,
    with: impl Fn(V, V) -> V,
) -> Vec<(K, V)> {
    for (k, v) in other {
        match dict.iter().position(|(dk, _)| *dk == k) {
            Some(pos) => {
                let (dk, dv) = dict.remove(pos);
                dict.insert(pos, (dk, with(dv, v)));
            }
            None => dict.push((k, v)),
        }
    }
    dict
}

/// Gleam's `dict.upsert`: the function gets `Some(value)` when the key is
/// there and `None` when it is not.
pub fn upsert<K: PartialEq, V>(
    mut dict: Vec<(K, V)>,
    key: K,
    fun: impl Fn(Option<V>) -> V,
) -> Vec<(K, V)> {
    match dict.iter().position(|(k, _)| *k == key) {
        Some(pos) => {
            let (k, v) = dict.remove(pos);
            dict.insert(pos, (k, fun(Some(v))));
        }
        None => {
            let new = fun(None);
            dict.push((key, new));
        }
    }
    dict
}

pub fn is_empty<K, V>(dict: Vec<(K, V)>) -> bool {
    dict.is_empty()
}

pub fn each<K, V, A>(dict: Vec<(K, V)>, fun: impl Fn(K, V) -> A) {
    for (k, v) in dict {
        fun(k, v);
    }
}

#[cfg(test)]
mod added_tests {
    use super::*;

    #[test]
    fn functions_added_in_patch_0060() {
        let d = upsert(vec![("a", 1)], "a", |c| c.map_or(1, |n| n + 1));
        let d = upsert(d, "b", |c| c.map_or(1, |n| n + 1));
        assert_eq!(d, vec![("a", 2), ("b", 1)]);
        assert!(is_empty::<i64, i64>(vec![]));
        each(d, |_, _| ());
    }
}

#[cfg(test)]
mod flip_tests {
    use super::*;

    #[test]
    fn flip_keeps_each_new_key_once() {
        let flipped = flip(vec![("a", 1), ("b", 1), ("c", 2)]);
        assert_eq!(size(flipped.clone()), 2);
        assert_eq!(get(flipped, 1), Ok("b"));
    }
}
