import gleam/dict.{type Dict}
import gleam/order.{type Order}

pub fn map(list: List(a), with fun: fn(a) -> b) -> List(b) {
  todo
}

pub fn filter(list: List(a), keeping predicate: fn(a) -> Bool) -> List(a) {
  todo
}

pub fn append(xs: List(a), ys: List(a)) -> List(a) {
  todo
}

pub fn length(list: List(a)) -> Int {
  todo
}

pub fn reverse(list: List(a)) -> List(a) {
  todo
}

pub fn contains(list: List(a), any elem: a) -> Bool {
  todo
}

pub fn first(list: List(a)) -> Result(a, Nil) {
  todo
}

pub fn fold(over list: List(a), from initial: b, with fun: fn(b, a) -> b) -> b {
  todo
}

pub fn each(list: List(a), fun: fn(a) -> b) -> Nil {
  todo
}

pub fn find(in list: List(a), one_that is_desired: fn(a) -> Bool) -> Result(a, Nil) {
  todo
}

pub fn drop(from list: List(a), up_to n: Int) -> List(a) {
  todo
}

pub fn take(from list: List(a), up_to n: Int) -> List(a) {
  todo
}

pub fn index(list: List(a), i: Int) -> Result(a, Nil) {
  todo
}

pub fn sort(list: List(a), by compare: fn(a, a) -> Order) -> List(a) {
  todo
}

pub fn any(in list: List(a), satisfying predicate: fn(a) -> Bool) -> Bool {
  todo
}

pub fn all(in list: List(a), satisfying predicate: fn(a) -> Bool) -> Bool {
  todo
}

pub fn flat_map(over list: List(a), with fun: fn(a) -> List(b)) -> List(b) {
  todo
}

pub fn flatten(lists: List(List(a))) -> List(a) {
  todo
}

pub fn filter_map(list: List(a), with fun: fn(a) -> Result(b, e)) -> List(b) {
  todo
}

// Added in patch 0033: the rest of Gleam's `gleam/list` that Glust can
// express, with Gleam's labels.

pub fn new() -> List(a) {
  todo
}

pub fn wrap(item: a) -> List(a) {
  todo
}

pub fn is_empty(list: List(a)) -> Bool {
  todo
}

pub fn count(list: List(a), where predicate: fn(a) -> Bool) -> Int {
  todo
}

pub fn rest(list: List(a)) -> Result(List(a), Nil) {
  todo
}

pub fn last(list: List(a)) -> Result(a, Nil) {
  todo
}

pub fn prepend(to list: List(a), this item: a) -> List(a) {
  todo
}

pub fn index_map(list: List(a), with fun: fn(a, Int) -> b) -> List(b) {
  todo
}

pub fn map2(list1: List(a), list2: List(b), with fun: fn(a, b) -> c) -> List(c) {
  todo
}

pub fn try_map(over list: List(a), with fun: fn(a) -> Result(b, e)) -> Result(List(b), e) {
  todo
}

pub fn fold_right(over list: List(a), from initial: b, with fun: fn(b, a) -> b) -> b {
  todo
}

pub fn index_fold(over list: List(a), from initial: b, with fun: fn(b, a, Int) -> b) -> b {
  todo
}

pub fn try_fold(over list: List(a), from initial: b, with fun: fn(b, a) -> Result(b, e)) -> Result(b, e) {
  todo
}

pub fn reduce(over list: List(a), with fun: fn(a, a) -> a) -> Result(a, Nil) {
  todo
}

pub fn scan(over list: List(a), from initial: b, with fun: fn(b, a) -> b) -> List(b) {
  todo
}

pub fn find_map(in list: List(a), with fun: fn(a) -> Result(b, c)) -> Result(b, Nil) {
  todo
}

pub fn zip(list: List(a), with other: List(b)) -> List(#(a, b)) {
  todo
}

pub fn unzip(input: List(#(a, b))) -> #(List(a), List(b)) {
  todo
}

pub fn intersperse(list: List(a), with elem: a) -> List(a) {
  todo
}

pub fn unique(list: List(a)) -> List(a) {
  todo
}

pub fn repeat(item a: a, times times: Int) -> List(a) {
  todo
}

pub fn range(from start: Int, to stop: Int) -> List(Int) {
  todo
}

pub fn split(list: List(a), at index: Int) -> #(List(a), List(a)) {
  todo
}

pub fn split_while(list: List(a), satisfying predicate: fn(a) -> Bool) -> #(List(a), List(a)) {
  todo
}

pub fn partition(list: List(a), with categorise: fn(a) -> Bool) -> #(List(a), List(a)) {
  todo
}

pub fn drop_while(in list: List(a), satisfying predicate: fn(a) -> Bool) -> List(a) {
  todo
}

pub fn take_while(in list: List(a), satisfying predicate: fn(a) -> Bool) -> List(a) {
  todo
}

pub fn chunk(in list: List(a), by f: fn(a) -> k) -> List(List(a)) {
  todo
}

pub fn sized_chunk(in list: List(a), into count: Int) -> List(List(a)) {
  todo
}

pub fn window_by_2(list: List(a)) -> List(#(a, a)) {
  todo
}

pub fn max(over list: List(a), with compare: fn(a, a) -> Order) -> Result(a, Nil) {
  todo
}

pub fn key_find(in keyword_list: List(#(k, v)), find desired_key: k) -> Result(v, Nil) {
  todo
}

pub fn key_filter(in keyword_list: List(#(k, v)), find desired_key: k) -> List(v) {
  todo
}

pub fn key_set(list: List(#(k, v)), key: k, value: v) -> List(#(k, v)) {
  todo
}

pub type ContinueOrStop(a) {
  Continue(a)
  Stop(a)
}

pub fn fold_until(
  over list: List(a),
  from initial: acc,
  with fun: fn(acc, a) -> ContinueOrStop(acc),
) -> acc {
  todo
}

pub fn transpose(list_of_lists: List(List(a))) -> List(List(a)) {
  todo
}

pub fn map_fold(
  over list: List(a),
  from initial: acc,
  with fun: fn(acc, a) -> #(acc, b),
) -> #(acc, List(b)) {
  todo
}

pub fn window(list: List(a), by n: Int) -> List(List(a)) {
  todo
}

pub fn combination_pairs(items: List(a)) -> List(#(a, a)) {
  todo
}

pub fn key_pop(list: List(#(k, v)), key: k) -> Result(#(v, List(#(k, v))), Nil) {
  todo
}

pub fn interleave(list: List(List(a))) -> List(a) {
  todo
}

pub fn strict_zip(list: List(a), with other: List(b)) -> Result(List(#(a, b)), Nil) {
  todo
}

pub fn try_each(over list: List(a), with fun: fn(a) -> Result(b, e)) -> Result(Nil, e) {
  todo
}

pub fn min(over list: List(a), with compare: fn(a, a) -> Order) -> Result(a, Nil) {
  todo
}

pub fn pop(in list: List(a), one_that is_desired: fn(a) -> Bool) -> Result(#(a, List(a)), Nil) {
  todo
}

pub fn pop_map(in list: List(a), one_that is_desired: fn(a) -> Result(b, c)) -> Result(#(b, List(a)), Nil) {
  todo
}

pub fn permutations(list: List(a)) -> List(List(a)) {
  todo
}

pub fn combinations(items: List(a), by n: Int) -> List(List(a)) {
  todo
}

pub fn group(list: List(v), by key: fn(v) -> k) -> Dict(k, List(v)) {
  todo
}

/// The elements in a random order.
pub fn shuffle(list: List(a)) -> List(a) {
  todo
}

/// Up to `n` elements of the list, chosen at random.
pub fn sample(from list: List(a), up_to n: Int) -> List(a) {
  todo
}
