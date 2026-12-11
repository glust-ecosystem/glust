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

pub fn lowercase(tree: StringTree) -> StringTree {
    from_string(tree.to_string().to_lowercase())
}

pub fn uppercase(tree: StringTree) -> StringTree {
    from_string(tree.to_string().to_uppercase())
}

/// Reverses by `char`, as `string.reverse` does here (no grapheme clusters).
pub fn reverse(tree: StringTree) -> StringTree {
    from_string(tree.to_string().chars().rev().collect())
}

pub fn split(tree: StringTree, pattern: String) -> Vec<StringTree> {
    crate::gleam_string::split(tree.to_string(), pattern)
        .into_iter()
        .map(from_string)
        .collect()
}

pub fn replace(tree: StringTree, pattern: String, substitute: String) -> StringTree {
    from_string(tree.to_string().replace(&pattern, &substitute))
}

/// Gleam's `string_tree.is_equal`: compares the text, not the shape.
pub fn is_equal(a: StringTree, b: StringTree) -> bool {
    a.to_string() == b.to_string()
}

#[cfg(test)]
mod tree_text_tests {
    use super::*;

    #[test]
    fn tree_text_helpers() {
        let tree = from_strings(vec!["Hel".to_string(), "lo, you".to_string()]);
        assert_eq!(to_string(uppercase(tree.clone())), "HELLO, YOU");
        assert_eq!(to_string(replace(tree.clone(), "l".into(), "L".into())), "HeLLo, you");
        let parts: Vec<String> = split(tree.clone(), ", ".into()).into_iter().map(to_string).collect();
        assert_eq!(parts, vec!["Hello", "you"]);
        assert!(is_equal(from_string("ab".into()), from_strings(vec!["a".into(), "b".into()])));
        assert_eq!(to_string(reverse(from_string("abc".into()))), "cba");
    }
}
