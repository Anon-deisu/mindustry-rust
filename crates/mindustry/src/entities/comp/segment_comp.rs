// Source: core/src/mindustry/entities/comp/SegmentComp.java
use super::unit_comp::Unit;
use crate::EntityId;
use std::collections::BTreeMap;

pub fn is_head(unit: &Unit) -> bool {
    unit.parent_segment.is_none()
}

/// SegmentComp.moving uses traveled distance for a child segment; its velocity
/// is intentionally not simulated independently of the head.
pub fn moving(unit: &Unit) -> bool {
    if is_head(unit) {
        !unit.vel.is_zero_margin(0.01)
    } else {
        unit.hitbox.delta_len() / unit.movement_delta >= 0.01
    }
}

/// SegmentComp.addChild, retaining both sides of the relationship when a
/// segment is moved from one chain to another.
pub fn add_child(units: &mut BTreeMap<EntityId, Unit>, parent_id: EntityId, child_id: EntityId) {
    if parent_id == child_id {
        return;
    }

    if let Some(old_child) = units[&parent_id].child_segment {
        units.get_mut(&old_child).unwrap().parent_segment = None;
    }

    if let Some(old_parent) = units[&child_id].parent_segment {
        units.get_mut(&old_parent).unwrap().child_segment = None;
    }

    units.get_mut(&parent_id).unwrap().child_segment = Some(child_id);
    units.get_mut(&child_id).unwrap().parent_segment = Some(parent_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::math::Vec2,
        entities::comp::unit_comp::Unit,
        type_::{UnitEntityKind, UnitType},
    };

    fn segment(id: EntityId) -> Unit {
        let mut definition = UnitType::new(id as crate::ContentId, format!("segment-{id}"));
        definition.constructor = UnitEntityKind::Segment;
        Unit::new_loaded(id, &definition, 0, UnitEntityKind::Segment)
    }

    #[test]
    fn linking_reparents_each_side_of_the_segment_chain() {
        let mut units = BTreeMap::from([
            (1, segment(1)),
            (2, segment(2)),
            (3, segment(3)),
            (4, segment(4)),
        ]);

        add_child(&mut units, 1, 2);
        add_child(&mut units, 3, 2);
        assert_eq!(units[&1].child_segment, None);
        assert_eq!(units[&2].parent_segment, Some(3));
        assert_eq!(units[&3].child_segment, Some(2));

        add_child(&mut units, 3, 4);
        assert_eq!(units[&2].parent_segment, None);
        assert_eq!(units[&3].child_segment, Some(4));
        assert_eq!(units[&4].parent_segment, Some(3));
    }

    #[test]
    fn child_moving_uses_delta_distance_while_head_uses_velocity() {
        let mut head = segment(1);
        head.vel = Vec2::new(0.099, 0.0);
        assert!(!moving(&head));
        head.vel = Vec2::new(0.101, 0.0);
        assert!(moving(&head));

        let mut child = segment(2);
        child.parent_segment = Some(1);
        child.movement_delta = 2.0;
        child.hitbox.delta_x = 0.019;
        assert!(!moving(&child));
        child.hitbox.delta_x = 0.021;
        assert!(moving(&child));
    }
}
