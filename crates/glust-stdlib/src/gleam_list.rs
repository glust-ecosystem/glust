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

/// Stable merge sort (Rust's `sort_by` is stable), as Gleam's `list.sort` is.
pub fn sort<T: Clone>(
    mut list: Vec<T>,
    compare: impl Fn(T, T) -> crate::gleam_order::Order,
) -> Vec<T> {
    list.sort_by(|a, b| match compare(a.clone(), b.clone()) {
        crate::gleam_order::Order::Lt => std::cmp::Ordering::Less,
        crate::gleam_order::Order::Eq => std::cmp::Ordering::Equal,
        crate::gleam_order::Order::Gt => std::cmp::Ordering::Greater,
    });
    list
}

pub fn any<T>(list: Vec<T>, predicate: impl Fn(T) -> bool) -> bool {
    list.into_iter().any(predicate)
}

pub fn all<T>(list: Vec<T>, predicate: impl Fn(T) -> bool) -> bool {
    list.into_iter().all(predicate)
}

pub fn flat_map<T, U>(list: Vec<T>, fun: impl Fn(T) -> Vec<U>) -> Vec<U> {
    list.into_iter().flat_map(fun).collect()
}

pub fn flatten<T>(lists: Vec<Vec<T>>) -> Vec<T> {
    lists.into_iter().flatten().collect()
}

pub fn filter_map<T, U, E>(list: Vec<T>, fun: impl Fn(T) -> Result<U, E>) -> Vec<U> {
    list.into_iter().filter_map(|x| fun(x).ok()).collect()
}

// Added in patch 0033: the rest of Gleam's `gleam/list` that Glust can
// express. Argument order follows the Gleam declarations; labels only
// matter to the Gleam typer.

pub fn new<T>() -> Vec<T> {
    Vec::new()
}

pub fn wrap<T>(item: T) -> Vec<T> {
    vec![item]
}

pub fn is_empty<T>(list: Vec<T>) -> bool {
    list.is_empty()
}

pub fn count<T>(list: Vec<T>, predicate: impl Fn(T) -> bool) -> i64 {
    list.into_iter().map(predicate).filter(|holds| *holds).count() as i64
}

pub fn rest<T>(list: Vec<T>) -> Result<Vec<T>, ()> {
    if list.is_empty() {
        Err(())
    } else {
        Ok(list.into_iter().skip(1).collect())
    }
}

pub fn last<T>(list: Vec<T>) -> Result<T, ()> {
    list.into_iter().last().ok_or(())
}

pub fn prepend<T>(list: Vec<T>, item: T) -> Vec<T> {
    let mut out = Vec::with_capacity(list.len() + 1);
    out.push(item);
    out.extend(list);
    out
}

pub fn index_map<T, U>(list: Vec<T>, fun: impl Fn(T, i64) -> U) -> Vec<U> {
    list.into_iter()
        .enumerate()
        .map(|(i, x)| fun(x, i as i64))
        .collect()
}

/// Stops at the end of the shorter list, as Gleam's does.
pub fn map2<A, B, C>(list1: Vec<A>, list2: Vec<B>, fun: impl Fn(A, B) -> C) -> Vec<C> {
    list1
        .into_iter()
        .zip(list2)
        .map(|(a, b)| fun(a, b))
        .collect()
}

/// Stops at the first error.
pub fn try_map<T, U, E>(list: Vec<T>, fun: impl Fn(T) -> Result<U, E>) -> Result<Vec<U>, E> {
    list.into_iter().map(fun).collect()
}

pub fn fold_right<T, U>(list: Vec<T>, initial: U, fun: impl Fn(U, T) -> U) -> U {
    list.into_iter().rev().fold(initial, fun)
}

pub fn index_fold<T, U>(list: Vec<T>, initial: U, fun: impl Fn(U, T, i64) -> U) -> U {
    list.into_iter()
        .enumerate()
        .fold(initial, |acc, (i, x)| fun(acc, x, i as i64))
}

/// Stops at the first error.
pub fn try_fold<T, U, E>(
    list: Vec<T>,
    initial: U,
    fun: impl Fn(U, T) -> Result<U, E>,
) -> Result<U, E> {
    let mut acc = initial;
    for x in list {
        acc = fun(acc, x)?;
    }
    Ok(acc)
}

pub fn reduce<T>(list: Vec<T>, fun: impl Fn(T, T) -> T) -> Result<T, ()> {
    list.into_iter().reduce(fun).ok_or(())
}

/// Every intermediate result of a fold, without the initial value:
/// `scan([1, 2, 3], 100, int.add)` is `[101, 103, 106]`.
pub fn scan<T, U: Clone>(list: Vec<T>, initial: U, fun: impl Fn(U, T) -> U) -> Vec<U> {
    let mut acc = initial;
    let mut out = Vec::with_capacity(list.len());
    for x in list {
        acc = fun(acc, x);
        out.push(acc.clone());
    }
    out
}

pub fn find_map<T, U, E>(list: Vec<T>, fun: impl Fn(T) -> Result<U, E>) -> Result<U, ()> {
    list.into_iter().find_map(|x| fun(x).ok()).ok_or(())
}

/// Stops at the end of the shorter list, as Gleam's does.
pub fn zip<A, B>(list: Vec<A>, other: Vec<B>) -> Vec<(A, B)> {
    list.into_iter().zip(other).collect()
}

pub fn unzip<A, B>(input: Vec<(A, B)>) -> (Vec<A>, Vec<B>) {
    input.into_iter().unzip()
}

pub fn intersperse<T: Clone>(list: Vec<T>, elem: T) -> Vec<T> {
    let mut out = Vec::with_capacity(list.len() * 2);
    for (i, x) in list.into_iter().enumerate() {
        if i > 0 {
            out.push(elem.clone());
        }
        out.push(x);
    }
    out
}

/// Keeps the first of equal elements, in order. Quadratic: Glust's generic
/// values have `PartialEq` but not `Hash`.
pub fn unique<T: PartialEq>(list: Vec<T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for x in list {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

pub fn repeat<T: Clone>(a: T, times: i64) -> Vec<T> {
    vec![a; times.max(0) as usize]
}

/// Both ends included; counts down when `start > stop`.
pub fn range(start: i64, stop: i64) -> Vec<i64> {
    if start <= stop {
        (start..=stop).collect()
    } else {
        (stop..=start).rev().collect()
    }
}

pub fn split<T>(list: Vec<T>, index: i64) -> (Vec<T>, Vec<T>) {
    let mut first = list;
    let at = (index.max(0) as usize).min(first.len());
    let second = first.split_off(at);
    (first, second)
}

pub fn split_while<T: Clone>(list: Vec<T>, predicate: impl Fn(T) -> bool) -> (Vec<T>, Vec<T>) {
    let at = list
        .iter()
        .position(|x| !predicate(x.clone()))
        .unwrap_or(list.len());
    split(list, at as i64)
}

/// `#(trues, falses)`, each in the original order.
pub fn partition<T: Clone>(list: Vec<T>, categorise: impl Fn(T) -> bool) -> (Vec<T>, Vec<T>) {
    list.into_iter().partition(|x| categorise(x.clone()))
}

pub fn drop_while<T: Clone>(list: Vec<T>, predicate: impl Fn(T) -> bool) -> Vec<T> {
    split_while(list, predicate).1
}

pub fn take_while<T: Clone>(list: Vec<T>, predicate: impl Fn(T) -> bool) -> Vec<T> {
    split_while(list, predicate).0
}

/// Runs of consecutive elements for which `f` gives the same key.
pub fn chunk<T: Clone, K: PartialEq>(list: Vec<T>, f: impl Fn(T) -> K) -> Vec<Vec<T>> {
    let mut out: Vec<Vec<T>> = Vec::new();
    let mut current_key: Option<K> = None;
    for x in list {
        let key = f(x.clone());
        match (&current_key, out.last_mut()) {
            (Some(k), Some(run)) if *k == key => run.push(x),
            _ => {
                out.push(vec![x]);
                current_key = Some(key);
            }
        }
    }
    out
}

/// Chunks of `count` elements; the last may be shorter. A count below 1 is
/// taken as 1 (Glust's choice: the result must still be finite).
pub fn sized_chunk<T: Clone>(list: Vec<T>, count: i64) -> Vec<Vec<T>> {
    let size = count.max(1) as usize;
    list.chunks(size).map(|c| c.to_vec()).collect()
}

pub fn window_by_2<T: Clone>(list: Vec<T>) -> Vec<(T, T)> {
    list.windows(2).map(|w| (w[0].clone(), w[1].clone())).collect()
}

/// The largest element; the first of equal largest ones.
pub fn max<T: Clone>(list: Vec<T>, compare: impl Fn(T, T) -> crate::gleam_order::Order) -> Result<T, ()> {
    let mut items = list.into_iter();
    let first = items.next().ok_or(())?;
    Ok(items.fold(first, |best, x| {
        match compare(best.clone(), x.clone()) {
            crate::gleam_order::Order::Lt => x,
            _ => best,
        }
    }))
}

pub fn key_find<K: PartialEq, V>(keyword_list: Vec<(K, V)>, desired_key: K) -> Result<V, ()> {
    keyword_list
        .into_iter()
        .find(|(k, _)| *k == desired_key)
        .map(|(_, v)| v)
        .ok_or(())
}

pub fn key_filter<K: PartialEq, V>(keyword_list: Vec<(K, V)>, desired_key: K) -> Vec<V> {
    keyword_list
        .into_iter()
        .filter(|(k, _)| *k == desired_key)
        .map(|(_, v)| v)
        .collect()
}

/// Replaces the value of the first pair with `key`, or adds the pair at the
/// end.
pub fn key_set<K: PartialEq, V>(list: Vec<(K, V)>, key: K, value: V) -> Vec<(K, V)> {
    let mut out = list;
    match out.iter_mut().find(|(k, _)| *k == key) {
        Some(pair) => pair.1 = value,
        None => out.push((key, value)),
    }
    out
}

#[cfg(test)]
mod added_tests {
    use super::*;
    use crate::gleam_order::Order;

    fn cmp(a: i64, b: i64) -> Order {
        crate::gleam_order::compare(a, b)
    }

    #[test]
    fn small_helpers() {
        assert_eq!(new::<i64>(), Vec::<i64>::new());
        assert_eq!(wrap(1), vec![1]);
        assert!(is_empty(Vec::<i64>::new()));
        assert_eq!(count(vec![1, 2, 3, 4], |x| x % 2 == 0), 2);
        assert_eq!(rest(vec![1, 2]), Ok(vec![2]));
        assert_eq!(rest(Vec::<i64>::new()), Err(()));
        assert_eq!(last(vec![1, 2]), Ok(2));
        assert_eq!(prepend(vec![2, 3], 1), vec![1, 2, 3]);
    }

    #[test]
    fn mapping_and_folding() {
        assert_eq!(index_map(vec!["a", "b"], |x, i| format!("{i}{x}")), vec!["0a", "1b"]);
        assert_eq!(map2(vec![1, 2, 3], vec![10, 20], |a, b| a + b), vec![11, 22]);
        assert_eq!(try_map(vec![1, 2], |x| if x > 0 { Ok(x) } else { Err(x) }), Ok(vec![1, 2]));
        assert_eq!(try_map(vec![1, -2, -3], |x| if x > 0 { Ok(x) } else { Err(x) }), Err(-2));
        assert_eq!(fold_right(vec![1, 2, 3], vec![], |mut acc, x| { acc.push(x); acc }), vec![3, 2, 1]);
        assert_eq!(index_fold(vec![5, 5], 0, |acc, x, i| acc + x * i), 5);
        assert_eq!(try_fold(vec![1, 2], 0, |acc, x| Ok::<i64, ()>(acc + x)), Ok(3));
        assert_eq!(reduce(vec![1, 2, 3], |a, b| a + b), Ok(6));
        assert_eq!(reduce(Vec::<i64>::new(), |a, b| a + b), Err(()));
        assert_eq!(scan(vec![1, 2, 3], 100, |a, b| a + b), vec![101, 103, 106]);
        assert_eq!(find_map(vec![1, 2, 3], |x| if x > 1 { Ok(x * 10) } else { Err(()) }), Ok(20));
    }

    #[test]
    fn shaping() {
        assert_eq!(zip(vec![1, 2, 3], vec!["a", "b"]), vec![(1, "a"), (2, "b")]);
        assert_eq!(unzip(vec![(1, "a"), (2, "b")]), (vec![1, 2], vec!["a", "b"]));
        assert_eq!(intersperse(vec![1, 2, 3], 0), vec![1, 0, 2, 0, 3]);
        assert_eq!(unique(vec![1, 2, 1, 3, 2]), vec![1, 2, 3]);
        assert_eq!(repeat("x", 3), vec!["x", "x", "x"]);
        assert_eq!(repeat("x", -1), Vec::<&str>::new());
        assert_eq!(range(1, 3), vec![1, 2, 3]);
        assert_eq!(range(3, 1), vec![3, 2, 1]);
        assert_eq!(range(0, 0), vec![0]);
        assert_eq!(split(vec![1, 2, 3], 1), (vec![1], vec![2, 3]));
        assert_eq!(split(vec![1, 2], 9), (vec![1, 2], vec![]));
        assert_eq!(split_while(vec![1, 2, 5, 1], |x| x < 3), (vec![1, 2], vec![5, 1]));
        assert_eq!(partition(vec![1, 2, 3, 4], |x| x % 2 == 0), (vec![2, 4], vec![1, 3]));
        assert_eq!(drop_while(vec![1, 2, 5, 1], |x| x < 3), vec![5, 1]);
        assert_eq!(take_while(vec![1, 2, 5, 1], |x| x < 3), vec![1, 2]);
        assert_eq!(chunk(vec![1, 2, 2, 3, 4, 4, 6], |x| x % 2), vec![vec![1], vec![2, 2], vec![3], vec![4, 4, 6]]);
        assert_eq!(sized_chunk(vec![1, 2, 3, 4, 5], 2), vec![vec![1, 2], vec![3, 4], vec![5]]);
        assert_eq!(window_by_2(vec![1, 2, 3]), vec![(1, 2), (2, 3)]);
        assert_eq!(max(vec![3, 9, 2], cmp), Ok(9));
        assert_eq!(max(Vec::<i64>::new(), cmp), Err(()));
    }

    #[test]
    fn keyword_lists() {
        let kw = vec![("a", 1), ("b", 2), ("a", 3)];
        assert_eq!(key_find(kw.clone(), "a"), Ok(1));
        assert_eq!(key_find(kw.clone(), "z"), Err(()));
        assert_eq!(key_filter(kw.clone(), "a"), vec![1, 3]);
        assert_eq!(key_set(kw.clone(), "b", 9), vec![("a", 1), ("b", 9), ("a", 3)]);
        assert_eq!(key_set(vec![("a", 1)], "c", 4), vec![("a", 1), ("c", 4)]);
    }
}

/// Gleam's `list.ContinueOrStop`, for `fold_until`.
#[derive(Debug, Clone, PartialEq)]
pub enum ContinueOrStop<A> {
    Continue(A),
    Stop(A),
}

pub fn fold_until<A, Acc>(
    list: Vec<A>,
    initial: Acc,
    fun: impl Fn(Acc, A) -> ContinueOrStop<Acc>,
) -> Acc {
    let mut acc = initial;
    for item in list {
        match fun(acc, item) {
            ContinueOrStop::Continue(next) => acc = next,
            ContinueOrStop::Stop(last) => return last,
        }
    }
    acc
}

#[cfg(test)]
mod fold_until_tests {
    use super::*;

    #[test]
    fn fold_until_stops_at_stop() {
        let total = fold_until(vec![1, 2, 3, 4], 0, |acc, x| {
            if x > 2 { ContinueOrStop::Stop(acc) } else { ContinueOrStop::Continue(acc + x) }
        });
        assert_eq!(total, 3);
        assert_eq!(fold_until(Vec::<i64>::new(), 7, |a, _| ContinueOrStop::Continue(a)), 7);
    }
}

/// Gleam's `list.transpose`: column `i` holds the `i`-th element of each
/// row that has one, so a shorter row is skipped once it runs out.
pub fn transpose<T: Clone>(list_of_lists: Vec<Vec<T>>) -> Vec<Vec<T>> {
    let width = list_of_lists.iter().map(Vec::len).max().unwrap_or(0);
    (0..width)
        .map(|i| list_of_lists.iter().filter_map(|row| row.get(i).cloned()).collect())
        .collect()
}

#[cfg(test)]
mod transpose_tests {
    use super::*;

    #[test]
    fn transpose_turns_rows_into_columns() {
        assert_eq!(transpose(vec![vec![1, 2], vec![3, 4]]), vec![vec![1, 3], vec![2, 4]]);
        assert_eq!(
            transpose(vec![vec![1, 2, 3], vec![101, 102]]),
            vec![vec![1, 101], vec![2, 102], vec![3]]
        );
        assert_eq!(transpose(vec![vec![1], vec![], vec![2]]), vec![vec![1, 2]]);
        assert_eq!(transpose(Vec::<Vec<i64>>::new()), Vec::<Vec<i64>>::new());
    }
}

/// Gleam's `list.map_fold`: maps and folds in one pass.
pub fn map_fold<T, A, U>(list: Vec<T>, initial: A, fun: impl Fn(A, T) -> (A, U)) -> (A, Vec<U>) {
    let mut acc = initial;
    let mut mapped = Vec::with_capacity(list.len());
    for item in list {
        let (next, value) = fun(acc, item);
        acc = next;
        mapped.push(value);
    }
    (acc, mapped)
}

/// Gleam's `list.window`: every run of `n` neighbours; empty when `n <= 0`.
pub fn window<T: Clone>(list: Vec<T>, n: i64) -> Vec<Vec<T>> {
    if n <= 0 {
        return Vec::new();
    }
    list.windows(n as usize).map(|w| w.to_vec()).collect()
}

/// Gleam's `list.combination_pairs`: each pair once, in list order.
pub fn combination_pairs<T: Clone>(items: Vec<T>) -> Vec<(T, T)> {
    let mut pairs = Vec::new();
    for (i, first) in items.iter().enumerate() {
        for second in &items[i + 1..] {
            pairs.push((first.clone(), second.clone()));
        }
    }
    pairs
}

/// Gleam's `list.key_pop`: the first value for `key` and the list without it.
pub fn key_pop<K: PartialEq, V>(list: Vec<(K, V)>, key: K) -> Result<(V, Vec<(K, V)>), ()> {
    let mut list = list;
    match list.iter().position(|(k, _)| *k == key) {
        Some(index) => {
            let (_, value) = list.remove(index);
            Ok((value, list))
        }
        None => Err(()),
    }
}

/// Gleam's `list.min`: on a tie the earlier item stays, as in `max`.
pub fn min<T: Clone>(list: Vec<T>, compare: impl Fn(T, T) -> crate::gleam_order::Order) -> Result<T, ()> {
    let mut items = list.into_iter();
    let first = items.next().ok_or(())?;
    Ok(items.fold(first, |best, x| {
        match compare(best.clone(), x.clone()) {
            crate::gleam_order::Order::Gt => x,
            _ => best,
        }
    }))
}

/// Gleam's `list.pop`: the first item that matches and the others, in order.
pub fn pop<T: Clone>(list: Vec<T>, is_desired: impl Fn(T) -> bool) -> Result<(T, Vec<T>), ()> {
    let mut list = list;
    match list.iter().position(|x| is_desired(x.clone())) {
        Some(index) => {
            let found = list.remove(index);
            Ok((found, list))
        }
        None => Err(()),
    }
}

/// Gleam's `list.pop_map`: like `pop`, keeping the callback's `Ok` value.
pub fn pop_map<T: Clone, U, E>(
    list: Vec<T>,
    is_desired: impl Fn(T) -> Result<U, E>,
) -> Result<(U, Vec<T>), ()> {
    let mut list = list;
    for index in 0..list.len() {
        if let Ok(value) = is_desired(list[index].clone()) {
            list.remove(index);
            return Ok((value, list));
        }
    }
    Err(())
}

/// Gleam's `list.permutations`: each item in turn, followed by every
/// permutation of the others. Equal items give repeated permutations.
pub fn permutations<T: Clone>(list: Vec<T>) -> Vec<Vec<T>> {
    if list.is_empty() {
        return vec![vec![]];
    }
    let mut out = Vec::new();
    for (i, item) in list.iter().enumerate() {
        let others: Vec<T> = list
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, x)| x.clone())
            .collect();
        for mut rest in permutations(others) {
            rest.insert(0, item.clone());
            out.push(rest);
        }
    }
    out
}

/// Gleam's `list.combinations`: the combinations that use the first item
/// come first. `n` of 0 gives one empty combination; a negative `n` none.
pub fn combinations<T: Clone>(items: Vec<T>, n: i64) -> Vec<Vec<T>> {
    if n == 0 {
        return vec![vec![]];
    }
    match items.split_first() {
        None => vec![],
        Some((first, rest)) => {
            let mut out: Vec<Vec<T>> = combinations(rest.to_vec(), n - 1)
                .into_iter()
                .map(|mut c| {
                    c.insert(0, first.clone());
                    c
                })
                .collect();
            out.extend(combinations(rest.to_vec(), n));
            out
        }
    }
}

/// Gleam's `list.group`: each key's items, the latest first (Gleam prepends).
pub fn group<V: Clone, K: PartialEq>(list: Vec<V>, key: impl Fn(V) -> K) -> crate::gleam_dict::Dict<K, Vec<V>> {
    let mut groups: crate::gleam_dict::Dict<K, Vec<V>> = Vec::new();
    for item in list {
        let k = key(item.clone());
        match groups.iter_mut().find(|(existing, _)| *existing == k) {
            Some((_, items)) => items.insert(0, item),
            None => groups.push((k, vec![item])),
        }
    }
    groups
}

/// Gleam's `list.interleave`: the transpose, flattened.
pub fn interleave<T: Clone>(list: Vec<Vec<T>>) -> Vec<T> {
    transpose(list).into_iter().flatten().collect()
}

/// Gleam's `list.strict_zip`: `Error(Nil)` when the lengths differ.
pub fn strict_zip<A, B>(list: Vec<A>, other: Vec<B>) -> Result<Vec<(A, B)>, ()> {
    if list.len() != other.len() {
        return Err(());
    }
    Ok(list.into_iter().zip(other).collect())
}

/// Gleam's `list.try_each`: stops at the first error.
pub fn try_each<T, U, E>(list: Vec<T>, fun: impl Fn(T) -> Result<U, E>) -> Result<(), E> {
    for item in list {
        fun(item)?;
    }
    Ok(())
}

#[cfg(test)]
mod everyday_list_tests {
    use super::*;

    #[test]
    fn everyday_list_helpers() {
        assert_eq!(map_fold(vec![1, 2, 3], 0, |acc, x| (acc + x, x * 2)), (6, vec![2, 4, 6]));
        assert_eq!(window(vec![1, 2, 3, 4], 3), vec![vec![1, 2, 3], vec![2, 3, 4]]);
        assert_eq!(window(vec![1, 2], 3), Vec::<Vec<i64>>::new());
        assert_eq!(window(vec![1, 2], 0), Vec::<Vec<i64>>::new());
        assert_eq!(combination_pairs(vec![1, 2, 3]), vec![(1, 2), (1, 3), (2, 3)]);
        assert_eq!(key_pop(vec![("a", 1), ("b", 2)], "b"), Ok((2, vec![("a", 1)])));
        assert_eq!(key_pop(vec![("a", 1)], "z"), Err(()));
        assert_eq!(interleave(vec![vec![1, 2], vec![10, 20, 30]]), vec![1, 10, 2, 20, 30]);
        assert_eq!(strict_zip(vec![1, 2], vec!["x"]), Err(()));
        assert_eq!(try_each(vec![1, 2, 3], |x| if x < 3 { Ok(()) } else { Err(x) }), Err(3));
    }
}

#[cfg(test)]
mod pick_and_arrange_tests {
    use super::*;
    use crate::gleam_order::Order;

    fn cmp(a: i64, b: i64) -> Order {
        if a < b { Order::Lt } else if a > b { Order::Gt } else { Order::Eq }
    }

    #[test]
    fn min_keeps_the_first_of_equal_items() {
        assert_eq!(min(vec![(2, 'a'), (1, 'b'), (1, 'c')], |x, y| cmp(x.0, y.0)), Ok((1, 'b')));
        assert_eq!(min(Vec::<i64>::new(), cmp), Err(()));
    }

    #[test]
    fn pop_keeps_the_order_of_the_rest() {
        assert_eq!(pop(vec![1, 2, 3, 4], |x| x > 2), Ok((3, vec![1, 2, 4])));
        assert_eq!(pop_map(vec![1, 2, 3], |x| if x == 2 { Ok(x * 10) } else { Err(()) }), Ok((20, vec![1, 3])));
        assert_eq!(pop(vec![1], |x| x > 5), Err(()));
    }

    #[test]
    fn permutations_and_combinations_in_gleams_order() {
        assert_eq!(permutations(vec![1, 1]), vec![vec![1, 1], vec![1, 1]]);
        assert_eq!(permutations(vec![1, 2, 3])[1], vec![1, 3, 2]);
        assert_eq!(combinations(vec![1, 2, 3], 2), vec![vec![1, 2], vec![1, 3], vec![2, 3]]);
        assert_eq!(combinations(vec![1, 2], 0), vec![Vec::<i64>::new()]);
        assert_eq!(combinations(vec![1, 2], -1), Vec::<Vec<i64>>::new());
    }

    #[test]
    fn group_puts_the_latest_item_first() {
        assert_eq!(group(vec![1, 2, 3, 4, 5], |x| x % 2), vec![(1, vec![5, 3, 1]), (0, vec![4, 2])]);
    }
}

/// The elements in a random order (Fisher-Yates, with `float.random`'s
/// source).
pub fn shuffle<T>(list: Vec<T>) -> Vec<T> {
    let mut list = list;
    for i in (1..list.len()).rev() {
        let j = (crate::gleam_float::random_bits() % (i as u64 + 1)) as usize;
        list.swap(i, j);
    }
    list
}

/// Up to `n` elements chosen at random, each element at most once
/// (reservoir sampling). `n` of 0 or less gives `[]`; a list shorter than
/// `n` gives all of it.
pub fn sample<T>(list: Vec<T>, n: i64) -> Vec<T> {
    let n = usize::try_from(n).unwrap_or(0);
    if n == 0 {
        return Vec::new();
    }
    let mut kept: Vec<T> = Vec::with_capacity(n.min(list.len()));
    for (i, item) in list.into_iter().enumerate() {
        if kept.len() < n {
            kept.push(item);
        } else {
            let j = (crate::gleam_float::random_bits() % (i as u64 + 1)) as usize;
            if j < n {
                kept[j] = item;
            }
        }
    }
    kept
}

#[cfg(test)]
mod random_tests {
    use super::*;

    /// int.random, float.random, list.shuffle and list.sample were missing
    /// (`int.random` existed with no argument and an arbitrary range).
    #[test]
    fn random_values_stay_in_range_and_keep_the_members() {
        for _ in 0..2000 {
            let f = crate::gleam_float::random();
            assert!((0.0..1.0).contains(&f), "{f}");
            let n = crate::gleam_int::random(7);
            assert!((0..7).contains(&n), "{n}");
            let m = crate::gleam_int::random(-3);
            assert!((-3..=0).contains(&m), "{m}");
        }
        assert_eq!(crate::gleam_int::random(0), 0);
        let mut seen = [false; 7];
        for _ in 0..2000 {
            seen[crate::gleam_int::random(7) as usize] = true;
        }
        assert!(seen.iter().all(|s| *s), "every value from 0 to 6 comes up");

        let items: Vec<i64> = (1..=20).collect();
        let mut shuffled = shuffle(items.clone());
        assert_eq!(shuffled.len(), 20);
        shuffled.sort();
        assert_eq!(shuffled, items);
        assert!((0..50).any(|_| shuffle(items.clone()) != items), "the order changes");

        assert_eq!(sample(items.clone(), 0), Vec::<i64>::new());
        assert_eq!(sample(items.clone(), -2), Vec::<i64>::new());
        let mut all = sample(items.clone(), 30);
        all.sort();
        assert_eq!(all, items);
        let mut some = sample(items.clone(), 5);
        assert_eq!(some.len(), 5);
        some.sort();
        some.dedup();
        assert_eq!(some.len(), 5);
        assert!(some.iter().all(|x| items.contains(x)));
    }
}
