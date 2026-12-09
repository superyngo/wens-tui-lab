//! Toggle tree: the flatten model, rollup, and keyboard moves (tui-components `toggle-tree.md`).
//! Self-written because the gallery derives the tree from app data; the cursor is an id.

use std::collections::HashSet;
use std::hash::Hash;

/// Ordered by urgency, so the rollup is a plain `max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Idle,
    Working,
    Attention,
    Error,
}

impl Status {
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Idle => " ",
            Self::Working => "◌",
            Self::Attention => "!",
            Self::Error => "✗",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode<Id> {
    pub id: Id,
    pub label: String,
    pub status: Status,
    pub children: Vec<TreeNode<Id>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleRow<Id> {
    pub id: Id,
    pub depth: u16,
    pub has_children: bool,
    pub expanded: bool,
    /// Last sibling at its depth: draws `└` instead of `├`.
    pub last_child: bool,
    pub parent: Option<Id>,
}

/// Flatten `roots` honoring `collapsed`. A collapsed node still shows the child on the path to
/// `focused`, so the cursor can never be hidden inside a collapsed group.
pub fn visible_rows<Id: Clone + Eq + Hash>(
    roots: &[TreeNode<Id>],
    collapsed: &HashSet<Id>,
    focused: Option<&Id>,
) -> Vec<VisibleRow<Id>> {
    fn walk<Id: Clone + Eq + Hash>(
        nodes: &[TreeNode<Id>],
        depth: u16,
        parent: Option<&Id>,
        collapsed: &HashSet<Id>,
        focused: Option<&Id>,
        out: &mut Vec<VisibleRow<Id>>,
    ) {
        for (index, node) in nodes.iter().enumerate() {
            let has_children = !node.children.is_empty();
            let expanded = has_children && !collapsed.contains(&node.id);
            out.push(VisibleRow {
                id: node.id.clone(),
                depth,
                has_children,
                expanded,
                last_child: index + 1 == nodes.len(),
                parent: parent.cloned(),
            });
            if expanded {
                walk(
                    &node.children,
                    depth + 1,
                    Some(&node.id),
                    collapsed,
                    focused,
                    out,
                );
            } else if let Some(path) = focused
                .and_then(|target| node.children.iter().find(|child| contains(child, target)))
            {
                walk(
                    std::slice::from_ref(path),
                    depth + 1,
                    Some(&node.id),
                    collapsed,
                    focused,
                    out,
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(roots, 0, None, collapsed, focused, &mut out);
    out
}

fn contains<Id: Eq>(node: &TreeNode<Id>, target: &Id) -> bool {
    &node.id == target || node.children.iter().any(|child| contains(child, target))
}

pub fn find<'a, Id: Eq>(nodes: &'a [TreeNode<Id>], id: &Id) -> Option<&'a TreeNode<Id>> {
    nodes.iter().find_map(|node| {
        if &node.id == id {
            Some(node)
        } else {
            find(&node.children, id)
        }
    })
}

/// The most urgent status in the subtree; shown on a collapsed parent.
pub fn rollup<Id>(node: &TreeNode<Id>) -> Status {
    node.children
        .iter()
        .map(rollup)
        .fold(node.status, Status::max)
}

/// Collapsed polarity: groups start expanded (the doc's default for derived trees).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeState {
    pub collapsed: HashSet<String>,
    pub focused: Option<String>,
    pub scroll: usize,
}

impl TreeState {
    pub fn rows(&self, roots: &[TreeNode<String>]) -> Vec<VisibleRow<String>> {
        visible_rows(roots, &self.collapsed, self.focused.as_ref())
    }

    pub fn cursor(&self, rows: &[VisibleRow<String>]) -> Option<usize> {
        let focused = self.focused.as_ref()?;
        rows.iter().position(|row| &row.id == focused)
    }

    /// Up / Down / PgUp / PgDn over visible rows, clamped.
    pub fn step(&mut self, roots: &[TreeNode<String>], delta: isize) {
        let rows = self.rows(roots);
        if rows.is_empty() {
            return;
        }
        let at = self.cursor(&rows).unwrap_or(0) as isize;
        let to = (at + delta).clamp(0, rows.len() as isize - 1) as usize;
        self.focused = Some(rows[to].id.clone());
    }

    pub fn edge(&mut self, roots: &[TreeNode<String>], last: bool) {
        let rows = self.rows(roots);
        let row = if last { rows.last() } else { rows.first() };
        self.focused = row.map(|row| row.id.clone());
    }

    /// Right / `l`: expand a collapsed parent, else move to its first child.
    pub fn right(&mut self, roots: &[TreeNode<String>]) {
        let rows = self.rows(roots);
        let Some(row) = self.cursor(&rows).map(|i| rows[i].clone()) else {
            return;
        };
        if !row.has_children {
            return;
        }
        if !row.expanded {
            self.collapsed.remove(&row.id);
        } else if let Some(child) = find(roots, &row.id).and_then(|n| n.children.first()) {
            self.focused = Some(child.id.clone());
        }
    }

    /// Left / `h`: collapse an expanded parent, else move to the parent.
    pub fn left(&mut self, roots: &[TreeNode<String>]) {
        let rows = self.rows(roots);
        let Some(row) = self.cursor(&rows).map(|i| rows[i].clone()) else {
            return;
        };
        if row.expanded {
            self.collapsed.insert(row.id);
        } else if let Some(parent) = row.parent {
            self.focused = Some(parent);
        }
    }

    /// Glyph click or Space: flip one group. Focus stays where it is; `visible_rows` keeps a
    /// focused descendant visible under the collapsed parent.
    pub fn toggle(&mut self, id: &str) {
        if !self.collapsed.remove(id) {
            self.collapsed.insert(id.to_string());
        }
    }

    /// After a data reload: collapsed and focused follow ids. A vanished focus moves to its
    /// former parent, else the row now at the same index, else the last row.
    pub fn reload(&mut self, before: &[VisibleRow<String>], roots: &[TreeNode<String>]) {
        let Some(focused) = self.focused.clone() else {
            return;
        };
        if find(roots, &focused).is_some() {
            return;
        }
        let old = before.iter().position(|row| row.id == focused);
        let parent = old.and_then(|i| before[i].parent.clone());
        if let Some(parent) = parent.filter(|p| find(roots, p).is_some()) {
            self.focused = Some(parent);
            return;
        }
        self.focused = None;
        let rows = self.rows(roots);
        self.focused = old
            .and_then(|i| rows.get(i))
            .or(rows.last())
            .map(|row| row.id.clone());
    }

    /// Persisted form: sorted ids, never indices; ids not in the tree are dropped.
    pub fn collapsed_sorted(&self, roots: &[TreeNode<String>]) -> Vec<String> {
        let mut ids: Vec<String> = self
            .collapsed
            .iter()
            .filter(|id| find(roots, *id).is_some())
            .cloned()
            .collect();
        ids.sort();
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(id: &str, status: Status) -> TreeNode<String> {
        TreeNode {
            id: id.into(),
            label: id.into(),
            status,
            children: vec![],
        }
    }

    fn group(id: &str, children: Vec<TreeNode<String>>) -> TreeNode<String> {
        TreeNode {
            id: id.into(),
            label: id.into(),
            status: Status::Idle,
            children,
        }
    }

    fn roots() -> Vec<TreeNode<String>> {
        vec![
            group(
                "src",
                vec![leaf("main", Status::Idle), leaf("app", Status::Error)],
            ),
            group("docs", vec![leaf("readme", Status::Attention)]),
            leaf("Cargo", Status::Working),
        ]
    }

    fn ids(rows: &[VisibleRow<String>]) -> Vec<&str> {
        rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn collapse_and_expand_round_trip() {
        let roots = roots();
        let mut state = TreeState::default();
        let before = state.rows(&roots);
        state.toggle("src");
        assert_eq!(ids(&state.rows(&roots)), ["src", "docs", "readme", "Cargo"]);
        state.toggle("src");
        assert_eq!(state.rows(&roots), before);
    }

    #[test]
    fn collapsing_from_elsewhere_keeps_the_focused_child_visible() {
        let roots = roots();
        let mut state = TreeState {
            focused: Some("app".into()),
            ..TreeState::default()
        };
        state.toggle("src");
        let rows = state.rows(&roots);
        assert_eq!(ids(&rows), ["src", "app", "docs", "readme", "Cargo"]);
        assert!(!rows[0].expanded);
        assert_eq!(state.focused.as_deref(), Some("app"));
    }

    #[test]
    fn left_goes_to_parent_then_collapses_and_right_reverses() {
        let roots = roots();
        let mut state = TreeState {
            focused: Some("app".into()),
            ..TreeState::default()
        };
        state.left(&roots);
        assert_eq!(state.focused.as_deref(), Some("src"));
        state.left(&roots);
        assert!(state.collapsed.contains("src"));
        state.right(&roots);
        assert!(!state.collapsed.contains("src"));
        state.right(&roots);
        assert_eq!(state.focused.as_deref(), Some("main"));
    }

    #[test]
    fn reload_in_another_order_keeps_collapsed_groups() {
        let mut state = TreeState::default();
        state.toggle("docs");
        let mut reordered = roots();
        reordered.reverse();
        let rows = state.rows(&reordered);
        let docs = rows.iter().find(|r| r.id == "docs").unwrap();
        assert!(!docs.expanded);
        assert!(!ids(&rows).contains(&"readme"));
    }

    #[test]
    fn reload_moves_a_vanished_focus_to_its_parent() {
        let mut roots = roots();
        let mut state = TreeState {
            focused: Some("app".into()),
            ..TreeState::default()
        };
        let before = state.rows(&roots);
        roots[0].children.pop();
        state.reload(&before, &roots);
        assert_eq!(state.focused.as_deref(), Some("src"));
    }

    #[test]
    fn persisted_collapsed_set_is_sorted_ids() {
        let roots = roots();
        let mut state = TreeState::default();
        for id in ["src", "gone", "docs"] {
            state.toggle(id);
        }
        assert_eq!(state.collapsed_sorted(&roots), ["docs", "src"]);
    }

    #[test]
    fn collapsed_parent_rolls_up_the_most_urgent_status() {
        let roots = roots();
        assert_eq!(rollup(&roots[0]), Status::Error);
        assert_eq!(rollup(&roots[1]), Status::Attention);
        assert_eq!(rollup(&roots[2]), Status::Working);
    }
}
