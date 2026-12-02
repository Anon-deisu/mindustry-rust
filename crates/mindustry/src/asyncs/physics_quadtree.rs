// Source: Arc/arc-core/src/arc/math/geom/QuadTree.java
//! Physics specialization of the pinned Arc bulk-fill and intersection routines.
use super::physics_process::PhysicsBody;
use crate::arc::math::Rect;

pub(super) struct PhysicsQuadTree {
    bounds: Rect,
    objects: Vec<usize>,
    children: Option<Box<[PhysicsQuadTree; 4]>>,
    partitions: [Vec<usize>; 4],
    leaf: bool,
}

impl PhysicsQuadTree {
    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            objects: Vec::new(),
            children: None,
            partitions: std::array::from_fn(|_| Vec::new()),
            leaf: true,
        }
    }

    fn clear(&mut self) {
        self.objects.clear();
        if !self.leaf {
            for child in self.children.as_mut().unwrap().iter_mut() {
                child.clear();
            }
        }
        self.leaf = true;
    }

    pub fn fill(&mut self, bodies: &[PhysicsBody]) {
        let indices: Vec<_> = (0..bodies.len()).collect();
        self.fill_indices(&indices, bodies);
    }

    fn fill_indices(&mut self, indices: &[usize], bodies: &[PhysicsBody]) {
        self.clear();
        if indices.len() <= 5 || self.bounds.width <= 10.0 || self.bounds.height <= 10.0 {
            self.objects.extend_from_slice(indices);
            return;
        }
        if self.children.is_none() {
            let width = self.bounds.width / 2.0;
            let height = self.bounds.height / 2.0;
            self.children = Some(Box::new([
                Self::new(Rect::new(self.bounds.x, self.bounds.y, width, height)),
                Self::new(Rect::new(
                    self.bounds.x + width,
                    self.bounds.y,
                    width,
                    height,
                )),
                Self::new(Rect::new(
                    self.bounds.x,
                    self.bounds.y + height,
                    width,
                    height,
                )),
                Self::new(Rect::new(
                    self.bounds.x + width,
                    self.bounds.y + height,
                    width,
                    height,
                )),
            ]));
        }
        self.leaf = false;
        for partition in &mut self.partitions {
            partition.clear();
        }
        for &index in indices {
            if let Some(child) = self.fitting_child(bodies[index].hitbox()) {
                self.partitions[child].push(index);
            } else {
                self.objects.push(index);
            }
        }
        for (child, partition) in self
            .children
            .as_mut()
            .unwrap()
            .iter_mut()
            .zip(&self.partitions)
        {
            child.fill_indices(partition, bodies);
        }
    }

    fn fitting_child(&self, bounds: Rect) -> Option<usize> {
        let vertical = self.bounds.x + self.bounds.width / 2.0;
        let horizontal = self.bounds.y + self.bounds.height / 2.0;
        let top = bounds.y > horizontal;
        let bottom = bounds.y < horizontal && bounds.y + bounds.height < horizontal;
        if bounds.x < vertical && bounds.x + bounds.width < vertical {
            if top {
                return Some(2);
            }
            if bottom {
                return Some(0);
            }
        } else if bounds.x > vertical {
            if top {
                return Some(3);
            }
            if bottom {
                return Some(1);
            }
        }
        None
    }

    pub fn intersect(&self, area: Rect, bodies: &[PhysicsBody], out: &mut Vec<usize>) {
        if !self.leaf {
            let children = self.children.as_ref().unwrap();
            // Arc visits top-left, top-right, bottom-left, bottom-right.
            for index in [2, 3, 0, 1] {
                if children[index].bounds.overlaps(area) {
                    children[index].intersect(area, bodies, out);
                }
            }
        }
        for &index in &self.objects {
            if bodies[index].hitbox().overlaps(area) {
                out.push(index);
            }
        }
    }
}
