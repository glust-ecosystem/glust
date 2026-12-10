//! Rust implementation of `gleam/string_tree`.

#[derive(Debug, Clone, PartialEq)]
pub struct StringTree {
    parts: Vec<String>,
}

impl StringTree {
    pub fn new() -> Self {
        StringTree { parts: Vec::new() }
    }

    pub fn from_string(string: String) -> Self {
        StringTree {
            parts: vec![string],
        }
    }

    pub fn append(mut self, extra: StringTree) -> Self {
        self.parts.extend(extra.parts);
        self
    }

    pub fn prepend(mut self, extra: StringTree) -> Self {
        let mut new_parts = extra.parts;
        new_parts.append(&mut self.parts);
        StringTree { parts: new_parts }
    }

    pub fn to_string(self) -> String {
        self.parts.concat()
    }

    pub fn byte_size(&self) -> i64 {
        self.parts.iter().map(|s| s.len()).sum::<usize>() as i64
    }

    pub fn inspect(self) -> Self {
        eprintln!("{:?}", self.parts);
        self
    }

    pub fn concat(trees: Vec<StringTree>) -> Self {
        let mut parts = Vec::new();
        for tree in trees {
            parts.extend(tree.parts);
        }
        StringTree { parts }
    }

    pub fn join(trees: Vec<StringTree>, separator: String) -> Self {
        let mut parts = Vec::new();
        for (i, tree) in trees.into_iter().enumerate() {
            if i > 0 {
                parts.push(separator.clone());
            }
            parts.extend(tree.parts);
        }
        StringTree { parts }
    }
}

impl Default for StringTree {
    fn default() -> Self {
        Self::new()
    }
}

// Free functions: generated code calls `gleam_string_tree::<name>(...)`.

pub fn new() -> StringTree {
    StringTree::new()
}

pub fn from_string(string: String) -> StringTree {
    StringTree::from_string(string)
}

pub fn from_strings(strings: Vec<String>) -> StringTree {
    StringTree { parts: strings }
}

pub fn append(tree: StringTree, suffix: String) -> StringTree {
    tree.append(StringTree::from_string(suffix))
}

pub fn append_tree(tree: StringTree, suffix: StringTree) -> StringTree {
    tree.append(suffix)
}

pub fn prepend(tree: StringTree, prefix: String) -> StringTree {
    tree.prepend(StringTree::from_string(prefix))
}

pub fn prepend_tree(tree: StringTree, prefix: StringTree) -> StringTree {
    tree.prepend(prefix)
}

pub fn to_string(tree: StringTree) -> String {
    tree.to_string()
}

pub fn byte_size(tree: StringTree) -> i64 {
    tree.byte_size()
}

pub fn concat(trees: Vec<StringTree>) -> StringTree {
    StringTree::concat(trees)
}

pub fn join(trees: Vec<StringTree>, with: String) -> StringTree {
    StringTree::join(trees, with)
}

pub fn is_empty(tree: StringTree) -> bool {
    tree.byte_size() == 0
}
