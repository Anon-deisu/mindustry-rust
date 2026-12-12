// Source: core/src/mindustry/entities/comp/SegmentComp.java
// Source: core/src/mindustry/type/UnitType.java (spawn)
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java (update order)
use crate::{
    arc::math::{Angles, Mathf, Vec2},
    core::World,
    entities::{Unit, UnitRef, UnitWorld},
    type_::{UnitEntityKind, UnitType},
};

/// Segment behavior operates on the existing canonical Unit bodies.
/// Links are allocation references, not network-ID lookups or copied bodies.
pub struct SegmentComp;

impl SegmentComp {
    pub fn add_child(
        units: &mut UnitWorld,
        world: &mut World,
        parent: &UnitRef,
        other: &UnitRef,
    ) {
        if parent == other {
            return;
        }
        let previous_child = units.resolve_ref(world, parent, None).child_segment.clone();
        if let Some(child) = previous_child {
            units.resolve_ref_mut(world, &child, None).parent_segment = None;
        }
        if units.resolve_ref(world, other, None).entity_kind == UnitEntityKind::Segment {
            let previous_parent = units.resolve_ref(world, other, None).parent_segment.clone();
            if let Some(previous) = previous_parent {
                units.resolve_ref_mut(world, &previous, None).child_segment = None;
            }
            units.resolve_ref_mut(world, parent, None).child_segment = Some(other.clone());
            units.resolve_ref_mut(world, other, None).parent_segment = Some(parent.clone());
        }
    }

    pub fn update(unit: &mut Unit, units: &mut UnitWorld, world: &mut World, delta: f32) {
        if unit.child_segment.as_ref().is_some_and(|child| {
            !units.resolve_ref(world, child, Some(unit)).is_valid()
        }) {
            unit.child_segment = None;
        }
        if unit.parent_segment.as_ref().is_some_and(|parent| {
            !units.resolve_ref(world, parent, Some(unit)).is_valid()
        }) {
            unit.parent_segment = None;
        }
        if unit.parent_segment.is_none() {
            unit.segment_index = 0;
            if let Some(child) = unit.child_segment.clone() {
                let head = unit.unit_ref();
                unit.head_segment = Some(head.clone());
                let head_delta = Mathf::len(unit.delta_x, unit.delta_y);
                let mut parent = (unit.x, unit.y, unit.rotation);
                let mut next = Some(child);
                let mut index = 1;
                // Equivalent to the source's recursive updateSegment traversal:
                // each child observes its parent's newly moved transform.
                while let Some(reference) = next {
                    let (transform, child) = units.with_unit_ref_mut_access(
                        world,
                        &reference,
                        |segment, world, units| {
                            let definition = units.resolve_unit_type(segment.type_ref());
                            Self::update_segment(
                                segment, definition, world, &head, head_delta, parent, index, delta,
                            );
                            (
                                (segment.x, segment.y, segment.rotation),
                                segment.child_segment.clone(),
                            )
                        },
                    );
                    parent = transform;
                    next = child;
                    index += 1;
                }
            }
        }
    }

    fn update_segment(
        unit: &mut Unit,
        definition: &UnitType,
        world: &World,
        head: &UnitRef,
        head_delta: f32,
        parent: (f32, f32, f32),
        index: i32,
        delta: f32,
    ) {
        unit.rotation = Angles::clamp_range(
            unit.rotation, parent.2, definition.segment_rotation_range,
        );
        unit.segment_index = index;
        unit.head_segment = Some(head.clone());

        if head_delta > 0.001 {
            unit.rotation = Mathf::slerp_delta(
                unit.rotation,
                parent.2,
                definition.base_rotate_speed * Mathf::clamp(head_delta / definition.speed / delta),
                delta,
            );
        }

        let mut movement = Vec2::default();
        movement.trns(unit.rotation + 180.0, definition.segment_spacing);
        movement.x += parent.0;
        movement.y += parent.1;
        movement.x -= unit.x;
        movement.y -= unit.y;
        movement.limit(definition.speed * delta * 9999.0);
        unit.move_by(definition, world, movement.x, movement.y);
    }
}
