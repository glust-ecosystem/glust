import gleam/string_tree.{type StringTree}

pub type BytesTree

pub fn new() -> BytesTree {
  todo
}

pub fn from_bit_array(bits: BitArray) -> BytesTree {
  todo
}

pub fn append(to tree: BytesTree, suffix suffix: BitArray) -> BytesTree {
  todo
}

pub fn append_tree(to tree: BytesTree, suffix suffix: BytesTree) -> BytesTree {
  todo
}

pub fn prepend(to tree: BytesTree, prefix prefix: BitArray) -> BytesTree {
  todo
}

pub fn prepend_tree(to tree: BytesTree, prefix prefix: BytesTree) -> BytesTree {
  todo
}

pub fn to_bit_array(tree: BytesTree) -> BitArray {
  todo
}

pub fn byte_size(tree: BytesTree) -> Int {
  todo
}

pub fn prepend_string(to tree: BytesTree, prefix prefix: String) -> BytesTree {
  todo
}

pub fn append_string(to tree: BytesTree, suffix suffix: String) -> BytesTree {
  todo
}

pub fn concat(trees: List(BytesTree)) -> BytesTree {
  todo
}

pub fn concat_bit_arrays(bits: List(BitArray)) -> BytesTree {
  todo
}

pub fn from_string(string: String) -> BytesTree {
  todo
}

pub fn from_string_tree(tree: StringTree) -> BytesTree {
  todo
}
