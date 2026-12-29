// Source: core/src/mindustry/ai/UnitGroup.java
use super::control_pathfinder::{ControlPathGrid, ControlPathfinder, PathDebugTask};
use crate::{
    arc::math::{Mathf, Rect, Vec2},
    core::World,
    entities::{unit_ref::UnitRef, unit_world::UnitWorld},
};
use std::{cell::RefCell, rc::Rc, thread::JoinHandle};

pub type UnitGroupRef = Rc<RefCell<UnitGroup>>;

/// Formation retains the same unit objects across network ID and ownership changes.
#[derive(Default)]
pub struct UnitGroup {
    pub units: Vec<UnitRef>,
    pub collision_layer: i32,
    pub positions: Option<Vec<f32>>,
    pub original_positions: Option<Vec<f32>>,
    pub valid: bool,
    pending: Option<JoinHandle<Vec<f32>>>,
    pub(super) destination: Vec2,
}
impl UnitGroup {
    pub fn calculate_formation(
        &mut self,
        destination: Vec2,
        collision_layer: i32,
        world: &mut World,
        units: &mut UnitWorld,
    ) {
        self.collision_layer = collision_layer;
        self.destination = destination;
        self.valid = false;
        let mut center = Vec2::ZERO;
        for reference in &self.units {
            let unit = units.resolve_ref(world, reference, None);
            center.add_xy(unit.x, unit.y);
        }
        center.x /= self.units.len() as f32;
        center.y /= self.units.len() as f32;
        let mut positions = vec![0.0; self.units.len() * 2];
        let mut hit_sizes = Vec::with_capacity(self.units.len());
        for (index, reference) in self.units.iter().enumerate() {
            let unit = units.resolve_ref(world, reference, None);
            positions[index * 2] = unit.x - center.x;
            positions[index * 2 + 1] = unit.y - center.y;
            hit_sizes.push(unit.hit_size);
            let Some(crate::ai::types::ControllerState::Command(command)) =
                units.controller_ref_mut(world, reference, None)
            else {
                unreachable!()
            };
            command.group_index = index;
        }
        self.positions = Some(positions.clone());
        let bounds = Rect::new(0.0, 0.0, world.unit_width(), world.unit_height());
        self.pending = Some(std::thread::spawn(move || {
            calculate_positions(positions, hit_sizes, bounds)
        }));
    }
    /// Publishes the completed worker result, then performs the source raycasts
    /// against the current authoritative grid before declaring the group valid.
    pub fn poll_formation(
        &mut self,
        world: &World,
        mut raycast: impl FnMut(&UnitRef, Vec2, Vec2) -> i32,
    ) -> bool {
        if !self.pending.as_ref().is_some_and(|task| task.is_finished()) {
            return false;
        }
        let positions = self.pending.take().unwrap().join().unwrap();
        self.original_positions = Some(positions.clone());
        self.positions = Some(positions);
        for index in 0..self.units.len() {
            self.update_raycast_with(index, self.destination, world, &mut raycast);
        }
        self.valid = true;
        true
    }
    pub fn update_raycast(
        &mut self,
        index: usize,
        destination: Vec2,
        grid: &ControlPathGrid<'_>,
        world: &World,
    ) {
        self.update_raycast_with(index, destination, world, &mut |_, from, to| {
            grid.raycast_fast_avoid(
                (World::to_tile(from.x), World::to_tile(from.y)),
                (World::to_tile(to.x), World::to_tile(to.y)),
            )
        });
    }
    fn update_raycast_with(
        &mut self,
        index: usize,
        destination: Vec2,
        world: &World,
        raycast: &mut impl FnMut(&UnitRef, Vec2, Vec2) -> i32,
    ) {
        if self.collision_layer == crate::asyncs::physics_process::LAYER_FLYING {
            return;
        }
        if let (Some(original), Some(positions)) = (&self.original_positions, &mut self.positions) {
            let end = Vec2::new(
                original[index * 2] + destination.x,
                original[index * 2 + 1] + destination.y,
            );
            let result = raycast(&self.units[index], destination, end);
            if result != 0 {
                let x = (result >> 16) as i16 as f32;
                let y = result as i16 as f32;
                let mut offset = Vec2::new(x * 8.0 - destination.x, y * 8.0 - destination.y);
                offset.set_length((offset.len() - 12.0).max(0.0));
                positions[index * 2] = offset.x;
                positions[index * 2 + 1] = offset.y;
            }
            if ControlPathfinder::show_debug() {
                PathDebugTask::Ray(self.units[index].clone(), destination, end).post(world);
            }
        }
    }
    pub fn offset(&self, index: usize) -> Option<Vec2> {
        if !self.valid || index >= self.units.len() {
            return None;
        }
        let positions = self.positions.as_ref().unwrap();
        Some(Vec2::new(positions[index * 2], positions[index * 2 + 1]))
    }
}

fn calculate_positions(mut positions: Vec<f32>, hit_sizes: Vec<f32>, bounds: Rect) -> Vec<f32> {
    let count = hit_sizes.len();
    let mut compress = true;
    let mut compression_iterations = 0;
    let mut physics_iterations = 0;
    let mut total_iterations = 0;
    let max_physics_iterations = (1 + ((count as f64).powf(0.65) / 10.0) as i32).min(6);
    let mut tree = FormationQuadTree::new(bounds);
    let mut intersections = Vec::new();
    while total_iterations < 40 && physics_iterations < max_physics_iterations {
        total_iterations += 1;
        let mut space_used = 0.0;
        if compress {
            compression_iterations += 1;
            let mut max_distance = 1.0_f32;
            let mut total_area = 0.0;
            for index in 0..count {
                let mut position = Vec2::new(positions[index * 2], positions[index * 2 + 1]);
                position.lerp(Vec2::ZERO, 0.3);
                positions[index * 2] = position.x;
                positions[index * 2 + 1] = position.y;
                let radius = hit_sizes[index] * 0.6;
                max_distance = max_distance.max(position.len() + radius);
                total_area += std::f32::consts::PI * radius * radius;
            }
            let bounding_area = std::f32::consts::PI * max_distance * max_distance;
            space_used = total_area / bounding_area;
            compress = space_used <= 0.7 && compression_iterations < 20;
        }
        if !compress || space_used > 0.5 {
            physics_iterations += 1;
            tree.clear();
            for index in 0..count {
                tree.insert(index, &positions, &hit_sizes);
            }
            for first in 0..count {
                let x = positions[first * 2];
                let y = positions[first * 2 + 1];
                let radius = hit_sizes[first] / 2.0;
                intersections.clear();
                tree.intersect(
                    Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0),
                    &positions,
                    &hit_sizes,
                    &mut intersections,
                );
                for second in intersections.iter().copied() {
                    if first == second {
                        continue;
                    }
                    let ox = positions[second * 2];
                    let oy = positions[second * 2 + 1];
                    let combined = (radius + hit_sizes[second] / 2.0) * 1.2;
                    let distance = Mathf::dst(x, y, ox, oy);
                    if distance < combined {
                        let mut delta = Vec2::new(x - ox, y - oy);
                        delta.set_length(combined - distance);
                        let mass = hit_sizes[first] + hit_sizes[second];
                        let first_scale = hit_sizes[second] / mass;
                        let second_scale = hit_sizes[first] / mass;
                        positions[first * 2] += delta.x * first_scale;
                        positions[first * 2 + 1] += delta.y * first_scale;
                        positions[second * 2] -= delta.x * second_scale;
                        positions[second * 2 + 1] -= delta.y * second_scale;
                    }
                }
            }
        }
    }
    positions
}

// Source: Arc/arc-core/src/arc/math/geom/IntQuadTree.java
// Formation uses sequential insert and unordered IntSeq removals, not bulk fill.
struct FormationQuadTree {
    bounds: Rect,
    objects: Vec<usize>,
    children: Option<Box<[FormationQuadTree; 4]>>,
    leaf: bool,
}
impl FormationQuadTree {
    fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            objects: Vec::new(),
            children: None,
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
    fn hitbox(index: usize, positions: &[f32], sizes: &[f32]) -> Rect {
        Rect::new(
            positions[index * 2] - sizes[index] / 2.0,
            positions[index * 2 + 1] - sizes[index] / 2.0,
            sizes[index],
            sizes[index],
        )
    }
    fn fitting(&self, bounds: Rect) -> Option<usize> {
        let vertical = self.bounds.x + self.bounds.width / 2.0;
        let horizontal = self.bounds.y + self.bounds.height / 2.0;
        let top = bounds.y > horizontal;
        let bottom = bounds.y < horizontal && bounds.y + bounds.height < horizontal;
        if bounds.x < vertical && bounds.x + bounds.width < vertical {
            if top {
                return Some(2);
            } else if bottom {
                return Some(0);
            }
        } else if bounds.x > vertical {
            if top {
                return Some(3);
            } else if bottom {
                return Some(1);
            }
        }
        None
    }
    fn split(&mut self, positions: &[f32], sizes: &[f32]) {
        if !self.leaf {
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
        let mut index = 0;
        while index < self.objects.len() {
            let object = self.objects[index];
            if let Some(child) = self.fitting(Self::hitbox(object, positions, sizes)) {
                self.children.as_mut().unwrap()[child].insert(object, positions, sizes);
                self.objects.swap_remove(index);
            } else {
                index += 1;
            }
        }
    }
    fn insert(&mut self, index: usize, positions: &[f32], sizes: &[f32]) {
        let bounds = Self::hitbox(index, positions, sizes);
        if !self.bounds.overlaps(bounds) {
            return;
        }
        if self.leaf && self.objects.len() + 1 > 5 {
            self.split(positions, sizes);
        }
        if self.leaf {
            self.objects.push(index);
        } else if let Some(child) = self.fitting(bounds) {
            self.children.as_mut().unwrap()[child].insert(index, positions, sizes);
        } else {
            self.objects.push(index);
        }
    }
    fn intersect(&self, area: Rect, positions: &[f32], sizes: &[f32], output: &mut Vec<usize>) {
        if !self.leaf {
            for index in [2, 3, 0, 1] {
                let child = &self.children.as_ref().unwrap()[index];
                if child.bounds.overlaps(area) {
                    child.intersect(area, positions, sizes, output);
                }
            }
        }
        for &index in &self.objects {
            if Self::hitbox(index, positions, sizes).overlaps(area) {
                output.push(index);
            }
        }
    }
}
