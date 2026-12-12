//! Rust implementation of `gleam/string_tree`.

/// A string tree is a shared tree of string pieces, as Erlang's iodata is,
/// so that `append` and `prepend` cost the same however long the tree is.
/// Generated code clones a value each time it passes one on, and a tree that
/// held a `Vec` of its pieces made every `append` in a loop copy all the
/// pieces so far: 100,000 appends took minutes. Cloning this tree copies one
/// pointer.
#[derive(Clone)]
pub struct StringTree {
    node: Option<std::rc::Rc<Node>>,
    len: usize,
}

enum Node {
    Parts(Vec<String>),
    Join(StringTree, StringTree),
}

impl StringTree {
    pub fn new() -> Self {
        StringTree { node: None, len: 0 }
    }

    pub fn from_string(string: String) -> Self {
        Self::from_parts(vec![string])
    }

    fn from_parts(parts: Vec<String>) -> Self {
        let len = parts.iter().map(|s| s.len()).sum();
        StringTree {
            node: Some(std::rc::Rc::new(Node::Parts(parts))),
            len,
        }
    }

    fn join_two(left: StringTree, right: StringTree) -> Self {
        match (&left.node, &right.node) {
            (None, _) => right,
            (_, None) => left,
            _ => {
                let len = left.len + right.len;
                StringTree {
                    node: Some(std::rc::Rc::new(Node::Join(left, right))),
                    len,
                }
            }
        }
    }

    /// The pieces in order, walked without recursion (a tree built by a long
    /// loop of appends is as deep as the loop).
    fn parts(&self) -> Vec<&str> {
        let mut out = Vec::new();
        let mut stack: Vec<&StringTree> = vec![self];
        while let Some(tree) = stack.pop() {
            match tree.node.as_deref() {
                None => {}
                Some(Node::Parts(parts)) => out.extend(parts.iter().map(|s| s.as_str())),
                Some(Node::Join(left, right)) => {
                    stack.push(right);
                    stack.push(left);
                }
            }
        }
        out
    }

    pub fn append(self, extra: StringTree) -> Self {
        Self::join_two(self, extra)
    }

    pub fn prepend(self, extra: StringTree) -> Self {
        Self::join_two(extra, self)
    }

    pub fn to_string(self) -> String {
        let mut out = String::with_capacity(self.len);
        for part in self.parts() {
            out.push_str(part);
        }
        out
    }

    pub fn byte_size(&self) -> i64 {
        self.len as i64
    }

    pub fn inspect(self) -> Self {
        eprintln!("{:?}", self.parts());
        self
    }

    pub fn concat(trees: Vec<StringTree>) -> Self {
        trees.into_iter().fold(StringTree::new(), Self::join_two)
    }

    pub fn join(trees: Vec<StringTree>, separator: String) -> Self {
        let mut out = StringTree::new();
        for (i, tree) in trees.into_iter().enumerate() {
            if i > 0 {
                out = Self::join_two(out, StringTree::from_string(separator.clone()));
            }
            out = Self::join_two(out, tree);
        }
        out
    }
}

/// Two trees are equal when they hold the same pieces in the same order, as
/// before (and as Erlang compares iodata): `from_strings(["a", "b"])` is not
/// `from_string("ab")`; `is_equal` compares the text.
impl PartialEq for StringTree {
    fn eq(&self, other: &Self) -> bool {
        self.parts() == other.parts()
    }
}

impl std::fmt::Debug for StringTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StringTree").field("parts", &self.parts()).finish()
    }
}

/// Dropping a deep tree one node at a time, without recursion.
impl Drop for StringTree {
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
    StringTree::from_parts(strings)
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
    from_string(crate::gleam_string::replace(tree.to_string(), pattern, substitute))
}

/// Gleam's `string_tree.is_equal`: compares the text, not the shape.
pub fn is_equal(a: StringTree, b: StringTree) -> bool {
    a.to_string() == b.to_string()
}

#[cfg(test)]
mod tree_text_tests {
    use super::*;

    #[test]
    fn replace_with_an_empty_pattern_changes_nothing() {
        let tree = replace(from_string("abc".into()), "".into(), "-".into());
        assert_eq!(tree.to_string(), "abc");
    }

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

    #[test]
    fn many_appends_stay_fast_and_in_order() {
        let mut tree = new();
        for i in 0..200_000 {
            // Generated code clones the tree it passes on.
            tree = append(tree.clone(), if i % 2 == 0 { "a".into() } else { "b".into() });
        }
        tree = prepend(tree, "<".into());
        assert_eq!(byte_size(tree.clone()), 200_001);
        let text = to_string(tree);
        assert!(text.starts_with("<abab"));
        assert_eq!(text.len(), 200_001);
        let joined = join(vec![from_string("x".into()), from_strings(vec!["y".into(), "z".into()])], ", ".into());
        assert_eq!(to_string(joined.clone()), "x, yz");
        assert_eq!(format!("{joined:?}"), r#"StringTree { parts: ["x", ", ", "y", "z"] }"#);
        assert_eq!(concat(vec![new(), from_string("q".into())]), from_string("q".into()));
    }
}
