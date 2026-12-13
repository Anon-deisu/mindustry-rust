// Source: core/src/mindustry/ai/BaseRegistry.java
use crate::{
    arc::math::{Mathf, Vec2},
    content::{ContentRegistry, TechNodeRef},
    core::World,
    entities::UnitWorld,
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
    game::{SchematicHandle, Schematics, schematics::SchematicBlockKind},
    io::type_io::Object,
    world::{BlockKind, TILE_SIZE, meta::BuildVisibility},
};
use std::{cell::RefCell, cmp::Ordering, collections::HashMap, io, path::Path, rc::Rc};

#[derive(Clone, Debug)]
pub struct BasePart {
    pub schematic: SchematicHandle,
    pub center_x: i32,
    pub center_y: i32,
    pub required: Option<ContentValue>,
    pub core: Option<ContentRef>,
    pub tier: f32,
}

impl BasePart {
    pub fn new(schematic: SchematicHandle) -> Self {
        Self {
            schematic,
            center_x: 0,
            center_y: 0,
            required: None,
            core: None,
            tier: 0.0,
        }
    }

    pub fn compare_to(&self, other: &Self) -> Ordering {
        // Java Float.compare canonicalizes NaN and distinguishes signed zero.
        if self.tier < other.tier {
            return Ordering::Less;
        }
        if self.tier > other.tier {
            return Ordering::Greater;
        }
        let bits = |value: f32| {
            if value.is_nan() {
                0x7fc0_0000_i32
            } else {
                value.to_bits() as i32
            }
        };
        bits(self.tier).cmp(&bits(other.tier))
    }
}

#[derive(Default, Debug)]
pub struct BaseRegistry {
    pub cores: Vec<Rc<BasePart>>,
    pub parts: Vec<Rc<BasePart>>,
    pub req_parts: HashMap<ContentValue, Vec<Rc<BasePart>>>,
    pub ores: HashMap<ContentRef, ContentRef>,
    pub ore_floors: HashMap<ContentRef, ContentRef>,
}

impl BaseRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn for_resource(&mut self, content: ContentValue) -> &mut Vec<Rc<BasePart>> {
        self.req_parts.entry(content).or_default()
    }

    /// Loads the official basepartnames index and each referenced binary msch.
    /// Schematic handles retain the identity shared with generation/placement.
    pub fn load(
        &mut self,
        assets: &Path,
        world: &World,
        units: &UnitWorld,
        registry: &ContentRegistry,
        schematic_kind: impl Fn(&ContentRef) -> SchematicBlockKind,
        tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
    ) -> io::Result<()> {
        self.cores.clear();
        self.parts.clear();
        self.req_parts.clear();

        // The source intentionally retains ores and oreFloors across reloads.
        for block in world.blocks.active() {
            if block.kind == BlockKind::OreBlock
                && block.item_drop.is_some()
                && !world.floor(&block.reference()).unwrap().wall_ore
                && !self.ores.contains_key(block.item_drop.as_ref().unwrap())
            {
                self.ores.insert(block.item_drop.as_ref().unwrap().clone(), block.reference());
            } else if block.is_floor() {
                if let Some(item) = &block.item_drop {
                    self.ore_floors.entry(item.clone()).or_insert_with(|| block.reference());
                }
            }
        }

        let text = std::fs::read_to_string(assets.join("basepartnames"))?;
        let mut names: Vec<_> = text.split('\n').collect();
        // Java String.split drops all trailing empty elements, but an empty
        // input itself remains one element.
        if !text.is_empty() {
            while names.last() == Some(&"") {
                names.pop();
            }
        }
        for name in names {
            let schematic = Rc::new(RefCell::new(Schematics::read_file(
                &assets.join("baseparts").join(name),
                registry,
                &world.blocks,
                &schematic_kind,
                &|position| world.build_at(position).map(crate::world::Building::object_ref),
                &|id| units.unit_ref(id),
                &world.team_entries,
                tech_node,
            )?));
            let mut part = BasePart::new(Rc::clone(&schematic));
            let mut center = Vec2::ZERO;
            let mut drills = 0;
            {
                let mut schematic = schematic.borrow_mut();
                for tile in schematic.tiles.borrow().iter() {
                    let tile = tile.borrow();
                    let block = world.resolve_block(&tile.block);
                    match block.subclass.as_deref() {
                        Some("CoreBlock") => part.core = Some(tile.block.clone()),
                        Some("ItemSource") => {
                            if !matches!(tile.config, Object::Null) {
                                part.required =
                                    Some(resource_config(&tile.config, ContentType::Item)?);
                            }
                        }
                        Some("LiquidSource") => {
                            if !matches!(tile.config, Object::Null) {
                                part.required =
                                    Some(resource_config(&tile.config, ContentType::Liquid)?);
                            }
                        }
                        _ => {}
                    }
                    if matches!(
                        block.subclass.as_deref(),
                        Some("Drill" | "BurstDrill" | "Pump" | "SolidPump" | "Fracker")
                    ) {
                        center.x += tile.x as f32 * TILE_SIZE + block.offset;
                        center.y += tile.y as f32 * TILE_SIZE + block.offset;
                        drills += 1;
                    }
                }
                schematic.tiles.retain(|tile| {
                    let tile = tile.borrow();
                    !matches!(
                        world.resolve_block(&tile.block).build_visibility,
                        BuildVisibility::SandboxOnly
                    )
                });
                part.tier = schematic.tiles.borrow().iter().fold(0.0, |total, tile| {
                    let tile = tile.borrow();
                    let block = world.resolve_block(&tile.block);
                    total + Mathf::pow(block.build_time / block.build_cost_multiplier, 1.4)
                });
                if drills > 0 {
                    center.scl(1.0 / drills as f32).scl(1.0 / TILE_SIZE);
                    part.center_x = center.x as i32;
                    part.center_y = center.y as i32;
                } else {
                    part.center_x = schematic.width / 2;
                    part.center_y = schematic.height / 2;
                }
            }
            let part = Rc::new(part);
            if part.core.is_some() {
                self.cores.push(Rc::clone(&part));
            } else if let Some(required) = &part.required {
                self.req_parts
                    .entry(required.clone())
                    .or_default()
                    .push(Rc::clone(&part));
            } else {
                self.parts.push(Rc::clone(&part));
            }
        }
        self.cores.sort_by(|left, right| left.compare_to(right));
        self.parts.sort_by(|left, right| left.compare_to(right));
        for parts in self.req_parts.values_mut() {
            parts.sort_by(|left, right| left.compare_to(right));
        }
        Ok(())
    }
}

fn resource_config(config: &Object, expected: ContentType) -> io::Result<ContentValue> {
    match (config, expected) {
        (Object::Item(reference), ContentType::Item) => Ok(ContentValue::Item(reference.clone())),
        (Object::Liquid(reference), ContentType::Liquid) => Ok(ContentValue::Liquid(reference.clone())),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Base source config is not a {expected:?}"),
        )),
    }
}
