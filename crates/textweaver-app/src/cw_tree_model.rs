//! The Morse code tree as data (beta 7, the code tree): the code table,
//! made walkable. Pure: no app, no words, no sound.
//!
//! - **One table.** The tree is built from [`textweaver_cw::entries`],
//!   the one way to list the table; it keeps no list of its own.
//! - **The shape.** The start is the empty code. A node's dit child is
//!   its code with a dit added, its dah child the code with a dah added.
//!   A node holds its code and every entry with that code: characters
//!   first, in the table's order, then prosigns, so a shared code names
//!   every character that shares it ("plus or AR").
//! - **No dead ends.** A node with no entry is in the tree only when a
//!   node with an entry lies beyond it.
//! - **Walking order.** The nodes are kept as a walk would meet them: a
//!   node, then its dit side, then its dah side. A frontend draws and
//!   lists them in that order.

use std::collections::{HashMap, HashSet};

use textweaver_cw::{Code, Symbol, entries};

/// One node of the code tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    /// Its code; the start has the empty code.
    pub code: Code,
    /// Every entry with this code: characters, then prosigns. Empty for
    /// a node that only leads on.
    pub entries: Vec<Symbol>,
    /// The node one element shorter; `None` for the start.
    pub parent: Option<usize>,
    /// The node with a dit added, if it is in the tree.
    pub dit: Option<usize>,
    /// The node with a dah added, if it is in the tree.
    pub dah: Option<usize>,
}

impl TreeNode {
    /// True when the node has a child either way.
    pub fn has_children(&self) -> bool {
        self.dit.is_some() || self.dah.is_some()
    }
}

/// The Morse table as a tree. Node 0 is the start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeTree {
    /// The nodes, in walking order.
    nodes: Vec<TreeNode>,
    /// Each code's node.
    index: HashMap<Code, usize>,
}

impl Default for CodeTree {
    fn default() -> Self {
        Self::new()
    }
}

impl CodeTree {
    /// The whole table, from `textweaver_cw::entries()`.
    pub fn new() -> Self {
        Self::from_entries(entries().filter_map(|(s, c)| Some((s, Code::parse(c)?))))
    }

    /// Only the characters in `chars` (in any case, as they are sent),
    /// and the nodes on the way to them. Prosigns are left out.
    pub fn of(chars: &[char]) -> Self {
        let wanted: HashSet<char> = chars
            .iter()
            .filter_map(|&c| textweaver_cw::sent_as(c))
            .collect();
        Self::from_entries(entries().filter_map(|(s, c)| match s {
            Symbol::Char(ch) if wanted.contains(&ch) => Some((s, Code::parse(c)?)),
            _ => None,
        }))
    }

    /// The tree of `list`, each entry on the node of its code, in the
    /// order given.
    fn from_entries(list: impl Iterator<Item = (Symbol, Code)>) -> Self {
        let mut held: HashMap<Code, Vec<Symbol>> = HashMap::new();
        for (symbol, code) in list {
            held.entry(code).or_default().push(symbol);
        }
        // Characters before prosigns, each kind in the table's order: the
        // table lists every character before any prosign, so a stable sort
        // keeps both orders.
        for v in held.values_mut() {
            v.sort_by_key(|s| matches!(s, Symbol::Prosign(_)));
        }
        // Every node that leads to an entry: the filled codes and every
        // code on the way to one.
        let mut needed: HashSet<Code> = HashSet::new();
        for &code in held.keys() {
            let mut c = Some(code);
            while let Some(x) = c {
                if !needed.insert(x) {
                    break;
                }
                c = x.parent();
            }
        }
        needed.insert(Code::EMPTY);
        let mut tree = CodeTree {
            nodes: Vec::new(),
            index: HashMap::new(),
        };
        tree.visit(Code::EMPTY, None, &needed, &mut held);
        tree
    }

    /// Adds `code` and its sides, in walking order; gives its index.
    fn visit(
        &mut self,
        code: Code,
        parent: Option<usize>,
        needed: &HashSet<Code>,
        held: &mut HashMap<Code, Vec<Symbol>>,
    ) -> usize {
        let at = self.nodes.len();
        self.nodes.push(TreeNode {
            code,
            entries: held.remove(&code).unwrap_or_default(),
            parent,
            dit: None,
            dah: None,
        });
        self.index.insert(code, at);
        for dah in [false, true] {
            let Some(child) = code.with(dah).filter(|c| needed.contains(c)) else {
                continue;
            };
            let i = self.visit(child, Some(at), needed, held);
            if dah {
                self.nodes[at].dah = Some(i);
            } else {
                self.nodes[at].dit = Some(i);
            }
        }
        at
    }

    /// Every node, in walking order; the start first.
    pub fn nodes(&self) -> &[TreeNode] {
        &self.nodes
    }

    /// The node with `code`, if it is in the tree.
    pub fn node(&self, code: Code) -> Option<&TreeNode> {
        self.index(code).map(|i| &self.nodes[i])
    }

    /// The index of the node with `code`.
    pub fn index(&self, code: Code) -> Option<usize> {
        self.index.get(&code).copied()
    }

    /// Nodes that hold an entry.
    pub fn filled(&self) -> usize {
        self.nodes.iter().filter(|n| !n.entries.is_empty()).count()
    }

    /// The longest code, in elements.
    pub fn depth(&self) -> usize {
        self.nodes
            .iter()
            .map(|n| n.code.elements())
            .max()
            .unwrap_or(0)
    }

    /// The deepest node on the path of `code`: the start, then each
    /// element while the tree goes that way.
    pub fn deepest_on(&self, code: Code) -> &TreeNode {
        let mut at = 0;
        for i in 0..code.elements() {
            let n = &self.nodes[at];
            let next = if code.is_dah(i) { n.dah } else { n.dit };
            match next {
                Some(x) => at = x,
                None => break,
            }
        }
        &self.nodes[at]
    }
}

/// The code of `c` as it is sent: in either case, a curly quote as the
/// plain one, a dash as the hyphen (the table's `sent_as` and `code`).
/// `None` when it has none.
pub fn find(c: char) -> Option<Code> {
    textweaver_cw::code(c).and_then(Code::parse)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(p: &str) -> Code {
        Code::parse(p).unwrap()
    }

    fn names(n: &TreeNode) -> Vec<String> {
        n.entries.iter().map(|s| s.label()).collect()
    }

    #[test]
    fn the_tree_is_the_table() {
        let t = CodeTree::new();
        let mut count = 0;
        for (s, c) in entries() {
            let node = t.node(code(c)).expect("every entry's code is a node");
            assert!(node.entries.contains(&s), "{s:?} on {c}");
            count += 1;
        }
        let held: usize = t.nodes().iter().map(|n| n.entries.len()).sum();
        assert_eq!(held, count, "every entry on a node is in entries()");
    }

    #[test]
    fn shared_codes_show_both() {
        let t = CodeTree::new();
        let pairs = [
            ("-...-", ["=", "<BT>"]),
            (".-.-.", ["+", "<AR>"]),
            (".-...", ["&", "<AS>"]),
            ("-.--.", ["(", "<KN>"]),
            ("-.-.-", ["<CT>", "<KA>"]),
            (".--.-", ["À", "Å"]),
        ];
        for (c, want) in pairs {
            assert_eq!(names(t.node(code(c)).unwrap()), want, "{c}");
        }
        let shared = t.nodes().iter().filter(|n| n.entries.len() > 1).count();
        assert_eq!(shared, 6);
    }

    #[test]
    fn the_tree_has_78_nodes_68_filled_and_is_nine_deep() {
        let t = CodeTree::new();
        assert_eq!(t.nodes().len(), 79, "78 below the start");
        assert_eq!(t.filled(), 68);
        assert_eq!(t.depth(), 9);
        let mut all = [0usize; 10];
        let mut filled = [0usize; 10];
        for n in t.nodes() {
            all[n.code.elements()] += 1;
            if !n.entries.is_empty() {
                filled[n.code.elements()] += 1;
            }
        }
        assert_eq!(all[1..], [2, 4, 8, 16, 24, 17, 4, 2, 1]);
        assert_eq!(filled[1..], [2, 4, 8, 15, 22, 13, 2, 1, 1]);
    }

    #[test]
    fn no_node_is_a_dead_end() {
        let t = CodeTree::new();
        for n in t.nodes().iter().skip(1) {
            assert!(
                !n.entries.is_empty() || n.has_children(),
                "{} leads nowhere",
                n.code
            );
        }
    }

    #[test]
    fn the_ten_empty_nodes_are_the_ruled_ones() {
        let t = CodeTree::new();
        let mut empty: Vec<String> = t
            .nodes()
            .iter()
            .skip(1)
            .filter(|n| n.entries.is_empty())
            .map(|n| n.code.to_string())
            .collect();
        empty.sort();
        let mut want = vec![
            "----", "..--.", "--..-", "......", "...-..", "...---", "-...-.", ".......", "...---.",
            "...---..",
        ];
        want.sort_unstable();
        assert_eq!(empty, want);
    }

    #[test]
    fn a_lesson_tree_holds_only_its_characters() {
        let t = CodeTree::of(&['K', 'M']);
        let codes: Vec<String> = t.nodes().iter().map(|n| n.code.to_string()).collect();
        // The start, T, M, N, K: dah first from the start, then its dit
        // side (N, K), then its dah side (M).
        assert_eq!(codes, ["", "-", "-.", "-.-", "--"]);
        assert!(t.node(code("-")).unwrap().entries.is_empty());
        assert!(t.node(code("-.")).unwrap().entries.is_empty());
        assert_eq!(names(t.node(code("-.-")).unwrap()), ["K"]);
        assert_eq!(names(t.node(code("--")).unwrap()), ["M"]);
        assert_eq!(t.filled(), 2);
        // Prosigns are left out, so equals stands alone.
        let t = CodeTree::of(&['=']);
        assert_eq!(names(t.node(code("-...-")).unwrap()), ["="]);
    }

    #[test]
    fn walking_order_is_node_then_dit_side_then_dah_side() {
        let t = CodeTree::new();
        assert_eq!(t.nodes()[0].code, Code::EMPTY);
        assert_eq!(t.nodes()[1].code, code("."));
        for (i, n) in t.nodes().iter().enumerate() {
            if let (Some(d), Some(h)) = (n.dit, n.dah) {
                assert!(i < d && d < h, "{}", n.code);
            }
            if let Some(p) = n.parent {
                assert!(p < i);
            }
        }
    }

    #[test]
    fn finding_follows_the_table() {
        assert_eq!(find('k'), Some(code("-.-")));
        assert_eq!(find('K'), Some(code("-.-")));
        assert_eq!(find('\u{2019}'), find('\''));
        assert_eq!(find('\u{2013}'), find('-'));
        assert_eq!(find('à'), Some(code(".--.-")));
        assert_eq!(find('å'), Some(code(".--.-")));
        assert_eq!(find('#'), None);
        assert_eq!(find(' '), None);
    }

    #[test]
    fn the_deepest_node_on_a_path_off_the_tree() {
        let t = CodeTree::new();
        assert_eq!(t.deepest_on(code(".........")).code, code("........"));
        assert_eq!(t.deepest_on(Code::EMPTY).code, Code::EMPTY);
        assert_eq!(t.deepest_on(code("-.-")).code, code("-.-"));
    }
}
