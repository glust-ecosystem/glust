pub type Set(member)

pub fn new() -> Set(member) {
  todo
}

pub fn insert(set: Set(member), member: member) -> Set(member) {
  todo
}

pub fn contains(set: Set(member), member: member) -> Bool {
  todo
}

pub fn delete(set: Set(member), member: member) -> Set(member) {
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

pub fn fold(set: Set(member), initial: state, fun: fn(state, member) -> state) -> state {
  todo
}

pub fn any(set: Set(member), predicate: fn(member) -> Bool) -> Bool {
  todo
}

pub fn all(set: Set(member), predicate: fn(member) -> Bool) -> Bool {
  todo
}

pub fn map(set: Set(member), fun: fn(member) -> b) -> Set(b) {
  todo
}

pub fn filter(set: Set(member), predicate: fn(member) -> Bool) -> Set(member) {
  todo
}

pub fn take(set: Set(member), members: List(member)) -> Set(member) {
  todo
}

pub fn drop(set: Set(member), members: List(member)) -> Set(member) {
  todo
}

pub fn union(set: Set(member), other: Set(member)) -> Set(member) {
  todo
}

pub fn intersection(set: Set(member), other: Set(member)) -> Set(member) {
  todo
}

pub fn difference(set: Set(member), other: Set(member)) -> Set(member) {
  todo
}

pub fn is_subset(set: Set(member), of: Set(member)) -> Bool {
  todo
}

pub fn is_disjoint(set: Set(member), from: Set(member)) -> Bool {
  todo
}

pub fn symmetric_difference(set: Set(member), and: Set(member)) -> Set(member) {
  todo
}
