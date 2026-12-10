//! Breadcrumb (`breadcrumb.md`): the path from a root to the current node on one row. Every
//! segment but the last is a link to that ancestor. When the row is too narrow, the first and
//! last segments stay and the middle ones fold into one `…` that opens a menu of them.

use crate::{
    geom::text_width,
    tree::{TreeNode, find},
};

pub const SEP: &str = " › ";
pub const MORE: &str = "…";

/// Ids from a root down to `id`; empty when `id` is not in the tree.
pub fn path(roots: &[TreeNode<String>], id: &str) -> Vec<String> {
    fn walk(nodes: &[TreeNode<String>], id: &str, out: &mut Vec<String>) -> bool {
        for node in nodes {
            out.push(node.id.clone());
            if node.id == id || walk(&node.children, id, out) {
                return true;
            }
            out.pop();
        }
        false
    }
    let mut out = vec![];
    walk(roots, id, &mut out);
    out
}

pub fn labels(roots: &[TreeNode<String>], path: &[String]) -> Vec<String> {
    path.iter()
        .filter_map(|id| find(roots, id).map(|n| n.label.clone()))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    /// Segment at this depth.
    Crumb(usize),
    /// The folded middle: these depths.
    More(Vec<usize>),
}

/// (segment, x offset, width) with `SEP` between consecutive entries. The last entry is the
/// current node; its width may be cut to fit.
pub fn layout(labels: &[&str], width: u16) -> Vec<(Seg, u16, u16)> {
    let n = labels.len();
    if n == 0 || width == 0 {
        return vec![];
    }
    let w: Vec<u16> = labels.iter().map(|l| text_width(l)).collect();
    let sep = text_width(SEP);
    let span = |segs: &[u16]| segs.iter().sum::<u16>() + sep * (segs.len() as u16 - 1);
    let place = |segs: Vec<(Seg, u16)>| -> Vec<(Seg, u16, u16)> {
        let mut x = 0u16;
        let mut out = vec![];
        for (seg, sw) in segs {
            let shown = sw.min(width.saturating_sub(x));
            out.push((seg, x, shown));
            x = x.saturating_add(shown + sep);
        }
        out
    };
    if span(&w) <= width {
        return place((0..n).map(|i| (Seg::Crumb(i), w[i])).collect());
    }
    // Keep the first and as many trailing segments as fit; fold at least one in between.
    for keep in (1..n.saturating_sub(1)).rev() {
        let tail = n - keep;
        let mut widths = vec![w[0], 1];
        widths.extend(&w[tail..]);
        if span(&widths) <= width {
            let mut segs = vec![(Seg::Crumb(0), w[0]), (Seg::More((1..tail).collect()), 1)];
            segs.extend((tail..n).map(|i| (Seg::Crumb(i), w[i])));
            return place(segs);
        }
    }
    // Still too wide: fold everything but the current node, which is cut to fit.
    if n == 1 {
        return place(vec![(Seg::Crumb(0), w[0])]);
    }
    place(vec![
        (Seg::More((0..n - 1).collect()), 1),
        (Seg::Crumb(n - 1), w[n - 1]),
    ])
}
