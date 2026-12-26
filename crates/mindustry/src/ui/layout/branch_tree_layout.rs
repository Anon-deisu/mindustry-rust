// Source: core/src/mindustry/ui/layout/BranchTreeLayout.java
use super::tree_layout::{NodeId, Tree, TreeLayout};
use crate::ui::element::Bounds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeLocation {
    Top,
    Left,
    Bottom,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeAlignment {
    Center,
    TowardsRoot,
    AwayFromRoot,
}

/// Buchheim/Walker layout used by the original research trees.
pub struct BranchTreeLayout {
    pub root_location: TreeLocation,
    pub alignment: TreeAlignment,
    pub gap_between_levels: f32,
    pub gap_between_nodes: f32,
    size_of_level: Vec<f32>,
    bounds_left: f32,
    bounds_right: f32,
    bounds_top: f32,
    bounds_bottom: f32,
}

impl Default for BranchTreeLayout {
    fn default() -> Self {
        Self {
            root_location: TreeLocation::Top,
            alignment: TreeAlignment::AwayFromRoot,
            gap_between_levels: 10.0,
            gap_between_nodes: 10.0,
            size_of_level: Vec::new(),
            bounds_left: f32::MAX,
            // Initialize max bounds below every valid coordinate.  A tiny
            // positive value clips layouts whose nodes are entirely left of 0.
            bounds_right: f32::MIN,
            bounds_top: f32::MAX,
            bounds_bottom: f32::MIN,
        }
    }
}

impl TreeLayout for BranchTreeLayout {
    fn layout(&mut self, tree: &mut Tree, root: NodeId) {
        self.first_walk(tree, root, None);
        self.calc_size_of_levels(tree, root, 0);
        self.second_walk(tree, root, -tree.nodes[root].prelim, 0, 0.0);
    }
}

impl BranchTreeLayout {
    fn level_change_in_y_axis(&self) -> bool {
        matches!(self.root_location, TreeLocation::Top | TreeLocation::Bottom)
    }
    fn level_change_sign(&self) -> f32 {
        if matches!(
            self.root_location,
            TreeLocation::Bottom | TreeLocation::Right
        ) {
            -1.0
        } else {
            1.0
        }
    }
    fn node_thickness(&self, tree: &mut Tree, node: NodeId) -> f32 {
        if self.level_change_in_y_axis() {
            tree.nodes[node].height
        } else {
            tree.calc_width(node)
        }
    }
    fn node_size(&self, tree: &mut Tree, node: NodeId) -> f32 {
        if self.level_change_in_y_axis() {
            tree.calc_width(node)
        } else {
            tree.nodes[node].height
        }
    }
    pub fn bounds(&self) -> Bounds {
        Bounds::new(
            self.bounds_left,
            self.bounds_bottom,
            self.bounds_right - self.bounds_left,
            self.bounds_top - self.bounds_bottom,
        )
    }
    pub fn level_count(&self) -> usize {
        self.size_of_level.len()
    }
    pub fn size_of_level(&self, level: usize) -> f32 {
        self.size_of_level[level]
    }
    pub fn gap_between_nodes(&self, _a: NodeId, _b: NodeId) -> f32 {
        self.gap_between_nodes
    }

    fn update_bounds(&mut self, tree: &Tree, node: NodeId, x: f32, y: f32) {
        let node = &tree.nodes[node];
        self.bounds_left = self.bounds_left.min(x - node.width / 2.0);
        self.bounds_right = self.bounds_right.max(x + node.width / 2.0);
        self.bounds_top = self.bounds_top.min(y - node.height / 2.0);
        self.bounds_bottom = self.bounds_bottom.max(y + node.height / 2.0);
    }
    fn calc_size_of_levels(&mut self, tree: &mut Tree, node: NodeId, level: usize) {
        if self.size_of_level.len() <= level {
            self.size_of_level.push(0.0);
        }
        let size = self.node_thickness(tree, node);
        if self.size_of_level[level] < size {
            self.size_of_level[level] = size;
        }
        for child in tree.nodes[node].children.clone() {
            self.calc_size_of_levels(tree, child, level + 1);
        }
    }
    fn distance(&self, tree: &mut Tree, v: NodeId, w: NodeId) -> f32 {
        (self.node_size(tree, v) + self.node_size(tree, w)) / 2.0 + self.gap_between_nodes(v, w)
    }
    fn next_left(tree: &Tree, node: NodeId) -> Option<NodeId> {
        if tree.nodes[node].is_leaf() {
            tree.nodes[node].thread
        } else {
            Some(tree.nodes[node].children[0])
        }
    }
    fn next_right(tree: &Tree, node: NodeId) -> Option<NodeId> {
        if tree.nodes[node].is_leaf() {
            tree.nodes[node].thread
        } else {
            tree.nodes[node].children.last().copied()
        }
    }
    fn number(tree: &mut Tree, node: NodeId, parent: NodeId) -> i32 {
        if tree.nodes[node].number == -1 {
            for (index, child) in tree.nodes[parent].children.clone().into_iter().enumerate() {
                tree.nodes[child].number = index as i32 + 1;
            }
        }
        tree.nodes[node].number
    }
    fn ancestor(
        tree: &Tree,
        inner_minus: NodeId,
        parent: NodeId,
        default_ancestor: NodeId,
    ) -> NodeId {
        let ancestor = tree.nodes[inner_minus].ancestor.unwrap_or(inner_minus);
        if tree.nodes[ancestor].parent == Some(parent) {
            ancestor
        } else {
            default_ancestor
        }
    }
    fn move_subtree(tree: &mut Tree, minus: NodeId, plus: NodeId, parent: NodeId, shift: f32) {
        let subtrees =
            (Self::number(tree, plus, parent) - Self::number(tree, minus, parent)) as f32;
        tree.nodes[plus].change -= shift / subtrees;
        tree.nodes[plus].shift += shift;
        tree.nodes[minus].change += shift / subtrees;
        tree.nodes[plus].prelim += shift;
        tree.nodes[plus].mode += shift;
    }

    fn apportion(
        &self,
        tree: &mut Tree,
        v: NodeId,
        mut default_ancestor: NodeId,
        left_sibling: Option<NodeId>,
        parent: NodeId,
    ) -> NodeId {
        let Some(mut inner_minus) = left_sibling else {
            return default_ancestor;
        };
        let mut outer_plus = v;
        let mut inner_plus = v;
        let mut outer_minus = tree.nodes[parent].children[0];
        let mut inner_plus_sum = tree.nodes[inner_plus].mode;
        let mut outer_plus_sum = tree.nodes[outer_plus].mode;
        let mut inner_minus_sum = tree.nodes[inner_minus].mode;
        let mut outer_minus_sum = tree.nodes[outer_minus].mode;
        let mut right_inner_minus = Self::next_right(tree, inner_minus);
        let mut left_inner_plus = Self::next_left(tree, inner_plus);
        while let (Some(right), Some(left)) = (right_inner_minus, left_inner_plus) {
            inner_minus = right;
            inner_plus = left;
            outer_minus = Self::next_left(tree, outer_minus).unwrap();
            outer_plus = Self::next_right(tree, outer_plus).unwrap();
            tree.nodes[outer_plus].ancestor = Some(v);
            let shift = tree.nodes[inner_minus].prelim + inner_minus_sum
                - (tree.nodes[inner_plus].prelim + inner_plus_sum)
                + self.distance(tree, inner_minus, inner_plus);
            if shift > 0.0 {
                let ancestor = Self::ancestor(tree, inner_minus, parent, default_ancestor);
                Self::move_subtree(tree, ancestor, v, parent, shift);
                inner_plus_sum += shift;
                outer_plus_sum += shift;
            }
            inner_minus_sum += tree.nodes[inner_minus].mode;
            inner_plus_sum += tree.nodes[inner_plus].mode;
            outer_minus_sum += tree.nodes[outer_minus].mode;
            outer_plus_sum += tree.nodes[outer_plus].mode;
            right_inner_minus = Self::next_right(tree, inner_minus);
            left_inner_plus = Self::next_left(tree, inner_plus);
        }
        if right_inner_minus.is_some() && Self::next_right(tree, outer_plus).is_none() {
            tree.nodes[outer_plus].thread = right_inner_minus;
            tree.nodes[outer_plus].mode += inner_minus_sum - outer_plus_sum;
        }
        if left_inner_plus.is_some() && Self::next_left(tree, outer_minus).is_none() {
            tree.nodes[outer_minus].thread = left_inner_plus;
            tree.nodes[outer_minus].mode += inner_plus_sum - outer_minus_sum;
            default_ancestor = v;
        }
        default_ancestor
    }

    fn execute_shifts(tree: &mut Tree, v: NodeId) {
        let mut shift = 0.0;
        let mut change = 0.0;
        for child in tree.nodes[v].children.clone().into_iter().rev() {
            change += tree.nodes[child].change;
            tree.nodes[child].prelim += shift;
            tree.nodes[child].mode += shift;
            shift += tree.nodes[child].shift + change;
        }
    }
    fn first_walk(&self, tree: &mut Tree, v: NodeId, left_sibling: Option<NodeId>) {
        if tree.nodes[v].is_leaf() {
            if let Some(left) = left_sibling {
                tree.nodes[v].prelim = tree.nodes[left].prelim + self.distance(tree, v, left);
            }
        } else {
            let children = tree.nodes[v].children.clone();
            let mut default_ancestor = children[0];
            let mut previous_child = None;
            for child in children.iter().copied() {
                self.first_walk(tree, child, previous_child);
                default_ancestor = self.apportion(tree, child, default_ancestor, previous_child, v);
                previous_child = Some(child);
            }
            Self::execute_shifts(tree, v);
            let midpoint = (tree.nodes[children[0]].prelim
                + tree.nodes[*children.last().unwrap()].prelim)
                / 2.0;
            if let Some(left) = left_sibling {
                tree.nodes[v].prelim = tree.nodes[left].prelim + self.distance(tree, v, left);
                tree.nodes[v].mode = tree.nodes[v].prelim - midpoint;
            } else {
                tree.nodes[v].prelim = midpoint;
            }
        }
    }
    fn second_walk(&mut self, tree: &mut Tree, v: NodeId, m: f32, level: usize, level_start: f32) {
        let sign = self.level_change_sign();
        let level_size = self.size_of_level(level);
        let mut x = tree.nodes[v].prelim + m;
        let mut y = match self.alignment {
            TreeAlignment::Center => level_start + sign * (level_size / 2.0),
            TreeAlignment::TowardsRoot => level_start + sign * (self.node_thickness(tree, v) / 2.0),
            TreeAlignment::AwayFromRoot => {
                level_start + level_size - sign * (self.node_thickness(tree, v) / 2.0)
            }
        };
        if !self.level_change_in_y_axis() {
            std::mem::swap(&mut x, &mut y);
        }
        tree.nodes[v].x = x;
        tree.nodes[v].y = y;
        self.update_bounds(tree, v, x, y);
        let next_level_start = level_start + (level_size + self.gap_between_levels) * sign;
        for child in tree.nodes[v].children.clone() {
            self.second_walk(
                tree,
                child,
                m + tree.nodes[v].mode,
                level + 1,
                next_level_start,
            );
        }
    }
}
