// Source: core/src/mindustry/ui/layout/TreeLayout.java
pub type NodeId = usize;

pub trait TreeLayout {
    fn layout(&mut self, tree: &mut Tree, root: NodeId);
}

/// Arena indices retain the parent/thread/ancestor graph of the Java scene nodes.
#[derive(Clone, Debug)]
pub struct TreeNode {
    pub width: f32,
    pub height: f32,
    pub x: f32,
    pub y: f32,
    pub children: Vec<NodeId>,
    pub parent: Option<NodeId>,
    pub mode: f32,
    pub prelim: f32,
    pub change: f32,
    pub shift: f32,
    pub cached_width: f32,
    pub number: i32,
    pub leaves: i32,
    pub thread: Option<NodeId>,
    pub ancestor: Option<NodeId>,
}

impl TreeNode {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            x: 0.0,
            y: 0.0,
            children: Vec::new(),
            parent: None,
            mode: 0.0,
            prelim: 0.0,
            change: 0.0,
            shift: 0.0,
            cached_width: -1.0,
            number: -1,
            leaves: 0,
            thread: None,
            ancestor: None,
        }
    }
    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }
}

#[derive(Default)]
pub struct Tree {
    pub nodes: Vec<TreeNode>,
}

impl Tree {
    pub fn add(&mut self, node: TreeNode) -> NodeId {
        let id = self.nodes.len();
        self.nodes.push(node);
        id
    }
    pub fn add_child(&mut self, parent: NodeId, child: NodeId) {
        self.nodes[parent].children.push(child);
        self.nodes[child].parent = Some(parent);
    }
    pub fn calc_width(&mut self, id: NodeId) -> f32 {
        if self.nodes[id].cached_width > 0.0 {
            return self.nodes[id].cached_width;
        }
        let mut children_width = 0.0;
        for child in self.nodes[id].children.clone() {
            children_width += self.calc_width(child);
        }
        let width = self.nodes[id].width.max(children_width);
        self.nodes[id].cached_width = width;
        width
    }
}
