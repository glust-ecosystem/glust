pub type StringTree

pub fn new() -> StringTree {
  todo
}

pub fn from_string(string: String) -> StringTree {
  todo
}

pub fn from_strings(strings: List(String)) -> StringTree {
  todo
}

pub fn append(to tree: StringTree, suffix suffix: String) -> StringTree {
  todo
}

pub fn append_tree(to tree: StringTree, suffix suffix: StringTree) -> StringTree {
  todo
}

pub fn prepend(to tree: StringTree, prefix prefix: String) -> StringTree {
  todo
}

pub fn prepend_tree(to tree: StringTree, prefix prefix: StringTree) -> StringTree {
  todo
}

pub fn to_string(tree: StringTree) -> String {
  todo
}

pub fn byte_size(tree: StringTree) -> Int {
  todo
}

pub fn concat(trees: List(StringTree)) -> StringTree {
  todo
}

pub fn join(trees: List(StringTree), with sep: String) -> StringTree {
  todo
}

pub fn is_empty(tree: StringTree) -> Bool {
  todo
}

pub fn lowercase(tree: StringTree) -> StringTree {
  todo
}

pub fn uppercase(tree: StringTree) -> StringTree {
  todo
}

pub fn reverse(tree: StringTree) -> StringTree {
  todo
}

pub fn split(tree: StringTree, on pattern: String) -> List(StringTree) {
  todo
}

pub fn replace(in tree: StringTree, each pattern: String, with substitute: String) -> StringTree {
  todo
}

pub fn is_equal(a: StringTree, b: StringTree) -> Bool {
  todo
}
