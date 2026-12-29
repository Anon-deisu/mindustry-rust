// Source: core/src/mindustry/mod/DataPatcher.java
mod diagnostics;

use super::{
    data::{ContentAsset, PatchAsset},
    patch_fields::{Field, PatchObject, RequirementFieldIdentity, Stored, string},
};
use crate::{
    ContentId,
    ai::{UnitCommand, UnitStance, UnitStanceEntry},
    content::{ContentRegistry, Planets, SectorPresets},
    core::{Logic, World},
    ctype::{ContentKey, ContentRef, ContentType},
    entities::{CombatWorld, UnitWorld},
    io::json_reader::{Jval, parse_hjson_document},
    world::blocks::{
        distribution::runtime::{LogisticsBlock, LogisticsRuntime},
        payloads::{PayloadDefinition, PayloadRuntime},
        units::UnitDefinition,
    },
    world::{consumers::ConsumerRef, meta::AttributeRegistry},
};
use std::{cell::Cell, collections::HashSet, rc::Rc};

pub const MAX_IMAGE_SIZE: i32 = 2000;
pub const PATCH_FORMAT_VERSION: i32 = 2;

pub use crate::ctype::ContentValue as PatchTarget;

// UnitCommand and UnitStance inherit MappableContent rather than UnlockableContent.
// Content and MappableContent declare their identity fields under @NoPatch.
fn mappable_field_error(name: &str) -> String {
    match name {
        "id" | "minfo" | "removed" | "name" => {
            format!("Field '{name}' cannot be edited (@NoPatch)")
        }
        _ => format!("Unknown field '{name}'"),
    }
}

impl PatchObject for UnitCommand {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "icon" => Field::Text(&mut self.icon),
            "keybind" => Field::Meta(super::patch_meta::MetaField::Keybind(&mut self.keybind)),
            "controller" => return Err("Command callbacks cannot be edited".into()),
            "switchToMove" => Field::Bool(&mut self.switch_to_move),
            "drawTarget" => Field::Bool(&mut self.draw_target),
            "resetTarget" => Field::Bool(&mut self.reset_target),
            "snapToBuilding" => Field::Bool(&mut self.snap_to_building),
            "exactArrival" => Field::Bool(&mut self.exact_arrival),
            "refreshOnSelect" => Field::Bool(&mut self.refresh_on_select),
            "extraStances" => Field::ContentVec(&mut self.extra_stances, ContentType::UnitStance),
            _ => return Err(mappable_field_error(name)),
        })
    }
}

impl PatchObject for UnitStanceEntry {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        match self {
            Self::Stance(stance) => stance.field(name),
            Self::Item(item) => match name {
                "item" => Ok(Field::Content(&mut item.item, ContentType::Item)),
                _ => item.stance.field(name),
            },
        }
    }
}

impl PatchObject for UnitStance {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "icon" => Field::Text(&mut self.icon),
            "keybind" => Field::Meta(super::patch_meta::MetaField::Keybind(&mut self.keybind)),
            "incompatibleStanceBits" | "incompatibleCommandBits" => {
                return Err("Bits has no public fields that can be edited".into());
            }
            "toggle" => Field::Bool(&mut self.toggle),
            "incompatibleCommands" => {
                Field::ContentVec(&mut self.incompatible_commands, ContentType::UnitCommand)
            }
            "incompatibleStances" => {
                Field::ContentVec(&mut self.incompatible_stances, ContentType::UnitStance)
            }
            _ => return Err(mappable_field_error(name)),
        })
    }
}

/// A synchronous host borrows application services separately from content
/// mutation, then binds the current registry for each original Tile.remove.
pub trait PatchWorldLifecycle {
    fn remove_tile(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        effects: &mut crate::entities::effect::EffectSystem,
        registry: &ContentRegistry,
        planets: &mut Planets,
        sector_presets: &mut SectorPresets,
        tile: &crate::world::TileRef,
    ) -> std::io::Result<()>;
}

/// The canonical owners are borrowed, never copied into a parallel patch model.
/// Maps can omit a unit owner only when their patches do not address unit/status content.
pub struct PatchContext<'a> {
    pub world: &'a mut World,
    pub units: Option<&'a mut UnitWorld>,
    pub combat: Option<&'a mut CombatWorld>,
    pub effects: Option<&'a mut crate::entities::effect::EffectSystem>,
    pub weather: Option<&'a mut crate::entities::WeatherWorld>,
    pub registry: &'a mut ContentRegistry,
    pub planets: &'a mut Planets,
    pub sector_presets: &'a mut SectorPresets,
    pub headless: bool,
    pub editor: bool,
    pub planet: Option<ContentId>,
    pub world_lifecycle: Option<&'a mut dyn PatchWorldLifecycle>,
    pub content_array_fix: Rc<Cell<bool>>,
}

impl<'a> PatchContext<'a> {
    pub fn from_logic(
        logic: &'a mut Logic,
        registry: &'a mut ContentRegistry,
        (planets, sector_presets): (&'a mut Planets, &'a mut SectorPresets),
        headless: bool,
    ) -> Self {
        Self {
            world: &mut logic.world,
            units: Some(&mut logic.units),
            combat: Some(&mut logic.combat),
            effects: Some(&mut logic.effects),
            weather: Some(&mut logic.weather),
            registry,
            planets,
            sector_presets,
            headless,
            editor: logic.state.rules.editor,
            planet: Some(logic.state.rules.planet),
            world_lifecycle: None,
            content_array_fix: logic.state.data.borrow().content_array_fix.clone(),
        }
    }

    fn root_other(&mut self, key: ContentKey) -> Result<Field<'_>, String> {
        let index = usize::try_from(key.id).map_err(|_| "Negative content ID")?;
        Ok(match key.content_type {
            ContentType::Item => Field::Object(
                self.world
                    .items
                    .get_mut(index)
                    .ok_or("Item exists in registry but has no live definition")?,
            ),
            ContentType::Liquid => Field::Object(
                self.world
                    .liquids
                    .get_mut(index)
                    .ok_or("Liquid exists in registry but has no live definition")?,
            ),
            ContentType::Unit => {
                let units = self
                    .units
                    .as_deref_mut()
                    .ok_or("Unit patches require the live UnitWorld owner")?;
                Field::Object(units.canonical_unit_type_mut(key.id)?)
            }
            ContentType::UnitCommand => Field::Object(
                self.world
                    .unit_commands
                    .get_mut(index)
                    .ok_or("Unit command exists in registry but has no live definition")?,
            ),
            ContentType::UnitStance => Field::Object(
                self.world
                    .unit_stances
                    .all
                    .get_mut(index)
                    .ok_or("Unit stance exists in registry but has no live definition")?,
            ),
            ContentType::Status => Field::Object(
                self.units
                    .as_deref_mut()
                    .ok_or("Status patches require the live UnitWorld owner")?
                    .status_effects
                    .get_mut(index)
                    .ok_or("Status exists in registry but has no live definition")?,
            ),
            ContentType::Bullet => Field::Object(
                self.combat
                    .as_deref_mut()
                    .ok_or("Bullet patches require the live CombatWorld owner")?
                    .bullet_types
                    .get_mut(index)
                    .ok_or("Missing concrete bullet definition")?,
            ),
            ContentType::Weather => Field::Object(
                self.weather
                    .as_deref_mut()
                    .ok_or("Weather patches require the live WeatherWorld owner")?
                    .definitions
                    .get_mut(index)
                    .ok_or("Weather exists in registry but has no live definition")?,
            ),
            ContentType::Planet => Field::Object(
                self.planets
                    .all
                    .get_mut(index)
                    .ok_or("Planet exists in registry but has no live definition")?,
            ),
            ContentType::Sector => Field::Object(
                self.sector_presets
                    .all
                    .get_mut(index)
                    .ok_or("Sector exists in registry but has no live definition")?,
            ),
            kind => {
                return Err(format!(
                    "Typed patch access for {} content is not implemented",
                    kind.name()
                ));
            }
        })
    }
    fn with_field<R>(
        &mut self,
        target: &PatchTarget,
        path: &[String],
        registry: &ContentRegistry,
        operation: impl FnOnce(Field<'_>) -> Result<R, String>,
    ) -> Result<R, String> {
        match target {
            PatchTarget::Block(reference) => {
                if let Some((first, rest)) = path.split_first() {
                    super::patch_blocks::with_field(self.world, reference, first, |mut field| {
                        // Nested edits write through the consumer held by the
                        // block; a constructor replaces only the named slot.
                        if !rest.is_empty()
                            && let Some(consumer) = field.consumer_ref()
                        {
                            return super::patch_consumers::with_field(
                                consumer, rest, registry, operation,
                            );
                        }
                        for part in rest {
                            field = field.child(part, registry)?;
                        }
                        operation(field)
                    })
                } else {
                    operation(Field::Object(self.world.resolve_block_mut(reference)))
                }
            }
            PatchTarget::Other(key) if key.content_type == ContentType::Team => self
                .registry
                .with_team_entry_mut(key.id, |entry| {
                    let mut field = Field::Object(entry);
                    for part in path {
                        field = field.child(part, registry)?;
                    }
                    operation(field)
                })
                .ok_or("Missing team entry owner")?,
            PatchTarget::Other(key) => {
                let mut field = self.root_other(*key)?;
                for part in path {
                    field = field.child(part, registry)?;
                }
                operation(field)
            }
        }
    }
    fn with_assignment_field<R>(
        &mut self,
        target: &PatchTarget,
        path: &[String],
        registry: &ContentRegistry,
        operation: impl FnOnce(Field<'_>, Option<&mut CombatWorld>) -> Result<R, String>,
    ) -> Result<R, String> {
        if target.key().content_type != ContentType::Bullet {
            let mut combat = self.combat.take();
            let result = self.with_field(target, path, registry, |field| {
                operation(field, combat.as_deref_mut())
            });
            self.combat = combat;
            return result;
        }
        // A child constructor can grow the very bullet_types Vec that owns
        // its parent. Stage only the ID slot, then resolve the parent again.
        let slot = self.with_field(target, path, registry, |field| match field {
            Field::Content(_, ContentType::Bullet)
            | Field::OptionalContent(_, ContentType::Bullet)
            | Field::ContentVec(_, ContentType::Bullet) => field.snapshot().map(Some),
            _ => Ok(None),
        })?;
        let Some(mut slot) = slot else {
            return self.with_field(target, path, registry, |field| operation(field, None));
        };
        let field = match &mut slot {
            Stored::Content(id) => Field::Content(id, ContentType::Bullet),
            Stored::OptionalContent(id) => Field::OptionalContent(id, ContentType::Bullet),
            Stored::ContentVec(ids) => Field::ContentVec(ids, ContentType::Bullet),
            _ => unreachable!(),
        };
        let result = operation(field, self.combat.as_deref_mut())?;
        self.with_field(target, path, registry, |field| {
            field.restore(slot, registry)
        })?;
        Ok(result)
    }
    fn canonical_path(
        &mut self,
        mut target: PatchTarget,
        path: &[String],
        registry: &ContentRegistry,
        mut resolved_requirement: impl FnMut(PatchTarget, Vec<String>, Stored),
    ) -> Result<ResolvedField, String> {
        let mut local = Vec::new();
        let mut visited = Vec::new();
        let mut receiver = PatchReceiver::Content(target.clone());
        for part in path {
            let (next, sector, reset) = self.with_field(&target, &local, registry, |field| {
                if let Some(consumer) = field.consumer_ref() {
                    receiver = PatchReceiver::Consumer(consumer.clone());
                }
                let reset = if field.requirement_entry() {
                    Some(field.snapshot()?)
                } else {
                    None
                };
                let sector = match &field {
                    Field::Campaign(field) => field.sector_target(),
                    _ => None,
                };
                Ok((field.content_target(), sector, reset))
            })?;
            // DataPatcher.resolve(array, index) captures the original array
            // slot even when the final receiver is a stack or its content.
            // Introspection with_field calls elsewhere have no reset effects.
            if let Some(previous) = reset {
                resolved_requirement(target.clone(), local.clone(), previous);
            }
            if let Some(next) = next {
                target = next;
                receiver = PatchReceiver::Content(target.clone());
                local.clear();
                visited.push(target.clone());
            } else if let Some(sector) = sector {
                // Sector isn't a Content. Address its owning array for reset
                // without enqueueing a Planet.afterPatch callback.
                target = PatchTarget::Other(ContentKey {
                    content_type: ContentType::Planet,
                    id: sector.planet,
                });
                receiver = PatchReceiver::Content(target.clone());
                local = vec!["sectors".into(), sector.id.to_string()];
            }
            local.push(part.clone());
        }
        Ok(ResolvedField { target, path: local, visited, receiver })
    }
    fn after_patch(&mut self, target: &PatchTarget) -> Result<(), String> {
        if let PatchTarget::Block(reference) = target {
            self.world.cache_layers.invalidate();
            let block = self.world.blocks.resolve_mut(reference);
            // On unapply, a retired factory still owns its original plans and
            // their patch item IDs. Its table lives until resetters finish;
            // active blocks use the restored loader's membership instead.
            let (item_count, liquid_count) = if block.content.removed {
                (self.world.items.len(), self.world.liquids.len())
            } else {
                (
                    self.registry.count(ContentType::Item),
                    self.registry.count(ContentType::Liquid),
                )
            };
            block.content.after_patch();
            block.set_bar_stats();
            block.offset = ((block.size + 1) % 2) as f32 * 4.0;
            block.size_offset = -((block.size - 1) / 2);
            after_patch_block_consumers(
                block,
                &self.world.items[..item_count],
                &self.world.liquids[..liquid_count],
            );
            if let Some(definition) = self
                .world
                .logistics
                .definitions
                .get(&reference.object_id())
                .cloned()
            {
                match &mut *definition.borrow_mut() {
                    LogisticsBlock::ConsumeGenerator(generator) => generator.after_patch(block),
                    LogisticsBlock::HeaterGenerator(generator) => generator.after_patch(block),
                    LogisticsBlock::ThermalGenerator(generator) => generator.after_patch(block),
                    // The anonymous ConsumeLiquid's efficiency captures its
                    // outer consumeLiquid; inherited liquid/amount stay fixed.
                    LogisticsBlock::LandingPad(config) => config.prepare_consumption(block),
                    _ => {}
                }
            }
            self.world.production.after_patch(reference, block);
            if let Some(definition) = self.world.payloads.definitions.get(&reference.object_id()) {
                if let PayloadDefinition::Units(config) = &mut *definition.borrow_mut() {
                    config.after_patch(block, item_count);
                }
            }
            if let Some(definition) = self.world.defense.blocks.get(&reference.object_id()) {
                if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) =
                    &*definition.borrow()
                {
                    let units = self
                        .units
                        .as_deref_mut()
                        .ok_or("Build turret patch requires the live UnitWorld owner")?;
                    let unit = units.canonical_unit_type_mut(
                        config
                            .unit_type
                            .ok_or("Build turret has no unit type owner")?,
                    )?;
                    config.after_patch(unit);
                }
            }
            return Ok(());
        }
        let PatchTarget::Other(key) = target else {
            unreachable!()
        };
        match key.content_type {
            ContentType::Item => self.world.items[key.id as usize].after_patch(),
            ContentType::Liquid => self.world.liquids[key.id as usize].after_patch(),
            ContentType::Status => self
                .units
                .as_deref_mut()
                .ok_or("Missing status owner while applying afterPatch")?
                .status_effects[key.id as usize]
                .after_patch(),
            ContentType::Unit => self
                .units
                .as_deref_mut()
                .ok_or("Missing unit owner while applying afterPatch")?
                .canonical_unit_type_mut(key.id)?
                .after_patch(),
            ContentType::Bullet => {
                // DataPatcher.visit schedules afterPatch only for this bullet,
                // not other bullets referencing the same spawnUnit.
                let units = self.units.as_deref();
                if let Some(combat) = self.combat.as_deref_mut() {
                    let definitions = &mut combat.bullet_types;
                    let index = key.id as usize;
                    let range = definitions[index].range_with_units(definitions, &mut |id| {
                        let unit = units?.unit_type(id);
                        Some(unit.lifetime * unit.speed)
                    });
                    definitions[index].range = range;
                }
            }
            ContentType::Weather => self
                .weather
                .as_deref_mut()
                .ok_or("Missing weather owner while applying afterPatch")?
                .definitions[key.id as usize]
                .unlockable
                .after_patch(),
            ContentType::Planet => {
                self.planets.all[key.id as usize].unlockable.after_patch();
            }
            ContentType::Sector => {
                self.sector_presets.all[key.id as usize]
                    .unlockable
                    .after_patch();
            }
            ContentType::Team => self
                .registry
                .with_team_entry_mut(key.id, |entry| entry.unlockable.after_patch())
                .ok_or("Missing team entry owner")?,
            // Both inherit Content.afterPatch (empty). Only UnitStance.init
            // populates compatibility bits from the two convenience lists.
            ContentType::UnitCommand | ContentType::UnitStance => {}
            kind => return Err(format!("afterPatch for {} is not implemented", kind.name())),
        }
        Ok(())
    }
    /// DataPatcher loads new content before applying field overrides.
    /// DataManager repeats this operation only for freshly repacked sprites.
    pub fn load_content_regions(
        &mut self,
        target: &PatchTarget,
        asset: Option<&mut ContentAsset>,
    ) -> Result<(), String> {
        if self.headless {
            return Ok(());
        }
        let Some((atlas, _)) = self.registry.region_source() else {
            return Ok(());
        };
        let key = target.key();
        let id = key.id as usize;
        let (content, result) = match target {
            PatchTarget::Block(reference) => {
                self.world.blocks.resolve_mut(reference).load_icon(atlas);
                let loaded = crate::world::Block::load_block_regions(self.world, reference, atlas);
                (&mut self.world.blocks.resolve_mut(reference).content, loaded)
            }
            PatchTarget::Other(_) => match key.content_type {
                ContentType::Item => {
                    let item = &mut self.world.items[id];
                    item.load_icon(atlas);
                    (&mut item.unlockable, Ok(()))
                }
                ContentType::Liquid => {
                    let liquid = &mut self.world.liquids[id];
                    liquid.load_icon(atlas);
                    (&mut liquid.unlockable, Ok(()))
                }
                ContentType::Status => {
                    let status = &mut self.units.as_deref_mut().unwrap().status_effects[id];
                    status.load_icon(atlas);
                    (&mut status.unlockable, Ok(()))
                }
                ContentType::Unit => {
                    let unit = self.units.as_deref_mut().unwrap().canonical_unit_type_mut(key.id)?;
                    unit.load_icon(atlas);
                    unit.load_regions(atlas, self.registry.region_linear());
                    (&mut unit.unlockable, Ok(()))
                }
                ContentType::Weather => {
                    let weather = &mut self.weather.as_deref_mut().unwrap().definitions[id];
                    weather.load_icon(atlas);
                    let loaded = weather.load(atlas).map(|_| ());
                    (&mut weather.unlockable, loaded)
                }
                _ => unreachable!("Only loadable content assets and inline statuses are loaded"),
            },
        };
        if let Err(error) = result {
            if let Some(asset) = asset {
                // A client load failure must not remove the server's ID.
                asset.errored = true;
                asset.warnings.push(error.clone());
                content.minfo.error = Some(format!("{}: {error}", asset.base.name));
                content.minfo.base_error = Some(error);
            } else {
                crate::arc::util::log::error!("Failed to load icons for {}: {error}", content.name);
            }
        } else if let Some(asset) = asset
            && key.content_type != ContentType::Weather
            && !atlas.is_found(content.ui_icon.as_ref().unwrap())
        {
            asset.warnings.push(format!(
                "[{}] Could not find an icon. Ensure that you have an image named '{}' loaded. Remember that imported images always have the 'dp-' prefix automatically applied.",
                asset.base.name, content.name
            ));
        }
        Ok(())
    }

    fn refresh_ammo_views(&mut self) {
        if let Some(combat) = self.combat.as_deref() {
            // Java reads BulletType.ammoMultiplier directly through ammoTypes.
            // Refresh only Rust's lookup mirrors; loaded ammo amounts are state.
            self.world
                .defense
                .turrets
                .refresh_ammo_multipliers(&combat.bullet_types, &self.world.blocks);
        }
    }
}

fn after_patch_block_consumers(
    block: &mut crate::world::Block,
    items: &[crate::type_::Item],
    liquids: &[crate::type_::Liquid],
) {
    // Block.afterPatch reapplies consumer filters, but does not call init or
    // recompute negative liquidCapacity/build times like init_consumers does.
    block.item_filter = vec![false; items.len()];
    block.liquid_filter = vec![false; liquids.len()];
    let context = crate::world::consumers::ConsumerContext { items, liquids };
    for consumer in block.consume_builder.clone() {
        consumer.apply(block, context);
    }
}

// ConsumeGenerator.afterPatch rebinds filterItem/filterLiquid from the current
// builder. Reset nested edits on their original receiver, not its replacement.
#[derive(Clone, Hash, Eq, PartialEq)]
enum PatchReceiver {
    Content(PatchTarget),
    Consumer(ConsumerRef),
}

struct ResolvedField {
    target: PatchTarget,
    path: Vec<String>,
    visited: Vec<PatchTarget>,
    receiver: PatchReceiver,
}

struct PatchRecord {
    receiver: PatchReceiver,
    path: Vec<String>,
    previous: Stored,
}

#[derive(Debug, Default)]
pub struct PatchReport {
    pub applied_assets: usize,
    pub removed_for_planet: usize,
    pub assignments: usize,
    pub warnings: Vec<String>,
    /// Features for which no typed implementation exists. Loaders must not claim
    /// that these mutations were applied merely because parsing succeeded.
    pub unimplemented: Vec<String>,
    pub added_content: Vec<ContentKey>,
}

enum ContentPass {
    Rebind,
    Initialized(Option<usize>),
}

#[derive(Default)]
pub struct DataPatcher {
    applied: bool,
    records: Vec<PatchRecord>,
    recorded: HashSet<(PatchReceiver, Vec<String>)>,
    recorded_requirement_fields: HashSet<RequirementFieldIdentity>,
    used_patches: HashSet<PatchTarget>,
    after_callbacks: Vec<PatchTarget>,
    original_registry: Option<(ContentRegistry, AttributeRegistry)>,
    original_item_count: usize,
    original_liquid_count: usize,
    original_blocks: Vec<ContentRef>,
    original_status_count: Option<usize>,
    original_bullet_count: Option<usize>,
    original_weather_count: Option<usize>,
    added_content: Vec<PatchTarget>,
    added_vars: Vec<crate::logic::VarRef>,
}

/// Arc JsonValue looks up metadata case-insensitively. A planet mismatch
/// removes only this patch, and only a headless host applies the filter.
fn parse_patch(
    asset: &mut PatchAsset,
    planet: Option<&str>,
    headless: bool,
) -> Result<Option<Vec<(String, Jval)>>, String> {
    let Jval::Object(mut fields) =
        parse_hjson_document(&asset.patch).map_err(|error| error.to_string())?
    else {
        return Err("Patch must be a JSON object.".into());
    };
    if let Some(planet) = planet
        && let Some(index) = fields
            .iter()
            .position(|(key, _)| key.eq_ignore_ascii_case("requiredPlanets"))
    {
        let (_, required) = fields.remove(index);
        if headless {
            let values = match &required {
                Jval::Array(values) => values.as_slice(),
                value => std::slice::from_ref(value),
            };
            let mut matched = false;
            for value in values {
                if !matches!(value, Jval::Null) {
                    matched |= string(value)? == planet;
                }
            }
            if !matched {
                return Ok(None);
            }
        }
    }
    asset.base.name.clear();
    if let Some(index) = fields
        .iter()
        .position(|(key, _)| key.eq_ignore_ascii_case("name"))
    {
        let (_, name) = fields.remove(index);
        if matches!(name, Jval::String(_) | Jval::Number(_) | Jval::Bool(_)) {
            asset.base.name = string(&name)?;
        }
    }
    Ok(Some(fields))
}

impl DataPatcher {
    pub fn is_applied(&self) -> bool {
        self.applied
    }
    pub fn is_patched(&self, content: &PatchTarget) -> bool {
        self.used_patches.contains(content)
    }
    pub fn added_content(&self) -> &[PatchTarget] {
        &self.added_content
    }

    fn record_init_field(
        &mut self,
        content_type: ContentType,
        id: ContentId,
        field: &str,
        previous: Stored,
    ) {
        let receiver = PatchReceiver::Content(PatchTarget::Other(ContentKey { content_type, id }));
        let path = vec![field.to_owned()];
        if self.recorded.insert((receiver.clone(), path.clone())) {
            self.records.push(PatchRecord {
                receiver,
                path,
                previous,
            });
        }
    }

    fn load_new_bullets(context: &mut PatchContext<'_>, start: Option<usize>) {
        if !context.headless
            && let (Some(combat), Some(start)) = (context.combat.as_deref_mut(), start)
        {
            combat.load_definitions_from(start);
        }
    }

    // DataPatcher.created is only active while constructing patch values.
    // Declared units instead initialize all their weapons during UnitType.init.
    fn created_weapon(
        &mut self,
        weapon: &mut crate::type_::Weapon,
        registry: &ContentRegistry,
        combat: Option<&mut CombatWorld>,
        headless: bool,
    ) -> Result<(), String> {
        weapon.init();
        if matches!(weapon.behavior, crate::type_::weapon::WeaponBehavior::RepairBeam(_)) {
            let combat = combat.ok_or("RepairBeamWeapon requires the live CombatWorld owner")?;
            self.record_init_field(
                ContentType::Bullet,
                weapon.bullet,
                "healPercent",
                Stored::F32(combat.bullet_types[weapon.bullet as usize].heal_percent),
            );
            weapon.init_behavior(combat);
        }
        if !headless && let Some((atlas, _)) = registry.region_source() {
            weapon.load(atlas);
        }
        Ok(())
    }

    fn initialize_new_bullets(
        &mut self,
        context: &mut PatchContext<'_>,
        start: Option<usize>,
    ) -> Option<usize> {
        let start = start?;
        let combat = context.combat.as_deref_mut()?;
        // BulletType.init also clears velocity flags on its fragment. A new
        // bullet can refer to a pre-existing Bullets.* object by name.
        for frag in combat.bullet_types[start..]
            .iter()
            .filter_map(|bullet| bullet.frag_bullet)
            .filter(|&id| (id as usize) < start)
        {
            let original = &combat.bullet_types[frag as usize];
            for (field, value) in [
                ("keepVelocity", original.keep_velocity),
                ("scaleKeepVelocity", original.scale_keep_velocity),
            ] {
                if value {
                    self.record_init_field(ContentType::Bullet, frag, field, Stored::Bool(value));
                }
            }
        }
        combat.initialize_definitions_from(start, |id| {
            let unit = context.units.as_deref()?.unit_type(id);
            Some(unit.lifetime * unit.speed)
        });
        Some(combat.bullet_types.len())
    }

    /// New patch sets replace the old set; original values survive repeated edits
    /// of the same field and are restored in reverse modification order.
    pub fn apply(
        &mut self,
        patches: &mut Vec<PatchAsset>,
        content: &mut [ContentAsset],
        context: &mut PatchContext<'_>,
    ) -> Result<PatchReport, String> {
        self.apply_with_reload(patches, content, context, true)
    }

    pub fn apply_with_reload(
        &mut self,
        patches: &mut Vec<PatchAsset>,
        content: &mut [ContentAsset],
        context: &mut PatchContext<'_>,
        reload_content_world: bool,
    ) -> Result<PatchReport, String> {
        if self.applied {
            self.unapply_with_reload(context, reload_content_world)?;
        }
        let mut report = PatchReport::default();
        if patches.is_empty() && content.is_empty() {
            return Ok(report);
        }
        content.sort_by(|left, right| left.compare_to(right));
        for asset in content.iter_mut() {
            asset.errored = false;
        }
        // Deferred reads can reject a declaration in the middle of an ID
        // sequence. Rebind the remaining declarations against the original
        // loader so references to later siblings use their final ordinals.
        let initialized_bullets = loop {
            let inline_start = context.registry.inline_effects.borrow().len();
            match self.bind_content(content, context, &mut report)? {
                ContentPass::Initialized(count) => break count,
                ContentPass::Rebind => {
                    context
                        .registry
                        .inline_effects
                        .borrow_mut()
                        .truncate(inline_start);
                    self.unapply_with_reload(context, false)?;
                }
            }
        };
        for asset in content.iter() {
            report.warnings.extend(
                asset
                    .warnings
                    .iter()
                    .map(|warning| format!("{}: {warning}", asset.base.path)),
            );
        }
        if reload_content_world && !content.is_empty() {
            fix_content_arrays(context)?;
        }
        let mut registry = context.registry.clone();
        registry.set_data_patch_namespace(
            context.headless,
            context.world.processors.globals.vars.keys(),
        );
        let mut index = 0;
        let planet = context
            .planet
            .and_then(|id| registry.name(ContentType::Planet, id))
            .map(str::to_owned);
        while index < patches.len() {
            let asset = &mut patches[index];
            asset.warnings.clear();
            asset.error = false;
            let fields = match parse_patch(asset, planet.as_deref(), context.headless) {
                Ok(Some(fields)) => fields,
                Ok(None) => {
                    patches.remove(index);
                    report.removed_for_planet += 1;
                    continue;
                }
                Err(error) => {
                    asset.error = true;
                    asset.base.name.clear();
                    asset.warnings.push(error.clone());
                    report.warnings.push(error);
                    index += 1;
                    continue;
                }
            };
            let warning_start = report.warnings.len();
            for (field, value) in &fields {
                if let Err(error) = self.assign_root(
                    context,
                    &mut registry,
                    field.split('.').map(str::to_owned).collect(),
                    value,
                    &mut report,
                ) {
                    report.warnings.push(error);
                }
            }
            asset.json = Jval::Object(fields);
            // warnContext routes nested assignment warnings to the patch being
            // edited as well as the session report used by the native logger.
            asset.warnings.extend_from_slice(&report.warnings[warning_start..]);
            report.applied_assets += 1;
            index += 1;
        }
        if let Some(effects) = context.effects.as_deref_mut() {
            effects.sync_inline_effects(context.registry)?;
        }
        self.initialize_new_bullets(context, initialized_bullets);
        Self::load_new_bullets(context, initialized_bullets);
        context.refresh_ammo_views();
        for content in &self.after_callbacks {
            context.after_patch(content)?;
        }
        if let Some(units) = context.units.as_deref() {
            context.registry.sync_internal_units(units);
        }
        context.sync_java_content()?;
        Ok(report)
    }

    fn bind_content(
        &mut self,
        content: &mut [ContentAsset],
        context: &mut PatchContext<'_>,
        report: &mut PatchReport,
    ) -> Result<ContentPass, String> {
        self.applied = true;
        let original_units = context.registry.count(ContentType::Unit);
        // Registry views share Attribute.all/map during parsing, so the
        // loader's membership copy alone is not an attribute snapshot.
        self.original_registry = Some((context.registry.clone(), context.registry.attributes()));
        self.original_item_count = context.world.items.len();
        self.original_liquid_count = context.world.liquids.len();
        self.original_blocks = context.world.blocks.snapshot_membership();
        self.original_status_count = context
            .units
            .as_deref()
            .map(|units| units.status_effects.len());
        self.original_bullet_count = context
            .combat
            .as_deref()
            .map(|combat| combat.bullet_types.len());
        let mut pending = Vec::new();
        for (index, asset) in content.iter_mut().enumerate() {
            if asset.errored {
                continue;
            }
            asset.content = None;
            asset.warnings.clear();
            if !ContentAsset::LOADABLE_CONTENT.contains(&asset.content_type) {
                let warning = format!(
                    "Content {} is of type '{}', which is not supported. Skipping.",
                    asset.base.path, asset.content_type
                );
                asset.warnings.push(warning);
                continue;
            }
            if matches!(
                asset.content_type,
                ContentType::Item | ContentType::Liquid | ContentType::Block
            ) {
                context.content_array_fix.set(true);
            }
            match super::content_parser::ContentParser::declare(
                asset,
                index,
                context.world,
                context.units.as_deref_mut(),
                context.registry,
                context.combat.as_deref_mut(),
            ) {
                Ok(value) => {
                    asset.warnings.extend_from_slice(&value.warnings);
                    self.added_content.push(value.target.clone());
                    pending.push(value);
                }
                Err(error) => {
                    report.content_error(asset, error);
                }
            }
        }
        context.registry.set_data_patch_namespace(
            context.headless,
            context.world.processors.globals.vars.keys(),
        );
        let mut rejected = false;
        let mut inline_statuses = Vec::new();
        for value in &pending {
            let first_status = context.registry.count(ContentType::Status);
            match super::content_parser::ContentParser::finish_patch_content(
                value,
                context.world,
                context.units.as_deref_mut(),
                context.registry,
                context.combat.as_deref_mut(),
            ) {
                Ok(warnings) => content[value.asset_index].warnings.extend(warnings),
                Err(error) => {
                    report.content_error(&mut content[value.asset_index], error);
                    rejected = true;
                }
            }
            for id in first_status..context.registry.count(ContentType::Status) {
                let key = ContentKey {
                    content_type: ContentType::Status,
                    id: id as ContentId,
                };
                inline_statuses.push(super::content_parser::PendingContent {
                    key,
                    target: PatchTarget::Other(key),
                    asset_index: value.asset_index,
                    fields: Vec::new(),
                    warnings: Vec::new(),
                });
            }
        }
        context.registry.set_current_mod(None);
        if rejected {
            return Ok(ContentPass::Rebind);
        }
        // DataPatcher gathers all dpMod content in ContentLoader type/ID order.
        // Inline statuses follow the declared status files and precede units.
        if !inline_statuses.is_empty() {
            let at = pending.partition_point(|value| value.key.content_type <= ContentType::Status);
            self.added_content
                .splice(at..at, inline_statuses.iter().map(|s| s.target.clone()));
            pending.splice(at..at, inline_statuses);
        }
        let declared_units = context.registry.count(ContentType::Unit);
        for value in &pending {
            if let Err(error) = super::content_parser::initialize_init(
                context.world,
                context.units.as_deref_mut(),
                &value.target,
                context.registry,
                context.combat.as_deref(),
            ) {
                report.content_error(&mut content[value.asset_index], error);
                rejected = true;
            }
        }
        if rejected {
            return Ok(ContentPass::Rebind);
        }
        let initialized_bullets = self.initialize_new_bullets(context, self.original_bullet_count);
        if let Some(units) = context.units.as_deref_mut() {
            units.content_unit_count = context.registry.count(ContentType::Unit);
            // BuildTurret.init appends hidden units after the asset declarations.
            let unit_ids = pending
                .iter()
                .filter(|value| value.key.content_type == ContentType::Unit)
                .map(|value| value.key.id)
                .chain((declared_units..units.content_unit_count).map(|id| id as ContentId));
            for id in unit_ids {
                let unit = units.canonical_unit_type_mut(id)?;
                if let Some(combat) = context.combat.as_deref_mut() {
                    // RepairBeamWeapon.init writes through its BulletType reference.
                    for weapon in &unit.weapons {
                        if matches!(
                            weapon.behavior,
                            crate::type_::weapon::WeaponBehavior::RepairBeam(_)
                        ) {
                            self.record_init_field(
                                ContentType::Bullet,
                                weapon.bullet,
                                "healPercent",
                                Stored::F32(
                                    combat.bullet_types[weapon.bullet as usize].heal_percent,
                                ),
                            );
                        }
                    }
                    unit.init_gameplay(combat);
                    units.estimate_dps(id, &combat.bullet_types);
                } else {
                    unit.init_path_type();
                }
            }
        }
        for value in &pending {
            if let PatchTarget::Block(reference) = &value.target {
                let block = context.world.blocks.resolve_mut(reference);
                crate::content::runtime_context::assign_block_planets(
                    block,
                    &context.world.items,
                    context.planets,
                );
                // CoreBlock.postInit extends the spawn unit's set in place.
                if let (Some(units), Some(LogisticsBlock::Core(core))) = (
                    context.units.as_deref(),
                    context.world.logistics.definition(reference).as_deref(),
                ) {
                    let spawn = units.unit_type(core.unit_type);
                    if !block.shown_planets.is_subset(&spawn.shown_planets) {
                        self.record_init_field(
                            ContentType::Unit,
                            core.unit_type,
                            "shownPlanets",
                            Stored::ContentSet(spawn.shown_planets.clone()),
                        );
                    }
                }
            }
            if let Err(error) = super::content_parser::initialize_post(
                context.world,
                context.units.as_deref_mut(),
                &value.target,
                context.registry,
            ) {
                report.content_error(&mut content[value.asset_index], error);
                rejected = true;
            }
        }
        if rejected {
            return Ok(ContentPass::Rebind);
        }
        // Publish effects in parse order only for the accepted declarations.
        if let Some(effects) = context.effects.as_deref_mut() {
            effects.sync_inline_effects(context.registry)?;
            if let Some(units) = context.units.as_deref_mut()
                && context.combat.is_some()
            {
                for id in original_units..units.content_unit_count {
                    units
                        .canonical_unit_type_mut(id as ContentId)?
                        .init_tread_effect(effects);
                }
            }
        }
        if let Some(units) = context.units.as_deref_mut() {
            for index in declared_units..units.content_unit_count {
                units
                    .canonical_unit_type_mut(index as ContentId)?
                    .post_init();
            }
        }
        // ContentParser stages weather in the registry through postInit.
        // Publish it before global variables or a patch can use its ID.
        if pending
            .iter()
            .any(|value| value.key.content_type == ContentType::Weather)
        {
            let weather = context
                .weather
                .as_deref_mut()
                .ok_or("Weather content requires the live WeatherWorld owner")?;
            self.original_weather_count = Some(weather.definitions.len());
            weather.reconcile_definitions(context.registry.weather_definitions())?;
        }
        for value in &pending {
            let variable = if value.key.content_type == ContentType::Status {
                let status = &context.units.as_deref().unwrap().status_effects[value.key.id as usize];
                format!("@status-{}", status.name)
            } else {
                let name = context
                    .registry
                    .name(value.key.content_type, value.key.id)
                    .unwrap();
                format!("@{name}")
            };
            if !context
                .world
                .processors
                .globals
                .vars
                .contains_key(&variable)
            {
                let added = context.world.processors.globals.put_object(
                    &variable,
                    Some(match &value.target {
                        PatchTarget::Block(reference) => {
                            crate::logic::LogicObject::Block(reference.clone())
                        }
                        PatchTarget::Other(key) => crate::logic::LogicObject::from_content(
                            key.content_type,
                            key.id,
                            &context.world.items,
                            &context.world.liquids,
                        ),
                    }),
                    false,
                );
                self.added_vars.push(added);
            }
            report.added_content.push(value.key);
        }
        for value in &pending {
            // Inline statuses share the declaring asset's index but do not
            // have their own minfo.asset for missing-icon warnings.
            let asset = &mut content[value.asset_index];
            let linked = asset.content.as_ref() == Some(&value.target);
            context.load_content_regions(&value.target, linked.then_some(asset))?;
        }
        context.world.processors.registry = context.registry.clone();
        Self::load_new_bullets(context, self.original_bullet_count);
        Ok(ContentPass::Initialized(initialized_bullets))
    }

    fn assign_root(
        &mut self,
        context: &mut PatchContext<'_>,
        registry: &mut ContentRegistry,
        path: Vec<String>,
        value: &Jval,
        report: &mut PatchReport,
    ) -> Result<(), String> {
        if path.len() < 2 {
            let Jval::Object(values) = value else {
                return Err(format!("Content '{}' cannot be assigned", path.join(".")));
            };
            for (name, value) in values {
                let mut child = path.clone();
                child.extend(name.split('.').map(str::to_owned));
                if let Err(error) = self.assign_root(context, registry, child, value, report) {
                    report.warnings.push(error);
                }
            }
            return Ok(());
        }
        let kind = ContentType::ALL
            .into_iter()
            .find(|kind| !kind.name().contains('_') && kind.name().to_lowercase() == path[0])
            .ok_or_else(|| format!("Invalid content type: {}", path[0]))?;
        let id = registry
            .id(kind, &path[1])
            .ok_or_else(|| format!("No key found: '{}'", path[1]))?;
        let key = ContentKey {
            content_type: kind,
            id,
        };
        let target = if kind == ContentType::Block {
            PatchTarget::Block(registry.block_reference(id))
        } else {
            PatchTarget::Other(key)
        };
        if self.used_patches.insert(target.clone()) {
            self.after_callbacks.push(target.clone());
        }
        if path.len() == 2 {
            let Jval::Object(values) = value else {
                return Err(format!(
                    "Content '{}' cannot be replaced by a scalar",
                    path.join(".")
                ));
            };
            for (name, value) in values {
                let child: Vec<_> = name.split('.').map(str::to_owned).collect();
                if let Err(error) =
                    self.assign_field(context, registry, target.clone(), child, value, report)
                {
                    report.warnings.push(error);
                }
            }
            Ok(())
        } else {
            self.assign_field(context, registry, target, path[2..].to_vec(), value, report)
        }
    }

    fn assign_field(
        &mut self,
        context: &mut PatchContext<'_>,
        registry: &mut ContentRegistry,
        target: PatchTarget,
        mut path: Vec<String>,
        value: &Jval,
        report: &mut PatchReport,
    ) -> Result<(), String> {
        if path.last().is_some_and(String::is_empty) {
            return Ok(());
        }
        let append = path.last().is_some_and(|part| part == "+");
        if append {
            path.pop();
        }
        let ResolvedField { target, path, visited, receiver } = context
            .canonical_path(target, &path, registry, |content, path, previous| {
                self.records.push(PatchRecord {
                    receiver: PatchReceiver::Content(content),
                    path,
                    previous,
                });
            })
            .inspect_err(|error| report.resolution_error(error))?;
        for visited in visited {
            if self.used_patches.insert(visited.clone()) {
                self.after_callbacks.push(visited);
            }
        }
        let key = target.key();
        let (content_target, nested, attributes, requirement_entry, region_entry) = context
            .with_field(&target, &path, registry, |field| {
                Ok((
                    field.content_target(),
                    field.nested(),
                    matches!(field, Field::Attributes(_)),
                    field.requirement_entry(),
                    matches!(field, Field::TextureRegion(_) | Field::TextureRegions(_))
                        && path.last().is_some_and(|name| name.parse::<usize>().is_ok()),
                ))
            })
            .inspect_err(|error| report.resolution_error(error))?;
        let has_constructor =
            matches!(value, Jval::Object(values) if values.iter().any(|(name, _)| name == "type"));
        if has_constructor
            && content_target
                .as_ref()
                .is_some_and(|target| target.key().content_type != ContentType::Bullet)
        {
            return Err(format!("New content must not be instantiated: {}", value.to_plain()));
        }
        // assign resolves a dotted path to its final receiver before choosing
        // the array branch. Only a terminal array index copies the parent array;
        // `items.0.amount` is an ItemStack field and must not replace its array.
        // This record precedes recursive mutation of an existing entry object.
        if requirement_entry || region_entry {
            // A texture matrix owns rows as well as individual frame slots.
            // Keep the original top-level array even across later row changes.
            let indices = if region_entry {
                path.iter()
                    .rev()
                    .take_while(|name| name.parse::<usize>().is_ok())
                    .count()
            } else {
                1
            };
            let parent_path = path[..path.len() - indices].to_vec();
            if !self
                .recorded
                .contains(&(receiver.clone(), parent_path.clone()))
            {
                let previous = context.with_field(&target, &parent_path, registry, |field| {
                    if region_entry {
                        field.snapshot()
                    } else {
                        Ok(field.requirement_parent_snapshot().unwrap())
                    }
                })?;
                self.recorded.insert((receiver.clone(), parent_path.clone()));
                self.records.push(PatchRecord {
                    receiver: receiver.clone(),
                    path: parent_path,
                    previous,
                });
            }
        }
        if !append && !has_constructor {
            if let (Some(next), Jval::Object(values)) = (content_target, value) {
                if self.used_patches.insert(next.clone()) {
                    self.after_callbacks.push(next.clone());
                }
                for (name, value) in values {
                    if let Err(error) = self.assign_field(
                        context,
                        registry,
                        next.clone(),
                        name.split('.').map(str::to_owned).collect(),
                        value,
                        report,
                    ) {
                        report.warnings.push(error);
                    }
                }
                return Ok(());
            }
        }
        if !append && nested && !attributes && !has_constructor {
            if let Jval::Object(values) = value {
                for (name, value) in values {
                    let mut child = path.clone();
                    child.extend(name.split('.').map(str::to_owned));
                    if let Err(error) =
                        self.assign_field(context, registry, target.clone(), child, value, report)
                    {
                        report.warnings.push(error);
                    }
                }
                return Ok(());
            }
        }
        let bullets = context
            .combat
            .as_deref()
            .and_then(|combat| combat.special_bullets);
        let (headless, sound_assets) = registry.patch_audio().unwrap();
        let mut created_statuses = None;
        let result = context.with_assignment_field(&target, &path, registry, |field, mut combat| {
            let requirement_field = field.requirement_field_identity();
            let record = if region_entry {
                // The array copy retains every region identity even if a
                // later patch shrinks the array below this slot's index.
                false
            } else if let Some(identity) = requirement_field {
                !self.recorded_requirement_fields.contains(&identity)
            } else if field.requirement_entry() {
                // Array-slot resetters retain each original receiver/setter;
                // the source does not deduplicate these as reflected fields.
                true
            } else {
                !self.recorded.contains(&(receiver.clone(), path.clone()))
            };
            if record {
                // The original array '+' branch records copyArray before
                // constructing its new array, even though neither mutates the
                // old member sequence. A direct field assignment retains the
                // old array object itself instead.
                let previous = if append {
                    match field.requirement_parent_snapshot() {
                        Some(previous) => previous,
                        None => field
                            .snapshot()
                            .inspect_err(|error| report.unimplemented.push(error.clone()))?,
                    }
                } else {
                    field
                        .snapshot()
                        .inspect_err(|error| report.unimplemented.push(error.clone()))?
                };
                if let Some(identity) = requirement_field {
                    self.recorded_requirement_fields.insert(identity);
                } else if !field.requirement_entry() {
                    self.recorded.insert((receiver.clone(), path.clone()));
                }
                self.records.push(PatchRecord {
                    receiver,
                    path: path.clone(),
                    previous,
                });
            }
            if matches!(
                field,
                Field::TextureRegion(_) | Field::TextureRegions(_) | Field::TextureRegionRows(_)
            ) {
                if matches!(field, Field::TextureRegions(_) | Field::TextureRegionRows(_))
                    && !region_entry
                    && !headless
                    && !append
                    && matches!(value, Jval::Null)
                {
                    return Err(format!("Field '{}' cannot be null.", path.last().unwrap()));
                }
                field.read_regions(value, registry, append, |warning| {
                    report.warnings.push(warning)
                })?;
                return Ok(None);
            }
            if matches!(field, Field::Abilities(_) | Field::Ability(_)) {
                let first_effect = registry.inline_effects.borrow().len();
                let first_bullet = combat.as_deref().map(|owner| owner.bullet_types.len());
                field
                    .assign_ability_patch(
                        value,
                        append,
                        registry,
                        combat.as_deref_mut(),
                        &mut created_statuses,
                        &mut report.warnings,
                    )
                    .inspect_err(|_| {
                        // A rejected list can also have registered an inline effect
                        // or a MoveLightning projectile before its failing entry.
                        registry.inline_effects.borrow_mut().truncate(first_effect);
                        if let (Some(combat), Some(start)) = (combat, first_bullet) {
                            combat.bullet_types.truncate(start);
                        }
                    })?;
                return Ok(None);
            }
            if let Field::Weapons(target) = field {
                let values = match value {
                    Jval::Array(values) => values.as_slice(),
                    value if append => std::slice::from_ref(value),
                    _ => return Err("Expected weapon array".into()),
                };
                let mut entries = super::patch_fields::read_weapons(
                    values, registry, combat.as_deref_mut(), &mut report.warnings,
                )?;
                for weapon in &mut entries {
                    self.created_weapon(weapon, registry, combat.as_deref_mut(), headless)?;
                }
                if append {
                    target.extend(entries);
                } else {
                    *target = entries;
                }
                return Ok(None);
            }
            if append {
                field
                    .append_with_bullets_and_combat(
                        value, registry, bullets, combat, &mut report.warnings,
                    )
                    .map(|()| None)
            } else if let Field::Weapon(target) = field {
                let mut weapon = super::patch_fields::read_weapon(
                    value, registry, combat.as_deref_mut(), &mut report.warnings,
                )?;
                self.created_weapon(&mut weapon, registry, combat, headless)?;
                *target = weapon;
                Ok(None)
            } else if let Field::Consumers(world, reference) = field {
                super::patch_consumers::apply_with_warnings(
                    world, &reference, value, registry, &mut report.warnings,
                )?;
                Ok(None)
            } else {
                field.assign_with_assets_and_combat(
                    value,
                    registry,
                    bullets,
                    sound_assets,
                    headless,
                    combat,
                )
            }
        });
        match result {
            Ok(warning) => {
                if let Some(statuses) = created_statuses {
                    statuses.publish(registry, context);
                }
                if let Some(warning) = warning {
                    report.warnings.push(warning);
                }
                report.assignments += 1;
                Ok(())
            }
            Err(error) => {
                if diagnostics::missing_implementation(&error) {
                    report.unimplemented.push(error.clone());
                }
                Err(format!(
                    "Failed to assign {}#{}.{}: {error}",
                    key.content_type.name(),
                    key.id,
                    path.join(".")
                ))
            }
        }
    }

    pub fn unapply(&mut self, context: &mut PatchContext<'_>) -> Result<(), String> {
        self.unapply_with_reload(context, true)
    }

    pub fn unapply_with_reload(
        &mut self,
        context: &mut PatchContext<'_>,
        reload_content_world: bool,
    ) -> Result<(), String> {
        if !self.applied {
            return Ok(());
        }
        let (original_registry, original_attributes) = self.original_registry.take().unwrap();
        for reference in context.world.blocks.snapshot_membership() {
            let block = context.world.resolve_block_mut(&reference);
            if block.content.is_patch_content() {
                block.content.removed = true;
            } else if block.synthetic()
                && let Some(crate::io::type_io::Object::Content(kind, id)) =
                    block.last_config.as_deref()
                && (original_registry.count(*kind)..context.registry.count(*kind))
                    .contains(&(*id as usize))
            {
                // Unlike a Block reference, this ordinal could already denote
                // a replacement when the editor eventually fixes its arrays.
                block.last_config = None;
            }
        }
        if let Some(start) = self.original_weather_count {
            let weather = context
                .weather
                .as_deref_mut()
                .ok_or("Missing added weather owner during unapply")?;
            for definition in &mut weather.definitions[start..] {
                definition.removed = true;
            }
        }
        for target in &self.added_content {
            match target {
                PatchTarget::Block(_) => {}
                PatchTarget::Other(key) => match key.content_type {
                    ContentType::Item => context.world.items[key.id as usize].removed = true,
                    ContentType::Liquid => context.world.liquids[key.id as usize].removed = true,
                    ContentType::Status => {
                        context
                            .units
                            .as_deref_mut()
                            .ok_or("Missing added status owner during unapply")?
                            .status_effects[key.id as usize]
                            .removed = true
                    }
                    _ => {}
                },
            }
        }
        // Restoring loader membership never destroys original Block bodies/configurations.
        // Keep patch names available to resetters resolving keys such as ammoTypes.<item>.
        let mut reset_registry = std::mem::replace(context.registry, original_registry);
        reset_registry.set_data_patch_namespace(
            context.headless,
            context.world.processors.globals.vars.keys(),
        );
        context
            .world
            .blocks
            .restore_membership(std::mem::take(&mut self.original_blocks));
        context.world.processors.registry = context.registry.clone();
        self.applied = false;
        for record in self.records.drain(..).rev() {
            if record.previous.restore_requirement_receiver() {
                continue;
            }
            let restore = |field: Field<'_>| field.restore(record.previous, &reset_registry);
            let result = match record.receiver {
                PatchReceiver::Content(target) => {
                    context.with_field(&target, &record.path, &reset_registry, restore)
                }
                PatchReceiver::Consumer(consumer) => super::patch_consumers::with_field(
                    &consumer, &record.path[1..], &reset_registry, restore,
                ),
            };
            if let Err(error) = result {
                crate::arc::util::log::error!("Failed to un-apply patch: {error}");
            }
        }
        // Attribute reset runs last: dotted paths still need their patch IDs.
        context.registry.restore_attributes(original_attributes);
        for variable in self.added_vars.drain(..) {
            context.world.processors.globals.remove_var(&variable);
        }
        let added_units =
            context.registry.count(ContentType::Unit)..reset_registry.count(ContentType::Unit);
        if !added_units.is_empty() {
            // Unit.requirements appends directly to an existing factory or
            // reconstructor, outside the reflected-field resetter list.
            for definition in context.world.payloads.definitions.values() {
                let block = context.world.blocks.resolve_mut(definition.content_ref());
                if block.content.removed {
                    continue;
                }
                match &mut *definition.borrow_mut() {
                    PayloadDefinition::Units(UnitDefinition::Factory(factory)) => {
                        let before = factory.plans.len();
                        factory
                            .plans
                            .retain(|plan| !added_units.contains(&(plan.unit as usize)));
                        if factory.plans.len() != before {
                            factory.init_capacities(block, self.original_item_count);
                        }
                    }
                    PayloadDefinition::Units(UnitDefinition::Reconstructor(reconstructor)) => {
                        reconstructor
                            .upgrades
                            .retain(|[_, to]| !added_units.contains(&(*to as usize)));
                    }
                    _ => {}
                }
            }
        }
        context.refresh_ammo_views();
        for target in &self.after_callbacks {
            context.after_patch(target)?;
        }
        self.after_callbacks.clear();
        self.used_patches.clear();
        self.recorded.clear();
        self.recorded_requirement_fields.clear();
        if reload_content_world {
            fix_content_arrays(context)?;
        }
        for target in self.added_content.drain(..) {
            if let PatchTarget::Block(reference) = target {
                context
                    .world
                    .logistics
                    .mass_driver_bullets
                    .remove(&reference.object_id());
            }
        }
        // Unapply removes loader membership, not the objects retained by scripts or LVars.
        context
            .world
            .retire_resources(self.original_item_count, self.original_liquid_count);
        if let Some(units) = context.units.as_deref_mut() {
            units.content_unit_count = context.registry.count(ContentType::Unit);
            // Includes the implicit unit declarations made by BuildTurret.init.
            for index in added_units {
                units.unit_types.remove(&(index as ContentId));
            }
            context.registry.sync_internal_units(units);
        }
        if let (Some(combat), Some(count)) = (
            context.combat.as_deref_mut(),
            self.original_bullet_count.take(),
        ) {
            combat.bullet_types.truncate(count);
        }
        if let (Some(units), Some(original_status_count)) =
            (context.units.as_deref_mut(), self.original_status_count)
        {
            units.status_effects.truncate(original_status_count);
            for effect in &mut units.status_effects {
                effect
                    .opposites
                    .retain(|id| (*id as usize) < original_status_count);
                effect
                    .affinities
                    .retain(|id| (*id as usize) < original_status_count);
                effect
                    .transitions
                    .retain(|id, _| (*id as usize) < original_status_count);
            }
        }
        // WeatherState stores a definition ordinal. Retire all states using
        // the removed suffix before another patch can reuse those ordinals.
        if let Some(start) = self.original_weather_count.take() {
            let weather = context.weather.as_deref_mut().unwrap();
            for reference in weather.group.copy() {
                if weather.resolve(&reference.0).weather as usize >= start {
                    weather.discard_ref(context.world, &reference.0);
                }
            }
            weather.retire_definitions(start);
        }
        context.sync_java_content()?;
        Ok(())
    }
}

fn replacement_block(context: &PatchContext<'_>, original: &ContentRef) -> ContentRef {
    let old = context.world.resolve_block(original);
    let Some(id) = context.registry.id(ContentType::Block, &old.name) else {
        return context.world.block_ref(crate::content::Blocks::AIR);
    };
    let replacement = context.registry.block_reference(id);
    if context.world.blocks.class(&replacement) == context.world.blocks.class(original) {
        replacement
    } else {
        context.world.block_ref(crate::content::Blocks::AIR)
    }
}

pub(super) fn check_content_array_capacity(
    block: &mut crate::world::Block,
    logistics: &LogisticsRuntime,
    payloads: &PayloadRuntime,
    item_count: usize,
    liquid_count: usize,
) {
    block.check_content_array_capacity(item_count, liquid_count);
    logistics.check_content_array_capacity(&block.reference(), item_count, liquid_count);
    if let Some(definition) = payloads.definitions.get(&block.object_id()) {
        if let PayloadDefinition::Units(config) = &mut *definition.borrow_mut() {
            config.check_content_array_capacity(item_count);
        }
    }
}

pub fn fix_content_arrays(context: &mut PatchContext<'_>) -> Result<(), String> {
    if !context.content_array_fix.get() {
        return Ok(());
    }
    let item_count = context.registry.count(ContentType::Item);
    let liquid_count = context.registry.count(ContentType::Liquid);
    context.world.item_count = item_count;
    context.world.liquid_count = liquid_count;
    for reference in context.world.blocks.snapshot_membership() {
        let block = context.world.resolve_block(&reference);
        if !block.synthetic() {
            continue;
        }
        let clear_config = block
            .last_config
            .as_deref()
            .is_some_and(|config| match config {
                crate::io::type_io::Object::Block(original) => {
                    context.world.resolve_block(original).content.removed
                }
                _ => false,
            });
        let block = context.world.blocks.resolve_mut(&reference);
        if clear_config {
            block.last_config = None;
        }
        check_content_array_capacity(
            block,
            &context.world.logistics,
            &context.world.payloads,
            item_count,
            liquid_count,
        );
    }
    if context.editor && !context.headless {
        let size = context.world.width() * context.world.height();
        for index in 0..size as usize {
            let tile = context.world.tiles.geti(index).object_ref();
            let floor = context.world.resolve_tile(&tile).floor.clone();
            if context.world.resolve_block(&floor).content.removed {
                let mapped = replacement_block(context, &floor);
                context.world.set_floor_on_tile(&tile, mapped);
            }
            let overlay = context.world.resolve_tile(&tile).overlay.clone();
            if context.world.resolve_block(&overlay).content.removed {
                let mapped = replacement_block(context, &overlay);
                context.world.set_overlay_on_tile(&tile, mapped);
            }
            let block = context.world.resolve_tile(&tile).block.clone();
            if context.world.resolve_block(&block).content.removed {
                let mapped = replacement_block(context, &block);
                if mapped == context.world.block_ref(crate::content::Blocks::AIR) {
                    let host = context.world_lifecycle.as_deref_mut().ok_or(
                        "Editor data patch removal requires its actual world lifecycle host",
                    )?;
                    let units = context
                        .units
                        .as_deref_mut()
                        .ok_or("Editor data patch removal requires the actual UnitWorld")?;
                    let combat = context
                        .combat
                        .as_deref_mut()
                        .ok_or("Editor data patch removal requires the actual CombatWorld")?;
                    host.remove_tile(
                        context.world,
                        units,
                        combat,
                        context.effects.as_deref_mut().unwrap(),
                        context.registry,
                        context.planets,
                        context.sector_presets,
                        &tile,
                    )
                    .map_err(|error| error.to_string())?;
                } else {
                    context
                        .world
                        .resolve_tile_mut(&tile)
                        .update_block_reference(mapped);
                }
            }
            let building = context.world.resolve_tile(&tile).build.clone();
            if let Some(reference) = building {
                let units = context
                    .units
                    .as_deref_mut()
                    .ok_or("Editor data patch modules require the actual UnitWorld")?;
                let building = context
                    .world
                    .resolve_building_ref_mut(units, &reference, None);
                if building.tile_ref() != &tile {
                    continue;
                }
                if let Some(items) = &mut building.items {
                    items.check_array_capacity(item_count);
                }
                // DataPatcher.java passes items to both original building modules.
                if let Some(liquids) = &mut building.liquids {
                    liquids.check_array_capacity(item_count);
                }
            }
        }
    }
    context.content_array_fix.set(false);
    Ok(())
}

#[cfg(test)]
mod block_tests {
    use super::*;
    use crate::{
        content::{Bullets, Items},
        entities::bullet::BulletDefinition,
        type_::weather::ParticleWeather,
        world::{Block, BlockClass, BlockStore, blocks::defense::turrets::TurretDefinition},
    };

    #[test]
    fn weather_patch_mutates_the_live_definition_and_restores_it() {
        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let id = registry.register(ContentType::Weather, "storm").unwrap();
        let mut weather = ParticleWeather::new(id, "storm");
        weather.duration = 777.0;
        let original_density = match &weather.kind {
            crate::type_::weather::WeatherKind::Particle(particle) => particle.density,
            _ => unreachable!(),
        };
        logic.weather.definitions.push(weather);
        let mut patches = vec![PatchAsset::new(
            "weather.storm.duration: 4321\nweather.storm.density: 1500".into(),
            || "weather-definition".into(),
        )];
        let mut patcher = DataPatcher::default();
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );

        let report = patcher.apply(&mut patches, &mut [], &mut context).unwrap();
        assert_eq!(report.assignments, 2, "{report:?}");
        assert!(report.unimplemented.is_empty(), "{report:?}");
        let weather = &context.weather.as_deref().unwrap().definitions[id as usize];
        assert_eq!(weather.duration, 4321.0);
        let crate::type_::weather::WeatherKind::Particle(particle) = &weather.kind else {
            unreachable!()
        };
        assert_eq!(particle.density, 1500.0);

        patcher.unapply(&mut context).unwrap();
        let weather = &context.weather.as_deref().unwrap().definitions[id as usize];
        assert_eq!(weather.duration, 777.0);
        let crate::type_::weather::WeatherKind::Particle(particle) = &weather.kind else {
            unreachable!()
        };
        assert_eq!(particle.density, original_density);
    }

    #[test]
    fn weather_assets_are_live_before_patching_and_retire_only_their_own_states() {
        use crate::type_::weather::WeatherKind;

        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let base = registry.register(ContentType::Weather, "storm").unwrap();
        let mut storm = ParticleWeather::new(base, "storm");
        registry.bind_weather(storm.clone());
        storm.duration = 777.0;
        logic.weather.definitions.push(storm);
        let existing = logic.weather.create(&mut logic.world, base, 1.0, 400.0);
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let mut patcher = DataPatcher::default();
        for (name, class, field) in [
            ("dust", "ParticleWeather", "force"),
            ("drizzle", "RainWeather", "stroke"),
        ] {
            let mut assets = [ContentAsset::new(
                &format!("{name}.json"),
                ContentType::Weather,
                format!(r#"{{"type":"{class}","density":50,"duration":100}}"#),
            )];
            let mut patches = vec![PatchAsset::new(
                format!(
                    "weather.dp-{name}.duration: 500\nweather.dp-{name}.{field}: 2.5\n\
                     weather.storm.duration: 200"
                ),
                || "weather-asset".into(),
            )];
            let report = patcher
                .apply(&mut patches, &mut assets, &mut context)
                .unwrap();
            assert!(report.unimplemented.is_empty(), "{report:?}");
            assert_eq!(report.assignments, 3, "{report:?}");
            let full_name = format!("dp-{name}");
            let id = context
                .registry
                .id(ContentType::Weather, &full_name)
                .unwrap();
            assert_eq!(id, base + 1);
            let variable = format!("@{full_name}");
            assert_eq!(
                context.world.processors.globals.vars[&variable]
                    .borrow()
                    .objval,
                Some(crate::logic::LogicObject::Content {
                    kind: ContentType::Weather as u8,
                    id
                })
            );
            let weather = context.weather.as_deref_mut().unwrap();
            assert_eq!(weather.definitions[base as usize].duration, 200.0);
            let definition = &weather.definitions[id as usize];
            assert_eq!(definition.id, id);
            assert_eq!(definition.name, full_name);
            assert_eq!(definition.database_category.as_deref(), Some("weather"));
            assert_eq!(definition.duration, 500.0);
            let values = match (&definition.kind, class) {
                (WeatherKind::Particle(p), "ParticleWeather") => (p.density, p.force),
                (WeatherKind::Rain(r), "RainWeather") => (r.density, r.stroke),
                _ => unreachable!(),
            };
            assert_eq!(values, (50.0, 2.5));
            let state = weather.create(context.world, id, 1.0, definition.duration);
            assert!(weather.is_active(id));
            assert_eq!(weather.instance(id).unwrap().id, state);
            assert_eq!(weather.states[&state].life, 500.0);
            weather.create(context.world, id, 0.5, 300.0);
            assert_eq!(weather.group.size(), 3);

            patcher.unapply(&mut context).unwrap();
            assert!(
                context
                    .registry
                    .id(ContentType::Weather, &full_name)
                    .is_none()
            );
            assert!(
                !context
                    .world
                    .processors
                    .globals
                    .vars
                    .contains_key(&variable)
            );
            let weather = context.weather.as_deref().unwrap();
            assert_eq!(weather.definitions.len(), 1);
            assert_eq!(weather.definitions[base as usize].duration, 777.0);
            assert!(!weather.is_active(id));
            assert_eq!(weather.group.size(), 1);
            assert_eq!(weather.group.index(0).0, weather.states[&existing].identity);
            assert_eq!(weather.states.len(), 1);
            assert_eq!(weather.instance(base).unwrap().life, 400.0);
        }
    }

    fn owners() -> (Logic, ContentRegistry, Planets, SectorPresets) {
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let items = Items::load(&mut registry).unwrap().all;
        let mut world = World::new(blocks, items.len(), 0);
        world.items = items;
        let mut logic = Logic::new(world, Vec::new(), 0);
        Bullets::load(&mut logic.combat);
        let planets = Planets { all: Vec::new() };
        let presets = SectorPresets {
            all: Vec::new(),
            submissions: Default::default(),
        };
        (logic, registry, planets, presets)
    }

    #[test]
    fn command_and_stance_patches_follow_live_references_and_rollback() {
        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let world = &mut logic.world;
        world.unit_commands = UnitCommand::load_all(&mut registry).unwrap();
        world.unit_stances =
            UnitStance::load_all(&mut registry, &mut world.unit_commands, &world.items).unwrap();
        world.unit_stances.init_all();
        let copper = registry.id(ContentType::UnitStance, "item-copper").unwrap() as usize;
        let mut patches = vec![PatchAsset::new(
            r#"{
                "unitcommand.move.drawTarget": false,
                "unitcommand.move.extraStances.+": "patrol",
                "unitcommand.move.extraStances.0.toggle": false,
                "unitstance.patrol.incompatibleCommands": ["mine"],
                "unitstance.item-copper.icon": "star",
                "unitcommand.move.name": "other"
            }"#
            .into(),
            || "command-stance".into(),
        )];
        let mut patcher = DataPatcher::default();
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let report = patcher.apply(&mut patches, &mut [], &mut context).unwrap();
        assert_eq!(report.assignments, 5, "{report:?}");
        assert!(report.unimplemented.is_empty(), "{report:?}");
        assert_eq!(report.warnings.len(), 1, "{report:?}");
        assert!(report.warnings[0].contains("@NoPatch"));
        let command = &context.world.unit_commands[UnitCommand::MOVE as usize];
        assert_eq!(command.name, "move");
        assert!(!command.draw_target);
        assert_eq!(command.extra_stances, [UnitStance::PATROL]);
        let patrol = &context.world.unit_stances.all[UnitStance::PATROL as usize];
        assert!(!patrol.toggle);
        assert_eq!(patrol.incompatible_commands, [UnitCommand::MINE]);
        assert!(!patrol.incompatible_command_bits.get(UnitCommand::MINE));
        assert!(patrol.incompatible_command_bits.get(UnitCommand::REPAIR));
        assert_eq!(context.world.unit_stances.all[copper].icon, "star");

        patcher.unapply(&mut context).unwrap();
        let command = &context.world.unit_commands[UnitCommand::MOVE as usize];
        assert!(command.draw_target);
        assert!(command.extra_stances.is_empty());
        let patrol = &context.world.unit_stances.all[UnitStance::PATROL as usize];
        assert!(patrol.toggle);
        assert_eq!(
            patrol.incompatible_commands,
            [
                UnitCommand::REPAIR,
                UnitCommand::ASSIST,
                UnitCommand::REBUILD
            ]
        );
        assert_eq!(context.world.unit_stances.all[copper].icon, "item-copper");
    }

    #[test]
    fn unapply_removes_patch_unit_plans_from_existing_production_blocks() {
        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let mut install = |class, name: &str| {
            let id = registry.register(ContentType::Block, name).unwrap();
            let reference =
                crate::modding::block_content::install(&mut logic.world, class, id, name, None)
                    .unwrap();
            registry.bind_block(reference.clone());
            crate::modding::block_content::initialize(
                &mut logic.world,
                &reference,
                Some(&mut logic.units),
                &mut registry,
                None,
            )
            .unwrap();
            reference
        };
        let factory = install(BlockClass::UnitFactory, "factory");
        let rebuilder = install(BlockClass::Reconstructor, "rebuilder");
        let placeholder = logic.combat.special_bullets.unwrap().placeholder as usize;
        let original_heal = logic.combat.bullet_types[placeholder].heal_percent;
        let mut assets = [
            ContentAsset::new("ore.json", ContentType::Item, "{}".into()),
            ContentAsset::new(
                "worker.json",
                ContentType::Unit,
                r#"{
                    "type":"legs",
                    "requirements":{"block":"factory","requirements":["ore/9"]},
                    "weapons":[{"type":"RepairBeamWeapon","fractionRepairSpeed":0.25}]
                }"#
                .into(),
            ),
            ContentAsset::new(
                "upgraded.json",
                ContentType::Unit,
                r#"{"requirements":{"block":"rebuilder","previous":"worker"}}"#.into(),
            ),
        ];
        let mut patcher = DataPatcher::default();
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let report = patcher
            .apply(&mut Vec::new(), &mut assets, &mut context)
            .unwrap();
        assert!(report.unimplemented.is_empty(), "{report:?}");
        let ore = context.registry.id(ContentType::Item, "dp-ore").unwrap() as usize;
        let worker = context.registry.id(ContentType::Unit, "dp-worker").unwrap();
        let upgraded = context
            .registry
            .id(ContentType::Unit, "dp-upgraded")
            .unwrap();
        let factory_def = context.world.payloads.definitions[&factory.object_id()].clone();
        let rebuilder_def = context.world.payloads.definitions[&rebuilder.object_id()].clone();
        let unit = context.units.as_deref().unwrap().unit_type(worker);
        assert!(unit.allow_leg_step && unit.can_heal);
        assert_eq!(unit.database_tag.as_deref(), Some("unit-ground"));
        assert_eq!(
            context.combat.as_deref().unwrap().bullet_types[placeholder].heal_percent,
            0.25
        );
        assert!(matches!(&*factory_def.borrow(),
            PayloadDefinition::Units(UnitDefinition::Factory(f))
            if f.plans[0].unit == worker && f.capacities[ore] == 18));
        assert!(matches!(&*rebuilder_def.borrow(),
            PayloadDefinition::Units(UnitDefinition::Reconstructor(r))
            if r.upgrade(worker) == Some(upgraded)));
        patcher.unapply(&mut context).unwrap();
        assert_eq!(
            context.combat.as_deref().unwrap().bullet_types[placeholder].heal_percent,
            original_heal
        );
        assert!(matches!(&*factory_def.borrow(),
            PayloadDefinition::Units(UnitDefinition::Factory(f))
            if f.plans.is_empty() && f.capacities.len() == ore));
        assert_eq!(context.world.resolve_block(&factory).item_capacity, 10);
        assert!(matches!(&*rebuilder_def.borrow(),
            PayloadDefinition::Units(UnitDefinition::Reconstructor(r)) if r.upgrades.is_empty()));
    }

    #[test]
    fn attribute_names_outlive_field_resetters_but_not_the_patch() {
        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let original = registry.attribute_id("mod-ore");
        let shared = registry.clone();
        let air = registry.block_reference(0);
        logic
            .world
            .resolve_block_mut(&air)
            .attributes
            .set(original, 8.0);
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let mut assets = [ContentAsset::new(
            "vein.json",
            ContentType::Block,
            r#"{"attributes":{"ore-richness":2}}"#.into(),
        )];
        let mut patches = vec![PatchAsset::new(
            r#"{"block.air.attributes":{"drizzle":1.25},"block.air.attributes.mod-ore":4,
                "block.air.attributes.drizzle":"3","block.air.attributes.unknown":7}"#.into(),
            || "attribute-values".into(),
        )];
        let mut patcher = DataPatcher::default();
        let report = patcher
            .apply(&mut patches, &mut assets, &mut context)
            .unwrap();
        assert_eq!(report.assignments, 2, "{report:?}");
        assert_eq!(report.warnings.len(), 2, "{report:?}");
        assert!(!shared.attributes().exists("unknown"));
        let drizzle = shared.attributes().get("drizzle").id;
        assert_eq!(shared.attributes().get("ore-richness").id, original + 1);
        let values = &context.world.resolve_block(&air).attributes;
        assert_eq!((values.get(original), values.get(drizzle)), (4.0, 1.25));
        patcher.unapply(&mut context).unwrap();
        let values = &context.world.resolve_block(&air).attributes;
        assert_eq!((values.get(original), values.get(drizzle)), (8.0, 0.0));
        assert!(!shared.attributes().exists("ore-richness"));
        assert!(!shared.attributes().exists("drizzle"));
        assert_eq!(context.registry.attribute_id("other"), original + 1);
    }

    #[test]
    fn rejected_units_leave_no_holes_before_build_turret_init() {
        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let mut assets = [
            ContentAsset::new("bad.json", ContentType::Unit, r#"{"type":"bad"}"#.into()),
            ContentAsset::new(
                "invalid.json",
                ContentType::Unit,
                r#"{"template":{}}"#.into(),
            ),
            ContentAsset::new(
                "bad-field.json",
                ContentType::Unit,
                r#"{"speed":{}}"#.into(),
            ),
            ContentAsset::new(
                "builder.json",
                ContentType::Block,
                r#"{"type":"BuildTurret"}"#.into(),
            ),
        ];
        let mut patcher = DataPatcher::default();
        let report = patcher
            .apply(&mut Vec::new(), &mut assets, &mut context)
            .unwrap();
        assert!(report.unimplemented.is_empty(), "{report:?}");
        assert_eq!(report.warnings.len(), 3);
        assert_eq!(assets.iter().filter(|asset| asset.errored).count(), 3);
        assert!(assets.iter().filter(|asset| asset.errored).all(|asset| asset.content.is_none()));
        assert!(context.registry.by_name("dp-bad").is_none());
        assert!(context.registry.by_name("dp-invalid").is_none());
        assert!(context.registry.by_name("dp-bad-field").is_none());
        assert_eq!(
            context.registry.names(ContentType::Unit),
            &["turret-unit-dp-builder"]
        );
        let units = context.units.as_deref().unwrap();
        assert_eq!(units.content_unit_count, 1);
        assert!(units.unit_type(0).internal);
        patcher.unapply(&mut context).unwrap();
        assert_eq!(context.registry.count(ContentType::Unit), 0);
    }

    #[test]
    fn retired_factory_keeps_its_own_plan_items_during_after_patch() {
        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let mut assets = [
            ContentAsset::new("ore.json", ContentType::Item, "{}".into()),
            ContentAsset::new("worker.json", ContentType::Unit, "{}".into()),
            ContentAsset::new(
                "factory.json",
                ContentType::Block,
                r#"{
                    "type":"UnitFactory","health":125,
                    "plans":[{"unit":"worker","requirements":["ore/8"]}]
                }"#
                .into(),
            ),
        ];
        let mut patches = vec![PatchAsset::new(
            r#"{"block.dp-factory.health":275}"#.into(),
            || "health".into(),
        )];
        let mut patcher = DataPatcher::default();
        let report = patcher
            .apply(&mut patches, &mut assets, &mut context)
            .unwrap();
        assert!(report.unimplemented.is_empty(), "{report:?}");
        let id = context
            .registry
            .id(ContentType::Block, "dp-factory")
            .unwrap();
        let factory = context.registry.block_reference(id);
        let ore = context.registry.id(ContentType::Item, "dp-ore").unwrap() as usize;
        assert_eq!(context.world.resolve_block(&factory).health, 275);
        patcher.unapply(&mut context).unwrap();
        let retired = context.world.resolve_block(&factory);
        assert!(retired.content.removed);
        assert_eq!(retired.health, 125);
        assert_eq!(context.registry.count(ContentType::Item), ore);
        let config = context.world.payloads.definitions[&factory.object_id()].borrow();
        assert!(
            matches!(&*config, PayloadDefinition::Units(UnitDefinition::Factory(f))
            if f.capacities[ore] == 16)
        );
    }

    #[test]
    fn bullet_after_patch_only_refreshes_visited_range_for_shared_spawn_unit() {
        use crate::{
            entities::bullet::BulletType,
            type_::{UnitType, Weapon},
        };

        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let missile = registry.register(ContentType::Unit, "missile").unwrap();
        let mut unit = UnitType::new(missile, "missile");
        unit.lifetime = 12.0;
        unit.speed = 2.0;
        logic.units.unit_types.insert(missile, unit.into());

        let shot = BulletType {
            spawn_unit: Some(missile),
            ..BulletType::default()
        };
        let visited = logic.combat.allocate_definition(shot.clone().into());
        let unvisited = logic.combat.allocate_definition(shot.into());
        logic.combat.initialize_definitions(|id| {
            let unit = logic.units.unit_type(id);
            unit.lifetime * unit.speed
        });
        let launcher = registry.register(ContentType::Unit, "launcher").unwrap();
        let mut unit = UnitType::new(launcher, "launcher");
        for bullet in [visited, unvisited] {
            unit.weapons.push(Weapon {
                bullet,
                ..Weapon::default()
            });
        }
        logic.units.unit_types.insert(launcher, unit.into());

        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let mut patches = vec![PatchAsset::new(
            "unit.launcher.weapons.0.bullet.spawnUnit.speed: 5".into(),
            || "shared-missile".into(),
        )];
        let mut patcher = DataPatcher::default();
        let ranges = |context: &PatchContext<'_>| {
            let bullets = &context.combat.as_deref().unwrap().bullet_types;
            [visited, unvisited].map(|id| bullets[id as usize].range)
        };
        assert_eq!(ranges(&context), [24.0, 24.0]);
        let report = patcher.apply(&mut patches, &mut [], &mut context).unwrap();
        assert_eq!(report.assignments, 1, "{report:?}");
        assert_eq!(
            context.units.as_deref().unwrap().unit_type(missile).speed,
            5.0
        );
        assert_eq!(ranges(&context), [60.0, 24.0]);

        patcher.unapply(&mut context).unwrap();
        assert_eq!(
            context.units.as_deref().unwrap().unit_type(missile).speed,
            2.0
        );
        assert_eq!(ranges(&context), [24.0, 24.0]);
    }

    #[test]
    fn patch_turret_units_and_projectiles_share_runtime_owners_and_unload() {
        let (mut logic, mut registry, mut planets, mut presets) = owners();
        let symbols = logic.combat.special_bullets.unwrap();
        let original_bullets = logic.combat.bullet_types.len();
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let mut assets = [
            ("builder.json", r#"{"type":"BuildTurret","range":160}"#),
            ("driver.json", r#"{"type":"MassDriver"}"#),
            (
                "gun.json",
                r#"{"type":"ItemTurret","ammoTypes":{"copper":{
                "speed":4,"lifetime":18,"fragBullet":"placeholder"
            }}}"#,
            ),
        ]
        .map(|(path, json)| ContentAsset::new(path, ContentType::Block, json.into()));
        let mut patches = vec![PatchAsset::new(
            r#"{
                "block.dp-builder.buildSpeed": 4.5,
                "block.dp-driver.bullet": {"type":"MassDriverBolt","speed":5,"lifetime":9},
                "block.dp-driver.bullet.damage": 41,
                "block.dp-gun.ammoTypes.copper.ammoMultiplier": 5,
                "block.dp-gun.ammoTypes.copper.fragBullet": {"type":"basic","speed":3,"lifetime":2}
            }"#
            .into(),
            || "projectile-owners".into(),
        )];
        let mut patcher = DataPatcher::default();
        // The next application reuses ordinals but not the retired Block identities.
        for _ in 0..2 {
            let report = patcher
                .apply(&mut patches, &mut assets, &mut context)
                .unwrap();
            assert!(report.unimplemented.is_empty(), "{report:?}");
            assert_eq!(report.assignments, 5, "{report:?}");
            let unit_id = context
                .registry
                .id(ContentType::Unit, "turret-unit-dp-builder")
                .unwrap();
            let units = context.units.as_deref().unwrap();
            assert_eq!(units.content_unit_count, 1);
            let unit = units.unit_type(unit_id);
            assert!(unit.hidden && unit.internal);
            assert_eq!((unit.build_speed, unit.build_range), (4.5, 160.0));
            let block = |name| {
                context
                    .registry
                    .block_reference(context.registry.id(ContentType::Block, name).unwrap())
            };
            let driver = block("dp-driver");
            let gun = block("dp-gun");
            let bullets = &context.combat.as_deref().unwrap().bullet_types;
            let bolt = context.world.logistics.mass_driver_bullets[&driver.object_id()];
            let bolt = &bullets[bolt as usize];
            assert!(matches!(bolt, BulletDefinition::MassDriver(_)));
            assert_eq!((bolt.damage, bolt.range), (41.0, 45.0));
            {
                let turret = context.world.defense.turrets.blocks[&gun.object_id()].borrow();
                let TurretDefinition::Item(turret) = &*turret else {
                    unreachable!()
                };
                assert_eq!(turret.ammo_multipliers[&Items::COPPER], 5.0);
                let shot = &bullets[turret.bullet(Items::COPPER).unwrap() as usize];
                assert_eq!(shot.range, 72.0);
                assert_eq!(bullets[shot.frag_bullet.unwrap() as usize].range, 6.0);
            }
            assert!(!bullets[symbols.placeholder as usize].keep_velocity);
            patcher.unapply(&mut context).unwrap();
            assert_eq!(context.registry.count(ContentType::Unit), 0);
            let units = context.units.as_deref().unwrap();
            assert_eq!(units.content_unit_count, 0);
            assert!(!units.unit_types.contains_key(&unit_id));
            assert!(
                !context
                    .world
                    .logistics
                    .mass_driver_bullets
                    .contains_key(&driver.object_id())
            );
            let bullets = &context.combat.as_deref().unwrap().bullet_types;
            assert_eq!(bullets.len(), original_bullets);
            assert!(bullets[symbols.placeholder as usize].keep_velocity);
        }
    }
}

#[cfg(test)]
mod campaign_tests {
    use super::*;
    use crate::{
        content::SectorPresets, core::ContentLoader, modding::data::PatchAsset, type_::SectorPreset,
    };

    #[test]
    fn patch_block_post_init_assigns_planet_tabs_and_uses_registered_sounds() {
        use crate::{content::UnitTypes, type_::UnitType};
        let mut loader = ContentLoader::new();
        let mut base = loader.create_base_content().unwrap();
        let mut units = UnitWorld::new(
            base.world.sync_entities.clone(),
            base.world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            loader.registry.count(ContentType::Unit),
        );
        let mut spawn = UnitType::new(UnitTypes::BETA, "beta");
        spawn.shown_planets.insert(Planets::EREKIR);
        units.unit_types.insert(spawn.id, spawn.into());
        base.world
            .processors
            .globals
            .put_object("@sfx-custom-break", None, false);
        let mut presets = SectorPresets {
            all: Vec::new(),
            submissions: Default::default(),
        };
        let mut context = PatchContext {
            world: &mut base.world,
            units: Some(&mut units),
            combat: None,
            effects: None,
            weather: None,
            registry: &mut loader.registry,
            planets: &mut base.planets,
            sector_presets: &mut presets,
            headless: false,
            editor: false,
            planet: None,
            world_lifecycle: None,
            content_array_fix: Rc::new(Cell::new(false)),
        };
        let mut assets = [ContentAsset::new(
            "sample.json",
            ContentType::Block,
            r#"{
                "type":"CoreBlock", "unitType":"beta",
                "requirements":["copper/2"], "breakSound":"custom-break"
            }"#
            .into(),
        )];
        let mut patcher = DataPatcher::default();
        let report = patcher
            .apply(&mut Vec::new(), &mut assets, &mut context)
            .unwrap();
        assert!(report.unimplemented.is_empty(), "{report:?}");
        let Some(PatchTarget::Block(reference)) = &assets[0].content else {
            unreachable!()
        };
        let block = context.world.resolve_block(reference);
        assert_eq!(block.break_sound, "custom-break");
        assert!(block.shown_planets.contains(&Planets::SERPULO));
        assert!(!block.shown_planets.contains(&Planets::SUN));
        let spawn = context.units.as_deref().unwrap().unit_type(UnitTypes::BETA);
        assert!(spawn.shown_planets.contains(&Planets::SERPULO));
        assert!(spawn.shown_planets.contains(&Planets::EREKIR));
        assert!(
            block
                .database_tabs
                .contains(&PatchTarget::Other(ContentKey {
                    content_type: ContentType::Planet,
                    id: Planets::SERPULO,
                }))
        );
        patcher.unapply(&mut context).unwrap();
        let spawn = context.units.as_deref().unwrap().unit_type(UnitTypes::BETA);
        assert_eq!(spawn.shown_planets, [Planets::EREKIR].into());
    }

    #[test]
    fn planet_and_sector_patches_mutate_live_owners_and_rollback() {
        let mut loader = ContentLoader::new();
        let base = loader.create_base_content().unwrap();
        let mut world = base.world;
        let mut planets = base.planets;
        let mut registry = loader.registry;
        let sector_id = registry
            .register(ContentType::Sector, "patchTarget")
            .unwrap();
        let mut presets = SectorPresets {
            all: vec![SectorPreset::new(sector_id, "patchTarget", None)],
            submissions: Default::default(),
        };
        let original_orbit_time = planets.all[Planets::SERPULO as usize].orbit_time;
        let original_campaign_difficulty = planets.all[Planets::SERPULO as usize]
            .campaign_rules
            .difficulty;
        let original_difficulty = presets.all[0].difficulty;
        let mut context = PatchContext {
            world: &mut world,
            units: None,
            combat: None,
            effects: None,
            weather: None,
            registry: &mut registry,
            planets: &mut planets,
            sector_presets: &mut presets,
            headless: false,
            editor: false,
            planet: None,
            world_lifecycle: None,
            content_array_fix: Rc::new(Cell::new(false)),
        };
        let mut patches = vec![PatchAsset::new(
            "planet.serpulo.orbitTime: 4321\nplanet.serpulo.campaignRules.difficulty: hard\nsector.patchTarget.difficulty: 7.5".into(),
            || "patch-owner-test".into(),
        )];
        let mut patcher = DataPatcher::default();
        let report = patcher.apply(&mut patches, &mut [], &mut context).unwrap();
        assert_eq!(report.assignments, 3);
        assert_eq!(
            context.planets.all[Planets::SERPULO as usize].orbit_time,
            4321.0
        );
        assert_eq!(
            context.planets.all[Planets::SERPULO as usize]
                .campaign_rules
                .difficulty,
            crate::game::Difficulty::Hard
        );
        assert_eq!(context.sector_presets.all[0].difficulty, 7.5);

        patcher.unapply(&mut context).unwrap();
        assert_eq!(
            context.planets.all[Planets::SERPULO as usize].orbit_time,
            original_orbit_time
        );
        assert_eq!(
            context.planets.all[Planets::SERPULO as usize]
                .campaign_rules
                .difficulty,
            original_campaign_difficulty
        );
        assert_eq!(
            context.sector_presets.all[0].difficulty,
            original_difficulty
        );
    }
}
