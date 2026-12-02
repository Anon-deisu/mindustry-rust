// Source: core/src/mindustry/ui/layout/RadialTreeLayout.java
use super::tree_layout::{NodeId, Tree, TreeLayout};
use crate::arc::math::Mathf;
use std::collections::{BTreeSet, VecDeque};

#[derive(Default)]
pub struct RadialTreeLayout {
    pub start_radius: f32,
    pub delta: f32,
}

impl TreeLayout for RadialTreeLayout {
    fn layout(&mut self, tree: &mut Tree, root: NodeId) {
        self.start_radius = tree.nodes[root].height * 2.4;
        self.delta = tree.nodes[root].height * 20.4;
        let (_, all) = Self::bfs(tree, root, true);
        for node in all {
            tree.nodes[node].leaves = Self::bfs(tree, node, false).0;
        }
        self.radialize(tree, root, self.start_radius, 0.0, 360.0);
    }
}

impl RadialTreeLayout {
    fn radialize(&self, tree: &mut Tree, root: NodeId, radius: f32, from: f32, to: f32) {
        let mut angle = from;
        for child in tree.nodes[root].children.clone() {
            let next_angle = angle
                + tree.nodes[child].leaves as f32 / tree.nodes[root].leaves as f32 * (to - from);
            let radians = (angle + next_angle) / 2.0 * Mathf::DEG_RAD;
            tree.nodes[child].x = radius * Mathf::cos(radians);
            tree.nodes[child].y = radius * Mathf::sin(radians);
            if !tree.nodes[child].children.is_empty() {
                self.radialize(tree, child, radius + self.delta, angle, next_angle);
            }
            angle = next_angle;
        }
    }

    fn bfs(tree: &mut Tree, node: NodeId, assign: bool) -> (i32, BTreeSet<NodeId>) {
        let mut visited = BTreeSet::from([node]);
        let mut queue = VecDeque::from([node]);
        if assign {
            tree.nodes[node].number = 0;
        }
        let mut leaves = 0;
        while let Some(current) = queue.pop_front() {
            if tree.nodes[current].children.is_empty() {
                leaves += 1;
            }
            for child in tree.nodes[current].children.clone() {
                if assign {
                    tree.nodes[child].number = tree.nodes[current].number + 1;
                }
                if visited.insert(child) {
                    queue.push_back(child);
                }
            }
        }
        (leaves, visited)
    }
}
