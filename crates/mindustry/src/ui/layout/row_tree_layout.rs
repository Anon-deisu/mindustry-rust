// Source: core/src/mindustry/ui/layout/RowTreeLayout.java
use super::tree_layout::{NodeId, Tree, TreeLayout};

#[derive(Default)]
pub struct RowTreeLayout;

impl TreeLayout for RowTreeLayout {
    fn layout(&mut self, tree: &mut Tree, root: NodeId) {
        Self::walk(tree, root, 0, &mut Vec::new());
    }
}

impl RowTreeLayout {
    fn walk(tree: &mut Tree, node: NodeId, depth: usize, nexts: &mut Vec<i32>) {
        let size = tree.nodes[node].height * 5.0;
        if nexts.len() < depth + 1 {
            nexts.resize(depth + 1, 0);
        }
        tree.nodes[node].x = size * nexts[depth] as f32;
        tree.nodes[node].y = size * depth as f32;
        nexts[depth] += 1;
        for child in tree.nodes[node].children.clone() {
            Self::walk(tree, child, depth + 1, nexts);
        }
    }
}
