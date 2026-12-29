// Source: core/src/mindustry/entities/comp/SegmentComp.java
use super::unit_comp::Unit;
use crate::{
    arc::math::{Angles, Mathf, Vec2},
    core::World,
    entities::{UnitRef, UnitWorld},
    type_::UnitEntityKind,
};

pub fn is_head(unit: &Unit) -> bool {
    unit.parent_segment.is_none()
}

pub fn moving(unit: &Unit) -> bool {
    if is_head(unit) {
        !unit.vel.is_zero_margin(0.01)
    } else {
        unit.hitbox.delta_len() / unit.movement_delta >= 0.01
    }
}

/// SegmentComp.addChild operates on the original objects even if a spawn
/// callback has changed the group's numeric lookup in the meantime.
pub fn add_child(units: &mut UnitWorld, world: &mut World, parent: &UnitRef, child: &UnitRef) {
    if parent == child {
        return;
    }
    if let Some(old) = units.resolve_ref(world, parent, None).child_segment.clone() {
        units.resolve_ref_mut(world, &old, None).parent_segment = None;
    }
    if units.resolve_ref(world, child, None).entity_kind == UnitEntityKind::Segment {
        if let Some(old) = units.resolve_ref(world, child, None).parent_segment.clone() {
            units.resolve_ref_mut(world, &old, None).child_segment = None;
        }
        units.resolve_ref_mut(world, parent, None).child_segment = Some(child.clone());
        units.resolve_ref_mut(world, child, None).parent_segment = Some(parent.clone());
    }
}

pub fn update(unit: &mut Unit, units: &mut UnitWorld, world: &mut World, delta: f32) {
    // Only the receiver checks its own immediate neighbors. updateSegment
    // follows the current child links without unlinking the head's descendants.
    if unit
        .child_segment
        .as_ref()
        .is_some_and(|child| !units.resolve_ref(world, child, Some(unit)).is_valid())
    {
        unit.child_segment = None;
    }
    if unit
        .parent_segment
        .as_ref()
        .is_some_and(|parent| !units.resolve_ref(world, parent, Some(unit)).is_valid())
    {
        unit.parent_segment = None;
    }
    if !is_head(unit) {
        return;
    }
    unit.segment_index = 0;
    let Some(first) = unit.child_segment.clone() else {
        return;
    };
    let head = unit.unit_ref();
    unit.head_segment = Some(head.clone());
    let head_delta = unit.hitbox.delta_len();
    let mut parent = Vec2::new(unit.x, unit.y);
    let mut parent_rotation = unit.rotation;
    let mut child = Some(first);
    let mut index = 1;
    while let Some(reference) = child {
        child = units.with_unit_ref_mut_access(world, &reference, |segment, world, units| {
            let definition = units.unit_type(segment.type_id);
            segment.rotation = Angles::clamp_range(
                segment.rotation,
                parent_rotation,
                definition.segment_rotation_range,
            );
            segment.segment_index = index;
            segment.head_segment = Some(head.clone());
            if head_delta > 0.001 {
                segment.rotation = Mathf::slerp_delta(
                    segment.rotation,
                    parent_rotation,
                    definition.base_rotate_speed
                        * Mathf::clamp(head_delta / definition.speed / delta),
                    delta,
                );
            }
            let mut movement = Vec2::ZERO;
            movement
                .trns(segment.rotation + 180.0, definition.segment_spacing)
                .add(parent)
                .sub_xy(segment.x, segment.y)
                .limit(definition.speed * delta * 9999.0);
            segment.move_by(definition, world, movement.x, movement.y);
            parent = Vec2::new(segment.x, segment.y);
            parent_rotation = segment.rotation;
            index += 1;
            segment.child_segment.clone()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EntityId,
        core::Logic,
        type_::UnitType,
        world::{Block, BlockClass, BlockStore},
    };

    fn segment(id: EntityId) -> Unit {
        let mut definition = UnitType::new(id as crate::ContentId, format!("segment-{id}"));
        definition.constructor = UnitEntityKind::Segment;
        Unit::new_loaded(id, &definition, 0, UnitEntityKind::Segment)
    }

    #[test]
    fn linking_reparents_each_side_of_the_segment_chain() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 5);
        let units = &mut logic.units;
        let world = &mut logic.world;
        let [first, second, third, fourth] = [1, 2, 3, 4].map(|id| {
            let unit = segment(id);
            let reference = unit.unit_ref();
            units.units.insert(id, unit);
            reference
        });

        add_child(units, world, &first, &second);
        add_child(units, world, &third, &second);
        assert_eq!(units.units[&1].child_segment, None);
        assert_eq!(units.units[&2].parent_segment.as_ref(), Some(&third));
        assert_eq!(units.units[&3].child_segment.as_ref(), Some(&second));

        add_child(units, world, &third, &fourth);
        assert_eq!(units.units[&2].parent_segment, None);
        assert_eq!(units.units[&3].child_segment.as_ref(), Some(&fourth));
        assert_eq!(units.units[&4].parent_segment.as_ref(), Some(&third));
    }

    #[test]
    fn child_moving_uses_delta_distance_while_head_uses_velocity() {
        let mut head = segment(1);
        head.vel = Vec2::new(0.099, 0.0);
        assert!(!moving(&head));
        head.vel = Vec2::new(0.101, 0.0);
        assert!(moving(&head));

        let mut child = segment(2);
        child.parent_segment = Some(head.unit_ref());
        child.movement_delta = 2.0;
        child.hitbox.delta_x = 0.019;
        assert!(!moving(&child));
        child.hitbox.delta_x = 0.021;
        assert!(moving(&child));
    }
}
