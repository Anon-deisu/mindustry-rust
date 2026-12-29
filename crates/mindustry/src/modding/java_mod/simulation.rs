// Source: core/src/mindustry/game/{Team,EventType}.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
use crate::{arc::graphics::Color, entities::Unit, game::Team, type_::UnitType};
use mindustry_jvm_host::{TeamRef, UnitRef};

pub(super) fn team_ref(team: &Team) -> TeamRef {
    let channels = |color: Color| [color.r, color.g, color.b, color.a];
    let [a, b, c] = team.palette.map(channels);
    TeamRef {
        id: team.id.into(),
        name: team.name.clone(),
        emoji: team.emoji().clone(),
        colors: [channels(team.color), a, b, c],
        ignore_unit_cap: team.ignore_unit_cap,
        has_palette: team.has_palette,
    }
}

pub(crate) fn unit_ref(unit: &Unit, definition: &UnitType) -> UnitRef {
    UnitRef {
        identity: unit.object_id,
        id: unit.id,
        class_id: match unit.generated_class {
            Some(id) => Ok(id),
            None => crate::io::entity_save::unit_class(definition).map_err(|e| e.to_string()),
        },
        type_id: unit.type_id,
        type_name: definition.name.clone(),
        type_health: definition.health,
        type_speed: definition.speed,
        flying: definition.flying,
        team: unit.team.into(),
        x: unit.x,
        y: unit.y,
        rotation: unit.rotation,
        elevation: unit.elevation,
        hit_size: unit.hit_size,
        health: unit.health_comp.health,
        max_health: unit.health_comp.max_health,
        armor: unit.shield_comp.armor,
        shield: unit.shield_comp.shield,
        ammo: unit.ammo,
        dead: unit.health_comp.dead,
        added: unit.added,
        spawned_by_core: unit.spawned_by_core,
        shooting: unit.is_shooting,
    }
}
