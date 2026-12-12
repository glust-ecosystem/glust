pub type Set(member)

pub fn new() -> Set(member) {
  todo
}

pub fn insert(into set: Set(member), this member: member) -> Set(member) {
  todo
}

pub fn contains(in set: Set(member), this member: member) -> Bool {
  todo
}

pub fn delete(from set: Set(member), this member: member) -> Set(member) {
  todo
}

pub fn to_list(set: Set(member)) -> List(member) {
  todo
}

pub fn from_list(list: List(member)) -> Set(member) {
  todo
}

pub fn size(set: Set(member)) -> Int {
  todo
}

pub fn fold(over set: Set(member), from initial: state, with fun: fn(state, member) -> state) -> state {
  todo
}

pub fn any(set: Set(member), predicate: fn(member) -> Bool) -> Bool {
  todo
}

pub fn all(set: Set(member), predicate: fn(member) -> Bool) -> Bool {
  todo
}

pub fn map(set: Set(member), with fun: fn(member) -> b) -> Set(b) {
  todo
}

pub fn filter(in set: Set(member), keeping predicate: fn(member) -> Bool) -> Set(member) {
  todo
}

pub fn take(from set: Set(member), keeping members: List(member)) -> Set(member) {
  todo
}

pub fn drop(from set: Set(member), drop members: List(member)) -> Set(member) {
  todo
}

pub fn union(of set: Set(member), and other: Set(member)) -> Set(member) {
  todo
}

pub fn intersection(of set: Set(member), and other: Set(member)) -> Set(member) {
  todo
}

pub fn difference(from set: Set(member), minus other: Set(member)) -> Set(member) {
  todo
}

pub fn is_subset(set: Set(member), of other: Set(member)) -> Bool {
  todo
}

pub fn is_disjoint(set: Set(member), from other: Set(member)) -> Bool {
  todo
}

pub fn symmetric_difference(of set: Set(member), and other: Set(member)) -> Set(member) {
  todo
}

pub fn is_empty(set: Set(member)) -> Bool {
  todo
}

pub fn each(set: Set(member), fun: fn(member) -> a) -> Nil {
  todo
}
