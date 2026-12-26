// Source: Arc/arc-core/src/arc/math/geom/QuadTree.java
// Original authors: xSke and Anuke.
use super::Rect;

const BOTTOM_LEFT: usize = 0;
const BOTTOM_RIGHT: usize = 1;
const TOP_LEFT: usize = 2;
const TOP_RIGHT: usize = 3;
const QUERY_ORDER: [usize; 4] = [TOP_LEFT, TOP_RIGHT, BOTTOM_LEFT, BOTTOM_RIGHT];

/// Arc's quadtree stores object identities, not copied bounds. The caller
/// supplies each object's current hitbox for both partitioning and queries.
#[derive(Clone, Debug)]
pub struct QuadTree<T> {
    pub bounds: Rect,
    /// Equivalent to Arc Seq(false): removal swaps the final item into the hole.
    pub objects: Vec<T>,
    pub leaf: bool,
    pub total_objects: i32,
    children: Option<Box<[Self; 4]>>,
    fill_partitions: [Vec<T>; 4],
}

impl<T: Clone + PartialEq> QuadTree<T> {
    pub const MIN_NODE_SIZE: f32 = 10.0;
    pub const MAX_OBJECTS_PER_NODE: usize = 5;

    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            objects: Vec::new(),
            leaf: true,
            total_objects: 0,
            children: None,
            fill_partitions: std::array::from_fn(|_| Vec::new()),
        }
    }

    pub fn bottom_left(&self) -> Option<&Self> {
        self.children
            .as_ref()
            .map(|children| &children[BOTTOM_LEFT])
    }

    pub fn bottom_right(&self) -> Option<&Self> {
        self.children
            .as_ref()
            .map(|children| &children[BOTTOM_RIGHT])
    }

    pub fn top_left(&self) -> Option<&Self> {
        self.children.as_ref().map(|children| &children[TOP_LEFT])
    }

    pub fn top_right(&self) -> Option<&Self> {
        self.children.as_ref().map(|children| &children[TOP_RIGHT])
    }

    fn create_children(&mut self) {
        if self.children.is_none() {
            let width = self.bounds.width / 2.0;
            let height = self.bounds.height / 2.0;
            let x = self.bounds.x;
            let y = self.bounds.y;
            self.children = Some(Box::new([
                Self::new(Rect::new(x, y, width, height)),
                Self::new(Rect::new(x + width, y, width, height)),
                Self::new(Rect::new(x, y + height, width, height)),
                Self::new(Rect::new(x + width, y + height, width, height)),
            ]));
        }
    }

    fn fitting_child(&self, bounds: Rect) -> Option<usize> {
        let vertical_midpoint = self.bounds.x + self.bounds.width / 2.0;
        let horizontal_midpoint = self.bounds.y + self.bounds.height / 2.0;
        let top = bounds.y > horizontal_midpoint;
        let bottom =
            bounds.y < horizontal_midpoint && bounds.y + bounds.height < horizontal_midpoint;
        if bounds.x < vertical_midpoint && bounds.x + bounds.width < vertical_midpoint {
            if top {
                return Some(TOP_LEFT);
            } else if bottom {
                return Some(BOTTOM_LEFT);
            }
        } else if bounds.x > vertical_midpoint {
            if top {
                return Some(TOP_RIGHT);
            } else if bottom {
                return Some(BOTTOM_RIGHT);
            }
        }
        None
    }

    fn split(&mut self, hitbox: &mut impl FnMut(T) -> Rect) {
        if !self.leaf
            || self.bounds.width <= Self::MIN_NODE_SIZE
            || self.bounds.height <= Self::MIN_NODE_SIZE
        {
            return;
        }
        self.create_children();
        self.leaf = false;
        let mut index = 0;
        while index < self.objects.len() {
            let object = self.objects[index].clone();
            if let Some(child) = self.fitting_child(hitbox(object.clone())) {
                self.children.as_mut().unwrap()[child].insert(object, hitbox);
                self.objects.swap_remove(index);
            } else {
                index += 1;
            }
        }
    }

    fn unsplit(&mut self) {
        if self.leaf {
            return;
        }
        let children = self.children.as_mut().unwrap();
        // Unsplit uses BL, BR, TL, TR, unlike the query traversal order.
        for child in children.iter() {
            self.objects.extend_from_slice(&child.objects);
        }
        for child in children.iter_mut() {
            child.clear();
        }
        self.leaf = true;
    }

    pub fn insert(&mut self, object: T, hitbox: &mut impl FnMut(T) -> Rect) {
        if !self.bounds.overlaps(hitbox(object.clone())) {
            return;
        }
        self.total_objects += 1;
        if self.leaf && self.objects.len() + 1 > Self::MAX_OBJECTS_PER_NODE {
            self.split(hitbox);
        }
        if self.leaf {
            self.objects.push(object);
        } else {
            // split() may have queried other objects; Arc queries this object
            // again rather than using the original scratch Rect.
            if let Some(child) = self.fitting_child(hitbox(object.clone())) {
                self.children.as_mut().unwrap()[child].insert(object, hitbox);
            } else {
                self.objects.push(object);
            }
        }
    }

    /// Rebuilds with the source's single stable partition pass. Unlike insert,
    /// fill does not reject objects whose hitboxes lie outside this node.
    pub fn fill(&mut self, objects: &[T], hitbox: &mut impl FnMut(T) -> Rect) {
        self.clear();
        self.total_objects = objects.len() as i32;
        if objects.len() <= Self::MAX_OBJECTS_PER_NODE
            || self.bounds.width <= Self::MIN_NODE_SIZE
            || self.bounds.height <= Self::MIN_NODE_SIZE
        {
            self.objects.extend_from_slice(objects);
            return;
        }
        self.create_children();
        self.leaf = false;
        for partition in &mut self.fill_partitions {
            partition.clear();
        }
        for object in objects {
            if let Some(child) = self.fitting_child(hitbox(object.clone())) {
                self.fill_partitions[child].push(object.clone());
            } else {
                self.objects.push(object.clone());
            }
        }
        let children = self.children.as_mut().unwrap();
        for (child, partition) in children.iter_mut().zip(&self.fill_partitions) {
            child.fill(partition, hitbox);
        }
    }

    pub fn remove(&mut self, object: T, hitbox: &mut impl FnMut(T) -> Rect) -> bool {
        let removed = if self.leaf {
            self.remove_local(object)
        } else {
            let removed = if let Some(child) = self.fitting_child(hitbox(object.clone())) {
                self.children.as_mut().unwrap()[child].remove(object, hitbox)
            } else {
                self.remove_local(object)
            };
            // The source tests the total before decrementing and even when the
            // requested object was not found. Do not replace with a new policy.
            if self.total_objects <= Self::MAX_OBJECTS_PER_NODE as i32 {
                self.unsplit();
            }
            removed
        };
        if removed {
            self.total_objects -= 1;
        }
        removed
    }

    fn remove_local(&mut self, object: T) -> bool {
        if let Some(index) = self.objects.iter().position(|value| value == &object) {
            self.objects.swap_remove(index);
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.objects.clear();
        self.total_objects = 0;
        if !self.leaf {
            let children = self.children.as_mut().unwrap();
            for index in QUERY_ORDER {
                children[index].clear();
            }
        }
        self.leaf = true;
    }

    /// Exact intersect order: top-left, top-right, bottom-left, bottom-right,
    /// followed by objects stored at this node. Each hitbox is read live.
    pub fn intersect_each(
        &self,
        rectangle: Rect,
        hitbox: &mut impl FnMut(T) -> Rect,
        output: &mut impl FnMut(T),
    ) {
        self.intersect_any(rectangle, hitbox, &mut |object| {
            output(object);
            false
        });
    }

    /// Traverses candidate identities in intersect order without reading their
    /// hitboxes. Borrow-split canonical stores must perform the original live
    /// hitbox overlap check in the callback; this is not an exact query itself.
    pub fn intersect_candidates(&self, rectangle: Rect, output: &mut impl FnMut(T)) {
        if !self.leaf {
            let children = self.children.as_ref().unwrap();
            for index in QUERY_ORDER {
                let child = &children[index];
                if child.bounds.overlaps(rectangle) {
                    child.intersect_candidates(rectangle, output);
                }
            }
        }
        for object in &self.objects {
            output(object.clone());
        }
    }

    /// Equivalent to the Boolf overload: stop immediately on the first true
    /// callback without visiting or looking up any remaining objects.
    pub fn intersect_any(
        &self,
        rectangle: Rect,
        hitbox: &mut impl FnMut(T) -> Rect,
        output: &mut impl FnMut(T) -> bool,
    ) -> bool {
        if !self.leaf {
            let children = self.children.as_ref().unwrap();
            for index in QUERY_ORDER {
                let child = &children[index];
                if child.bounds.overlaps(rectangle)
                    && child.intersect_any(rectangle, hitbox, output)
                {
                    return true;
                }
            }
        }
        for object in &self.objects {
            if hitbox(object.clone()).overlaps(rectangle) && output(object.clone()) {
                return true;
            }
        }
        false
    }

    pub fn intersect(&self, rectangle: Rect, hitbox: &mut impl FnMut(T) -> Rect) -> Vec<T> {
        let mut output = Vec::new();
        self.intersect_into(rectangle, hitbox, &mut output);
        output
    }

    /// Appends like Arc's Seq overload; existing output elements are retained.
    pub fn intersect_into(
        &self,
        rectangle: Rect,
        hitbox: &mut impl FnMut(T) -> Rect,
        output: &mut Vec<T>,
    ) {
        self.intersect_each(rectangle, hitbox, &mut |object| output.push(object));
    }

    pub fn find(
        &self,
        rectangle: Rect,
        hitbox: &mut impl FnMut(T) -> Rect,
        predicate: &mut impl FnMut(T) -> bool,
    ) -> Option<T> {
        let mut result = None;
        self.intersect_any(rectangle, hitbox, &mut |object| {
            if predicate(object.clone()) {
                result = Some(object);
                true
            } else {
                false
            }
        });
        result
    }

    pub fn any(&self, rectangle: Rect, hitbox: &mut impl FnMut(T) -> Rect) -> bool {
        self.intersect_any(rectangle, hitbox, &mut |_| true)
    }

    /// Unlike intersection queries, getObjects emits the parent objects first.
    pub fn get_objects(&self, output: &mut Vec<T>) {
        output.extend_from_slice(&self.objects);
        if !self.leaf {
            let children = self.children.as_ref().unwrap();
            for index in QUERY_ORDER {
                children[index].get_objects(output);
            }
        }
    }
}
