//! Rust implementation of `gleam/bytes_tree`.

#[derive(Debug, Clone, PartialEq)]
pub struct BytesTree {
    data: Vec<u8>,
}

impl BytesTree {
    pub fn new() -> Self {
        BytesTree { data: Vec::new() }
    }

    pub fn from_bit_array(bits: Vec<u8>) -> Self {
        BytesTree { data: bits }
    }

    pub fn append(mut self, extra: BytesTree) -> Self {
        self.data.extend(extra.data);
        self
    }

    pub fn prepend(mut self, extra: BytesTree) -> Self {
        let mut new_data = extra.data;
        new_data.append(&mut self.data);
        BytesTree { data: new_data }
    }

    pub fn to_bit_array(self) -> Vec<u8> {
        self.data
    }

    pub fn byte_size(&self) -> i64 {
        self.data.len() as i64
    }

    pub fn inspect(self) -> Self {
        eprintln!("{:?}", self.data);
        self
    }
}

impl Default for BytesTree {
    fn default() -> Self {
        Self::new()
    }
}

// Free functions: generated code calls `gleam_bytes_tree::<name>(...)`.

pub fn new() -> BytesTree {
    BytesTree::new()
}

pub fn from_bit_array(bits: Vec<u8>) -> BytesTree {
    BytesTree::from_bit_array(bits)
}

pub fn append(tree: BytesTree, suffix: Vec<u8>) -> BytesTree {
    tree.append(BytesTree::from_bit_array(suffix))
}

pub fn append_tree(tree: BytesTree, suffix: BytesTree) -> BytesTree {
    tree.append(suffix)
}

pub fn prepend(tree: BytesTree, prefix: Vec<u8>) -> BytesTree {
    tree.prepend(BytesTree::from_bit_array(prefix))
}

pub fn prepend_tree(tree: BytesTree, prefix: BytesTree) -> BytesTree {
    tree.prepend(prefix)
}

pub fn to_bit_array(tree: BytesTree) -> Vec<u8> {
    tree.to_bit_array()
}

pub fn byte_size(tree: BytesTree) -> i64 {
    tree.byte_size()
}

pub fn prepend_string(tree: BytesTree, prefix: String) -> BytesTree {
    tree.prepend(BytesTree::from_bit_array(prefix.into_bytes()))
}

pub fn append_string(tree: BytesTree, suffix: String) -> BytesTree {
    tree.append(BytesTree::from_bit_array(suffix.into_bytes()))
}

pub fn concat(trees: Vec<BytesTree>) -> BytesTree {
    trees.into_iter().fold(BytesTree::new(), BytesTree::append)
}

pub fn concat_bit_arrays(bits: Vec<Vec<u8>>) -> BytesTree {
    BytesTree::from_bit_array(bits.concat())
}

pub fn from_string(string: String) -> BytesTree {
    BytesTree::from_bit_array(string.into_bytes())
}

pub fn from_string_tree(tree: crate::gleam_string_tree::StringTree) -> BytesTree {
    from_string(tree.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_and_lists_build_trees_as_in_gleam() {
        let tree = concat(vec![from_string("x".to_string()), concat_bit_arrays(vec![vec![1], vec![2, 3]])]);
        let tree = prepend_string(append_string(tree, "é".to_string()), "<".to_string());
        let words = crate::gleam_string_tree::from_strings(vec!["y".to_string(), "z".to_string()]);
        let tree = append_tree(tree, from_string_tree(words));
        assert_eq!(to_bit_array(tree), vec![60, 120, 1, 2, 3, 195, 169, 121, 122]);
        assert_eq!(byte_size(concat(vec![])), 0);
    }
}
