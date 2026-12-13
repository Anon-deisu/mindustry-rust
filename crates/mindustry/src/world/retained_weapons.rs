// Source: core/src/mindustry/type/{UnitType,Weapon}.java
//! Count each original shared prototype object once; every incoming handle is an edge.
use crate::{
    entities::{part::PartArray, pattern::PatternRef},
    type_::{weapon::WeaponBehavior, weapon_array::WeaponArray, weapon_ref::{WeaponRef, WeaponColorRef}},
    world::retained_objects::{Graph, Node},
};

const WEAPON: u8 = 117;
const WEAPON_ARRAY: u8 = 119;
const PATTERN: u8 = 121;
const PART_ARRAY: u8 = 122;
const PART: u8 = 123;
const PATTERN_ARRAY: u8 = 124;
const BARREL_ARRAY: u8 = 125;
const COLOR: u8 = 126;

pub(crate) fn scan_weapon_array(g: &mut Graph, owner: Node, weapons: &WeaponArray) {
    let node = Node::Shared(WEAPON_ARRAY, weapons.allocation_id());
    if g.shared(owner, node, weapons.reference_count()) {
        for weapon in weapons.borrow().iter() { scan_weapon_ref(g, node, weapon); }
    }
}
pub(crate) fn scan_weapon_ref(g: &mut Graph, owner: Node, weapon: &WeaponRef) {
    let node = Node::Shared(WEAPON, weapon.allocation_id());
    if !g.shared(owner, node, weapon.reference_count()) { return; }
    let weapon = weapon.borrow();
    for status in &weapon.shoot_status { g.status(node, status); }
    scan_pattern(g, node, &weapon.shoot);
    scan_parts(g, node, &weapon.parts);
    scan_color(g, node, &weapon.heat_color);
    match &weapon.behavior {
        WeaponBehavior::RepairBeam(config) => {
            scan_color(g, node, &config.laser_color);
            scan_color(g, node, &config.laser_top_color);
            scan_color(g, node, &config.heal_color);
        }
        WeaponBehavior::PointDefense(config) => scan_color(g, node, &config.color),
        _ => {},
    }
}
fn scan_color(g: &mut Graph, owner: Node, color: &WeaponColorRef) {
    g.shared(owner, Node::Shared(COLOR, color.allocation_id()), color.reference_count());
}
fn scan_parts(g: &mut Graph, owner: Node, parts: &PartArray) {
    let node = Node::Shared(PART_ARRAY, parts.allocation_id());
    if g.shared(owner, node, parts.reference_count()) {
        for part in parts.borrow().iter() {
            g.shared(node, Node::Shared(PART, part.allocation_id()), part.reference_count());
        }
    }
}
fn scan_pattern(g: &mut Graph, owner: Node, pattern: &PatternRef) {
    let node = Node::Shared(PATTERN, pattern.allocation_id());
    if !g.shared(owner, node, pattern.reference_count()) { return; }
    match pattern {
        PatternRef::Multi(pattern) => {
            let pattern = pattern.borrow();
            if let Some(source) = &pattern.source { scan_pattern(g, node, source); }
            let array = Node::Shared(PATTERN_ARRAY, pattern.dest.allocation_id());
            if g.shared(node, array, pattern.dest.reference_count()) {
                for dest in pattern.dest.borrow().iter() { scan_pattern(g, array, dest); }
            }
        }
        PatternRef::Barrel(pattern) => {
            let pattern = pattern.borrow();
            g.shared(node, Node::Shared(BARREL_ARRAY, pattern.barrels.allocation_id()), pattern.barrels.reference_count());
        }
        _ => {},
    }
}
