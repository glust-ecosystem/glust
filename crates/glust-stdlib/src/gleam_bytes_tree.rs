//! Rust implementation of `gleam/bytes_tree`.

/// A bytes tree is a shared tree of byte pieces, as Erlang's iodata is, so
/// that `append` and `prepend` cost the same however long the tree is.
/// Generated code clones a value each time it passes one on; a tree that held
/// one `Vec<u8>` copied all its bytes on every `append`, so a loop of 100,000
/// appends took a second and grew with the square of its length. Cloning this
/// tree copies one pointer. Same design as `StringTree`.
#[derive(Clone)]
pub struct BytesTree {
    node: Option<std::rc::Rc<Node>>,
    len: usize,
}

enum Node {
    Bytes(Vec<u8>),
    Join(BytesTree, BytesTree),
}

impl BytesTree {
    pub fn new() -> Self {
        BytesTree { node: None, len: 0 }
    }

    pub fn from_bit_array(bits: Vec<u8>) -> Self {
        let len = bits.len();
        BytesTree {
            node: Some(std::rc::Rc::new(Node::Bytes(bits))),
            len,
        }
    }

    fn join_two(left: BytesTree, right: BytesTree) -> Self {
        match (&left.node, &right.node) {
            (None, _) => right,
            (_, None) => left,
            _ => {
                let len = left.len + right.len;
                BytesTree {
                    node: Some(std::rc::Rc::new(Node::Join(left, right))),
                    len,
                }
            }
        }
    }

    /// The pieces in order, walked without recursion (a tree built by a long
    /// loop of appends is as deep as the loop).
    fn pieces(&self) -> Vec<&[u8]> {
        let mut out = Vec::new();
        let mut stack: Vec<&BytesTree> = vec![self];
        while let Some(tree) = stack.pop() {
            match tree.node.as_deref() {
                None => {}
                Some(Node::Bytes(bytes)) => out.push(bytes.as_slice()),
                Some(Node::Join(left, right)) => {
                    stack.push(right);
                    stack.push(left);
                }
            }
        }
        out
    }

    pub fn append(self, extra: BytesTree) -> Self {
        Self::join_two(self, extra)
    }

    pub fn prepend(self, extra: BytesTree) -> Self {
        Self::join_two(extra, self)
    }

    pub fn to_bit_array(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len);
        for piece in self.pieces() {
            out.extend_from_slice(piece);
        }
        out
    }

    pub fn byte_size(&self) -> i64 {
        self.len as i64
    }

    pub fn inspect(self) -> Self {
        eprintln!("{:?}", self.clone().to_bit_array());
        self
    }
}

/// Two trees are equal when they hold the same bytes, as before the tree:
/// how the bytes were split into pieces does not matter.
impl PartialEq for BytesTree {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.clone().to_bit_array() == other.clone().to_bit_array()
    }
}

impl std::fmt::Debug for BytesTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BytesTree").field("data", &self.clone().to_bit_array()).finish()
    }
}

/// Dropping a deep tree one node at a time, without recursion.
impl Drop for BytesTree {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        if let Some(node) = self.node.take() {
            stack.push(node);
        }
        while let Some(node) = stack.pop() {
            if let Ok(Node::Join(mut left, mut right)) = std::rc::Rc::try_unwrap(node) {
                if let Some(n) = left.node.take() {
                    stack.push(n);
                }
                if let Some(n) = right.node.take() {
                    stack.push(n);
                }
            }
        }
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
    trees.into_iter().fold(BytesTree::new(), BytesTree::join_two)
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

    #[test]
    fn a_long_loop_of_appends_stays_fast_and_drops_without_recursion() {
        // Each step clones the tree, as generated code does when it passes a
        // value on; with one Vec this copied every byte so far.
        let mut tree = new();
        for _ in 0..1_000_000 {
            let kept = tree.clone();
            tree = append(kept, vec![7]);
        }
        assert_eq!(byte_size(tree.clone()), 1_000_000);
        let bytes = to_bit_array(tree);
        assert!(bytes.len() == 1_000_000 && bytes.iter().all(|b| *b == 7));
    }

    #[test]
    fn cloning_a_tree_shares_its_bytes_instead_of_copying_them() {
        let tree = append(from_bit_array(vec![0; 4096]), vec![1]);
        let copy = tree.clone();
        assert!(std::rc::Rc::ptr_eq(tree.node.as_ref().unwrap(), copy.node.as_ref().unwrap()));
    }

    #[test]
    fn equal_bytes_are_equal_however_they_were_split() {
        let a = append(from_bit_array(vec![1]), vec![2, 3]);
        let b = from_bit_array(vec![1, 2, 3]);
        assert_eq!(a, b);
        assert_ne!(a, from_bit_array(vec![1, 2]));
        assert_eq!(format!("{:?}", a), "BytesTree { data: [1, 2, 3] }");
    }
}
