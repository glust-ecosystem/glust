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
