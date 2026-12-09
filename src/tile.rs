//! Tiling workspace: a binary split tree (pattern from herdr `src/layout.rs`).
//! Pure data + pure geometry; no terminal types beyond `Rect`.

use ratatui::layout::Rect;

pub type PaneId = u32;

/// `Cols` = children side by side (vertical divider); `Rows` = stacked (horizontal divider).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Cols,
    Rows,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Leaf(PaneId),
    Split {
        axis: Axis,
        ratio: f32,
        a: Box<Node>,
        b: Box<Node>,
    },
}

/// Path from the root to a split: `false` = first child, `true` = second.
pub type SplitPath = Vec<bool>;

/// Smallest pane extent (cols or rows) a drag or keyboard resize may produce.
pub const MIN_PANE: u16 = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct Divider {
    pub path: SplitPath,
    pub axis: Axis,
    /// The one-cell line drawn between the two children.
    pub rect: Rect,
    /// The area the split divides; drag math is relative to it.
    pub parent: Rect,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tiles {
    pub panes: Vec<(PaneId, Rect)>,
    pub dividers: Vec<Divider>,
}

/// Split `area` along `axis`; the divider takes exactly one cell between the children.
pub fn split_rect(area: Rect, axis: Axis, ratio: f32) -> (Rect, Rect, Rect) {
    let extent = match axis {
        Axis::Cols => area.width,
        Axis::Rows => area.height,
    };
    if extent == 0 {
        return (area, Rect::default(), Rect::default());
    }
    let avail = extent - 1;
    let first = ((f32::from(avail) * ratio).round() as u16).min(avail);
    let second = avail - first;
    match axis {
        Axis::Cols => (
            Rect::new(area.x, area.y, first, area.height),
            Rect::new(area.x + first, area.y, 1, area.height),
            Rect::new(area.x + first + 1, area.y, second, area.height),
        ),
        Axis::Rows => (
            Rect::new(area.x, area.y, area.width, first),
            Rect::new(area.x, area.y + first, area.width, 1),
            Rect::new(area.x, area.y + first + 1, area.width, second),
        ),
    }
}

pub fn layout(root: &Node, area: Rect) -> Tiles {
    let mut tiles = Tiles::default();
    walk(root, area, &mut Vec::new(), &mut tiles);
    tiles
}

fn walk(node: &Node, area: Rect, path: &mut SplitPath, out: &mut Tiles) {
    match node {
        Node::Leaf(id) => out.panes.push((*id, area)),
        Node::Split { axis, ratio, a, b } => {
            let (ra, div, rb) = split_rect(area, *axis, *ratio);
            out.dividers.push(Divider {
                path: path.clone(),
                axis: *axis,
                rect: div,
                parent: area,
            });
            path.push(false);
            walk(a, ra, path, out);
            path.pop();
            path.push(true);
            walk(b, rb, path, out);
            path.pop();
        }
    }
}

/// Ratio that puts the divider under the pointer, clamped so both children keep `MIN_PANE`.
pub fn ratio_at_pointer(div: &Divider, column: u16, row: u16) -> f32 {
    let (origin, extent, at) = match div.axis {
        Axis::Cols => (div.parent.x, div.parent.width, column),
        Axis::Rows => (div.parent.y, div.parent.height, row),
    };
    let avail = extent.saturating_sub(1);
    if avail == 0 {
        return 0.5;
    }
    let offset = at.saturating_sub(origin).min(avail);
    let offset = if avail >= MIN_PANE * 2 {
        offset.clamp(MIN_PANE, avail - MIN_PANE)
    } else {
        avail / 2
    };
    f32::from(offset) / f32::from(avail)
}

impl Node {
    pub fn leaves(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect(&self, out: &mut Vec<PaneId>) {
        match self {
            Node::Leaf(id) => out.push(*id),
            Node::Split { a, b, .. } => {
                a.collect(out);
                b.collect(out);
            }
        }
    }

    /// Path of splits leading to `target`, or `None` when absent.
    pub fn path_to(&self, target: PaneId) -> Option<SplitPath> {
        match self {
            Node::Leaf(id) => (*id == target).then(Vec::new),
            Node::Split { a, b, .. } => {
                if let Some(mut p) = a.path_to(target) {
                    p.insert(0, false);
                    Some(p)
                } else {
                    let mut p = b.path_to(target)?;
                    p.insert(0, true);
                    Some(p)
                }
            }
        }
    }

    pub fn at_mut(&mut self, path: &[bool]) -> Option<&mut Node> {
        let Some((first, rest)) = path.split_first() else {
            return Some(self);
        };
        match self {
            Node::Leaf(_) => None,
            Node::Split { a, b, .. } => if *first { b } else { a }.at_mut(rest),
        }
    }

    pub fn at(&self, path: &[bool]) -> Option<&Node> {
        let Some((first, rest)) = path.split_first() else {
            return Some(self);
        };
        match self {
            Node::Leaf(_) => None,
            Node::Split { a, b, .. } => if *first { b } else { a }.at(rest),
        }
    }

    /// Replace leaf `target` with a split of `target` and `new_id` (new pane second).
    pub fn split(&mut self, target: PaneId, axis: Axis, new_id: PaneId) -> bool {
        let Some(path) = self.path_to(target) else {
            return false;
        };
        let Some(node) = self.at_mut(&path) else {
            return false;
        };
        *node = Node::Split {
            axis,
            ratio: 0.5,
            a: Box::new(Node::Leaf(target)),
            b: Box::new(Node::Leaf(new_id)),
        };
        true
    }

    /// Remove leaf `target`; its sibling takes the parent's place. The last pane stays.
    pub fn remove(&mut self, target: PaneId) -> bool {
        let Some(path) = self.path_to(target) else {
            return false;
        };
        let Some((last, parent_path)) = path.split_last() else {
            return false;
        };
        let Some(parent) = self.at_mut(parent_path) else {
            return false;
        };
        if let Node::Split { a, b, .. } = parent {
            let survivor = if *last { a } else { b };
            *parent = std::mem::replace(survivor.as_mut(), Node::Leaf(0));
            return true;
        }
        false
    }

    pub fn set_ratio(&mut self, path: &[bool], value: f32) {
        if let Some(Node::Split { ratio, .. }) = self.at_mut(path) {
            *ratio = value.clamp(0.05, 0.95);
        }
    }

    pub fn ratio(&self, path: &[bool]) -> Option<f32> {
        match self.at(path)? {
            Node::Split { ratio, .. } => Some(*ratio),
            Node::Leaf(_) => None,
        }
    }

    pub fn flip(&mut self, path: &[bool]) {
        if let Some(Node::Split { axis, .. }) = self.at_mut(path) {
            *axis = match axis {
                Axis::Cols => Axis::Rows,
                Axis::Rows => Axis::Cols,
            };
        }
    }

    pub fn swap(&mut self, path: &[bool]) {
        if let Some(Node::Split { a, b, ratio, .. }) = self.at_mut(path) {
            std::mem::swap(a, b);
            *ratio = 1.0 - *ratio;
        }
    }
}

/// Preset layouts offered by the layout dialog (VS Code / omarchy style).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Single,
    TwoCols,
    TwoRows,
    MainStack,
    Grid,
    ThreeCols,
}

impl Preset {
    pub const ALL: [Preset; 6] = [
        Preset::Single,
        Preset::TwoCols,
        Preset::TwoRows,
        Preset::MainStack,
        Preset::Grid,
        Preset::ThreeCols,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Single => "Single pane",
            Preset::TwoCols => "Two columns",
            Preset::TwoRows => "Two rows",
            Preset::MainStack => "Main + stack",
            Preset::Grid => "Grid 2×2",
            Preset::ThreeCols => "Three columns",
        }
    }

    pub fn slots(self) -> usize {
        match self {
            Preset::Single => 1,
            Preset::TwoCols | Preset::TwoRows => 2,
            Preset::MainStack | Preset::ThreeCols => 3,
            Preset::Grid => 4,
        }
    }

    /// Build the tree, filling slots with `ids` in order (callers keep pane identity, C9).
    pub fn build(self, ids: &[PaneId]) -> Node {
        let l = |i: usize| Box::new(Node::Leaf(ids[i]));
        let s = |axis, ratio, a, b| Node::Split { axis, ratio, a, b };
        match self {
            Preset::Single => Node::Leaf(ids[0]),
            Preset::TwoCols => s(Axis::Cols, 0.5, l(0), l(1)),
            Preset::TwoRows => s(Axis::Rows, 0.5, l(0), l(1)),
            Preset::MainStack => s(
                Axis::Cols,
                0.6,
                l(0),
                Box::new(s(Axis::Rows, 0.5, l(1), l(2))),
            ),
            Preset::Grid => s(
                Axis::Rows,
                0.5,
                Box::new(s(Axis::Cols, 0.5, l(0), l(1))),
                Box::new(s(Axis::Cols, 0.5, l(2), l(3))),
            ),
            Preset::ThreeCols => s(
                Axis::Cols,
                1.0 / 3.0,
                l(0),
                Box::new(s(Axis::Cols, 0.5, l(1), l(2))),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_rect_shares_one_divider_and_never_overflows() {
        let (a, d, b) = split_rect(Rect::new(0, 0, 11, 5), Axis::Cols, 0.5);
        assert_eq!((a.width, d, b.x, b.width), (5, Rect::new(5, 0, 1, 5), 6, 5));
        let (a, d, b) = split_rect(Rect::new(0, 0, 0, 0), Axis::Rows, 0.5);
        assert!(a.is_empty() && d.is_empty() && b.is_empty());
        let (a, _, b) = split_rect(Rect::new(0, 0, 1, 1), Axis::Cols, 1.0);
        assert_eq!((a.width, b.width), (0, 0));
    }

    #[test]
    fn layout_covers_area_without_overlap() {
        let area = Rect::new(0, 0, 80, 23);
        let tiles = layout(&Preset::Grid.build(&[1, 2, 3, 4]), area);
        assert_eq!(tiles.panes.len(), 4);
        assert_eq!(tiles.dividers.len(), 3);
        let cells: u32 = tiles
            .panes
            .iter()
            .map(|(_, r)| r.area())
            .chain(tiles.dividers.iter().map(|d| d.rect.area()))
            .sum();
        // The child row dividers sit inside the halves, so the sum is exact.
        assert_eq!(cells, area.area());
    }

    #[test]
    fn every_preset_sums_to_the_area_at_several_sizes() {
        for preset in Preset::ALL {
            let ids: Vec<PaneId> = (1..=preset.slots() as PaneId).collect();
            for (w, h) in [(80, 23), (41, 10), (24, 5), (7, 3)] {
                let area = Rect::new(3, 2, w, h);
                let tiles = layout(&preset.build(&ids), area);
                let cells: u32 = tiles
                    .panes
                    .iter()
                    .map(|(_, r)| r.area())
                    .chain(tiles.dividers.iter().map(|d| d.rect.area()))
                    .sum();
                assert_eq!(cells, area.area(), "{preset:?} at {w}x{h}");
                for (_, r) in &tiles.panes {
                    assert!(
                        area.contains(r.as_position()) || r.is_empty(),
                        "{preset:?} {r:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn drag_ratio_respects_min_pane() {
        let tiles = layout(&Preset::TwoCols.build(&[1, 2]), Rect::new(10, 0, 41, 10));
        let d = &tiles.dividers[0];
        assert_eq!(ratio_at_pointer(d, 30, 0), 0.5);
        let r = ratio_at_pointer(d, 0, 0);
        assert_eq!(split_rect(d.parent, d.axis, r).0.width, MIN_PANE);
        let r = ratio_at_pointer(d, 200, 0);
        assert_eq!(split_rect(d.parent, d.axis, r).2.width, MIN_PANE);
    }

    #[test]
    fn split_and_remove_keep_identity() {
        let mut root = Node::Leaf(1);
        assert!(root.split(1, Axis::Cols, 2));
        assert!(root.split(2, Axis::Rows, 3));
        assert_eq!(root.leaves(), vec![1, 2, 3]);
        assert_eq!(root.path_to(3), Some(vec![true, true]));
        assert!(root.remove(2));
        assert_eq!(root.leaves(), vec![1, 3]);
        assert!(root.remove(1));
        assert_eq!(root, Node::Leaf(3));
        assert!(!root.remove(3), "last pane stays");
    }
}
