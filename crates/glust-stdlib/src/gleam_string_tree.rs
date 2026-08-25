//! Rust implementation of `gleam/string_tree`.

#[derive(Debug, Clone)]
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
