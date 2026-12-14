// Source: core/src/mindustry/mod/DataPatcher.java
use super::{
    data::{AssetRef, ContentAsset},
    patch_fields::{Field, PatchObject, Stored, RequirementFieldIdentity, string},
    patch_weapons::{SharedField, SharedFieldIdentity},
    patch_bullets::read::{BulletReads, Phase as BulletPhase, initialize as initialize_bullets},
};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::{ContentKey, ContentRef, ContentType},
    entities::{CombatWorld, UnitWorld},
    io::json_reader::{Jval, parse_hjson_document},
    world::blocks::distribution::runtime::LogisticsBlock,
};
use std::{cell::Cell, collections::{BTreeMap, HashSet}, rc::Rc};

pub const MAX_IMAGE_SIZE: i32 = 2000;
pub const PATCH_FORMAT_VERSION: i32 = 2;

pub use crate::ctype::ContentValue as PatchTarget;

impl PatchObject for crate::ai::unit_command::UnitCommand {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "icon" => Field::Text(&mut self.icon),
            "controller" => Field::AiController(&mut self.controller),
            "switchToMove" => Field::Bool(&mut self.switch_to_move),
            "drawTarget" => Field::Bool(&mut self.draw_target),
            "resetTarget" => Field::Bool(&mut self.reset_target),
            "snapToBuilding" => Field::Bool(&mut self.snap_to_building),
            "exactArrival" => Field::Bool(&mut self.exact_arrival),
            "refreshOnSelect" => Field::Bool(&mut self.refresh_on_select),
            "extraStances" => Field::ContentVec(
                &mut self.extra_stances,
                ContentType::UnitStance,
            ),
            _ => return Err(format!("Unknown UnitCommand field '{name}'")),
        })
    }
}

impl PatchObject for crate::ai::unit_stance::UnitStance {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "icon" => Field::Text(&mut self.icon),
            "incompatibleCommands" => Field::ContentVec(
                &mut self.incompatible_commands,
                ContentType::UnitCommand,
            ),
            "incompatibleStances" => Field::ContentVec(
                &mut self.incompatible_stances,
                ContentType::UnitStance,
            ),
            "toggle" => Field::Bool(&mut self.toggle),
            _ => return Err(format!("Unknown UnitStance field '{name}'")),
        })
    }
}

/// A synchronous host borrows application services separately from content
/// mutation, then binds the current registry for each original Tile setter.
pub trait PatchWorldLifecycle {
    fn remove_tile(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        planets: &mut crate::content::Planets,
        sector_presets: &mut crate::content::SectorPresets,
        registry: &ContentRegistry,
        tile: &crate::world::TileRef,
    ) -> std::io::Result<()>;
    fn set_floor(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        planets: &mut crate::content::Planets,
        sector_presets: &mut crate::content::SectorPresets,
        registry: &ContentRegistry,
        tile: &crate::world::TileRef,
        floor: ContentRef,
    ) -> std::io::Result<()>;
    fn set_overlay(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        planets: &mut crate::content::Planets,
        sector_presets: &mut crate::content::SectorPresets,
        registry: &ContentRegistry,
        tile: &crate::world::TileRef,
        overlay: ContentRef,
    ) -> std::io::Result<()>;
}

/// The host lends its original planet collection for the block's synchronous
/// virtual postInit call, without retaining it across other patch callbacks.
pub type BlockPostInit<'a> = dyn FnMut(
    &mut crate::world::Block,
    &crate::type_::ItemStore,
    &mut crate::content::Planets,
) + 'a;

/// The canonical owners are borrowed, never copied into a parallel patch model.
/// Maps can omit a unit owner only when their patches do not address unit/status content.
pub struct PatchContext<'a> {
    pub world: &'a mut World,
    pub units: Option<&'a mut UnitWorld>,
    pub combat: Option<&'a mut CombatWorld>,
    pub planets: &'a mut crate::content::Planets,
    pub sector_presets: &'a mut crate::content::SectorPresets,
    // The editor lifecycle and effect reader borrow these same owners during callbacks.
    pub weather: &'a std::cell::RefCell<&'a mut crate::entities::WeatherWorld>,
    pub effects: &'a std::cell::RefCell<&'a mut crate::entities::effect::EffectSystem>,
    pub waves: &'a mut crate::game::Waves,
    pub registry: &'a mut ContentRegistry,
    pub headless: bool,
    pub editor: bool,
    pub planet: Option<&'a str>,
    pub block_post_init: &'a mut BlockPostInit<'a>,
    pub world_lifecycle: Option<&'a mut dyn PatchWorldLifecycle>,
    pub content_array_fix: Rc<Cell<bool>>,
    pub effect_reader: &'a super::declared_assets::EffectReader<'a>,
    pub sounds: super::declared_sounds::DeclaredSounds,
}

impl PatchContext<'_> {
    fn root_other(&mut self, key: ContentKey) -> Result<Field<'_>, String> {
        let index = usize::try_from(key.id).map_err(|_| "Negative content ID")?;
        Ok(match key.content_type {
            ContentType::Bullet => Field::Object(
                self.combat
                    .as_deref_mut()
                    .ok_or("Bullet patches require the live CombatWorld owner")?
                    .bullet_types
                    .get_mut(index)
                    .ok_or("Missing concrete bullet definition")?,
            ),
            ContentType::UnitCommand => Field::Object(
                self.world
                    .unit_commands
                    .get_mut(index)
                    .ok_or("UnitCommand exists in registry but has no live definition")?,
            ),
            ContentType::UnitStance => Field::Object(
                &mut **self
                    .world
                    .unit_stances
                    .all
                    .get_mut(index)
                    .ok_or("UnitStance exists in registry but has no live definition")?,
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
                    .ok_or("SectorPreset exists in registry but has no live definition")?,
            ),
            ContentType::MechUnused
            | ContentType::EffectUnused
            | ContentType::LoadoutUnused
            | ContentType::TypeidUnused
            | ContentType::Error
            | ContentType::AmmoUnused => {
                return Err(format!("{} has no live content definition", key.content_type.name()));
            }
            ContentType::Item
            | ContentType::Block
            | ContentType::Liquid
            | ContentType::Status
            | ContentType::Unit
            | ContentType::Weather
            | ContentType::Team => {
                return Err(format!(
                    "{} patch access requires its typed content reference",
                    key.content_type.name()
                ));
            }
        })
    }
    fn with_field<R>(
        &mut self,
        target: &PatchTarget,
        path: &[String],
        operation: impl FnOnce(Field<'_>) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut registry = self.registry.clone();
        registry.set_current_mod(Some("dp".into()));
        match target {
            PatchTarget::Block(reference) => {
                if let Some((first, rest)) = path.split_first() {
                    super::patch_blocks::with_field(self.world, reference, first, |mut field| {
                        for part in rest {
                            field = field.child(part, &registry)?;
                        }
                        operation(field)
                    })
                } else {
                    operation(Field::Object(self.world.resolve_block_mut(reference)))
                }
            }
            PatchTarget::Unit(reference) => {
                let units = self.units.as_deref_mut().ok_or("Unit patches require the live UnitWorld owner")?;
                let mut field = Field::Object(units.resolve_unit_type_mut(reference));
                for part in path {
                    field = field.child(part, &registry)?;
                }
                operation(field)
            }
            PatchTarget::Item(reference) => {
                let mut field = Field::Object(self.world.items.resolve_mut(reference));
                for part in path { field = field.child(part, &registry)?; }
                operation(field)
            }
            PatchTarget::Liquid(reference) => {
                let mut field = Field::Object(self.world.liquids.resolve_mut(reference));
                for part in path { field = field.child(part, &registry)?; }
                operation(field)
            }
            PatchTarget::Status(reference) => {
                let mut field = Field::Object(self.units.as_deref_mut().ok_or("Missing status owner")?.status_effects.resolve_mut(reference));
                for part in path { field = field.child(part, &registry)?; }
                operation(field)
            }
            PatchTarget::Weather(reference) => {
                let mut weather = self.weather.borrow_mut();
                let mut field = Field::Object(weather.definition_mut(reference));
                for part in path { field = field.child(part, &registry)?; }
                operation(field)
            }
            PatchTarget::TeamEntry(reference) => {
                let mut field = Field::Object(self.world.team_entries.resolve_mut(reference));
                for part in path { field = field.child(part, &registry)?; }
                operation(field)
            }
            target => {
                let mut field = self.root_other(target.key())?;
                for part in path {
                    field = field.child(part, &registry)?;
                }
                operation(field)
            }
        }
    }
    fn canonical_path(
        &mut self,
        mut target: PatchTarget,
        path: &[String],
        patcher: &mut DataPatcher,
    ) -> Result<(PatchTarget, Vec<String>, bool), String> {
        let mut local = Vec::new();
        let mut attribute_entry = false;
        for part in path {
            let (next, reset) = self.with_field(&target, &local, |field| {
                attribute_entry = matches!(field, Field::Attributes(_));
                let reset = if field.requirement_entry() { Some(field.snapshot()?) } else { None };
                Ok((field.content_target(), reset))
            })?;
            // DataPatcher.resolve(array, index) captures the original array
            // slot even when the final receiver is a stack or its content.
            // Introspection with_field calls elsewhere have no reset effects.
            if let Some(previous) = reset {
                patcher.records.push(PatchRecord { content: target.clone(), path: local.clone(), previous });
            }
            if let Some(next) = next {
                target = next;
                local.clear();
                // resolve visits the receiver even when checkField stops the next step.
                patcher.visit(&target);
            }
            // Block members without a typed patch field. Check only the first
            // segment on this receiver, before either assignment or descent.
            if local.is_empty() && matches!(&target, PatchTarget::Block(_)) && matches!(
                part.as_str(),
                "lastConfig" | "buildType" | "configurations" | "barMap" | "consumeBuilder"
                    | "optionalConsumers" | "nonOptionalConsumers" | "updateConsumers"
            ) {
                return Err(format!("Field '{part}' cannot be edited (@NoPatch)"));
            }
            local.push(part.clone());
            // The research directive is not a reflected member. Stop at the
            // owning content even for a dotted path through another object.
            if local.len() == 1 && part == "research" && !matches!(&target, PatchTarget::Other(_)) {
                break;
            }
        }
        Ok((target, local, attribute_entry))
    }
    fn after_patch(&mut self, target: &PatchTarget) -> Result<(), String> {
        if let PatchTarget::Block(reference) = target {
            let item_count = self.registry.count(ContentType::Item);
            let liquid_count = self.registry.count(ContentType::Liquid);
            let block = self.world.blocks.resolve_mut(reference);
            if let Some(mut factory) = super::unit_factory_content::factory_mut(&self.world.payloads, reference) {
                factory.init_capacities(block, &self.world.items);
            }
            if let Some(mut config) = super::reconstructor_content::config_mut(&self.world.payloads, reference) {
                config.init_capacities(block, &self.world.items);
            }
            block.content.after_patch();
            block.offset = ((block.size + 1) % 2) as f32 * 4.0;
            block.size_offset = -((block.size - 1) / 2);
            after_patch_block_consumers(block, &self.world.items, &self.world.liquids);
            if let Some(definition) = self.world.logistics.definitions.get(&reference.object_id()).cloned() {
                match &mut *definition.borrow_mut() {
                    LogisticsBlock::ThermalGenerator(generator) => generator.after_patch(block),
                    LogisticsBlock::ConsumeGenerator(generator) => generator.after_patch(block),
                    LogisticsBlock::HeaterGenerator(generator) => generator.after_patch(block),
                    // The anonymous ConsumeLiquid's efficiency captures its
                    // outer consumeLiquid; inherited liquid/amount stay fixed.
                    LogisticsBlock::LandingPad(config) => config.prepare_consumption(block),
                    _ => {}
                }
            }
            if let Some(mut assembler) = super::assembler_content::assembler_mut(&self.world.payloads, reference) {
                assembler.init_capacities(block, &self.world.items);
            }
            self.world.production.after_patch(reference, block);
            if let Some(definition) = self.world.defense.blocks.get(&reference.object_id()) {
                if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) = &*definition.borrow() {
                    let units = self.units.as_deref_mut().unwrap();
                    let unit = units.resolve_unit_type_mut(config.unit_type.as_ref().unwrap());
                    config.after_patch(unit);
                }
            }
            return Ok(());
        }
        if let PatchTarget::Unit(reference) = target {
            self.units.as_deref_mut().ok_or("Missing unit owner while applying afterPatch")?
                .resolve_unit_type_mut(reference).after_patch();
            return Ok(());
        }
        if let PatchTarget::TeamEntry(reference) = target {
            self.world.team_entries.resolve_mut(reference).after_patch();
            return Ok(());
        }
        match target {
            PatchTarget::Item(reference) => { self.world.items.resolve_mut(reference).after_patch(); return Ok(()); }
            PatchTarget::Liquid(reference) => { self.world.liquids.resolve_mut(reference).after_patch(); return Ok(()); }
            PatchTarget::Status(reference) => { self.units.as_deref_mut().ok_or("Missing status owner")?.status_effects.resolve_mut(reference).after_patch(); return Ok(()); }
            PatchTarget::Weather(reference) => {
                self.weather.borrow_mut().definition_mut(reference).after_patch();
                return Ok(());
            }
            _ => {}
        }
        let key = target.key();
        match key.content_type {
            ContentType::Bullet => {
                let units = self.units.as_deref().ok_or(
                    "Bullet afterPatch requires the live UnitWorld owner",
                )?;
                let combat = self.combat.as_deref_mut().ok_or(
                    "Bullet afterPatch requires the live CombatWorld owner",
                )?;
                let index = usize::try_from(key.id).map_err(|_| "Negative bullet ID")?;
                let range = combat.bullet_types[index].range_with_units(
                    &combat.bullet_types,
                    &mut |reference| {
                        let unit = units.resolve_unit_type(reference);
                        Some(unit.lifetime * unit.speed)
                    },
                );
                combat.bullet_types[index].range = range;
            }
            ContentType::UnitCommand | ContentType::UnitStance => {}
            ContentType::Planet => {
                let index = usize::try_from(key.id).map_err(|_| "Negative planet ID")?;
                self.planets
                    .all
                    .get_mut(index)
                    .ok_or("Planet afterPatch requires its live Planet owner")?
                    .after_patch();
            }
            ContentType::Sector => {
                let index = usize::try_from(key.id).map_err(|_| "Negative sector ID")?;
                self.sector_presets
                    .all
                    .get_mut(index)
                    .ok_or("Sector afterPatch requires its live SectorPreset owner")?
                    .after_patch();
            }
            ContentType::MechUnused
            | ContentType::EffectUnused
            | ContentType::LoadoutUnused
            | ContentType::TypeidUnused
            | ContentType::Error
            | ContentType::AmmoUnused => {
                return Err(format!("afterPatch for {} has no live content definition", key.content_type.name()));
            }
            ContentType::Item
            | ContentType::Block
            | ContentType::Liquid
            | ContentType::Status
            | ContentType::Unit
            | ContentType::Weather
            | ContentType::Team => {
                return Err(format!(
                    "afterPatch for {} requires its typed content reference",
                    key.content_type.name()
                ));
            }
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
                .refresh_ammo_multipliers(&combat.bullet_types);
        }
    }
}

fn after_patch_block_consumers(
    block: &mut crate::world::Block,
    items: &crate::type_::ItemStore,
    liquids: &crate::type_::LiquidStore,
) {
    // Block.afterPatch reapplies consumer filters, but does not call init or
    // recompute negative liquidCapacity/build times like init_consumers does.
    block.item_filter = vec![false; items.len()];
    block.liquid_filter = vec![false; liquids.len()];
    let context = crate::world::consumers::ConsumerContext { items, liquids };
    // Block.afterPatch iterates the builder's original ConsumerRefs.
    for consumer in block.consume_builder.clone() {
        consumer.apply(block, context);
    }
}

fn is_no_patch_warning(error: &str) -> bool {
    // Typed accessors return these diagnostics. An unknown field name may
    // itself contain "@NoPatch" and must still reach report.unimplemented.
    matches!(error, "Cannot patch @NoPatch field: legacyReadWarmup" | "BuildTurret.unitType is @NoPatch")
        || (error.starts_with("Field '") && error.ends_with("' cannot be edited (@NoPatch)"))
}

enum ContentFailure<'a> {
    Declaration(&'a str),
    Fields,
    InitOrLoad,
}

impl PatchContext<'_> {
    fn with_map_content<T>(
        &mut self,
        target: &PatchTarget,
        action: impl FnOnce(&mut crate::ctype::UnlockableContent) -> T,
    ) -> Result<T, String> {
        if let PatchTarget::Weather(reference) = target {
            let mut weather = self.weather.borrow_mut();
            return Ok(action(&mut weather.definition_mut(reference).unlockable));
        }
        let value = super::content_parser::unlockable_mut(self.world, self.units.as_deref_mut(), target)?;
        Ok(action(value))
    }

    fn mark_content_error(
        &mut self,
        target: &PatchTarget,
        phase: ContentFailure<'_>,
        error: String,
        report: &mut PatchReport,
    ) -> Result<(), String> {
        self.with_map_content(target, |value| {
            match phase {
                ContentFailure::Declaration(path) => {
                    value.minfo.source_file = Some(path.into());
                    value.minfo.origin = Some(crate::ctype::ModOrigin::DataPatch);
                    // Java links the ContentAsset only after parse returns.
                    value.minfo.asset = None;
                }
                ContentFailure::Fields if value.has_errored() => return,
                ContentFailure::Fields => {}
                ContentFailure::InitOrLoad => {
                    if let Some(asset) = &value.minfo.asset {
                        asset.content_mut().errored = true;
                    }
                }
            }
            let message = match &value.minfo.source_file {
                Some(file) => format!("{}: {error}", file.display()),
                None => format!("{}: {error}", value.name),
            };
            eprintln!("Error loading content: {message}");
            value.minfo.error = Some(message.clone());
            value.minfo.base_error = Some(error);
            report.warnings.push(message);
        })
    }
}

struct PatchRecord {
    content: PatchTarget,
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

#[derive(Default)]
pub struct DataPatcher {
    applied: bool,
    records: Vec<PatchRecord>,
    recorded: HashSet<(PatchTarget, Vec<String>)>,
    recorded_requirement_fields: HashSet<RequirementFieldIdentity>,
    recorded_shared_fields: HashSet<SharedFieldIdentity>,
    used_patches: HashSet<PatchTarget>,
    after_callbacks: Vec<PatchTarget>,
    original_registry: Option<ContentRegistry>,
    original_attribute_count: usize,
    original_bullet_count: usize,
    original_items: Vec<ContentRef>,
    original_liquids: Vec<ContentRef>,
    original_blocks: Vec<ContentRef>,
    original_team_entries: Vec<ContentRef>,
    original_units: Option<BTreeMap<ContentId, ContentRef>>,
    map_units: super::content_parser::unit_content::MapUnitChanges,
    original_statuses: Option<Vec<ContentRef>>,
    added_content: Vec<PatchTarget>,
    added_vars: Vec<String>,
}

impl DataPatcher {
    pub fn is_applied(&self) -> bool {
        self.applied
    }
    pub fn is_patched(&self, content: &PatchTarget) -> bool {
        self.used_patches.contains(content)
    }
    fn visit(&mut self, content: &PatchTarget) {
        if self.used_patches.insert(content.clone()) {
            self.after_callbacks.push(content.clone());
        }
    }
    pub fn added_content(&self) -> &[PatchTarget] {
        &self.added_content
    }

    fn remove_failed_content(&mut self, context: &mut PatchContext<'_>, target: &PatchTarget) {
        // The original phase snapshot is still visited by init, postInit and load.
        // Detach membership once, without destroying or retargeting retained bodies.
        if !context.registry.remove_map_content(target) { return; }
        match target {
            PatchTarget::Item(r) => context.world.items.remove_map_definition(r),
            PatchTarget::Liquid(r) => context.world.liquids.remove_map_definition(r),
            PatchTarget::Block(r) => context.world.blocks.remove_map_definition(r),
            PatchTarget::Status(r) => {
                context.units.as_deref_mut().unwrap().status_effects.remove_map_definition(r);
            }
            PatchTarget::Unit(r) => {
                self.map_units.remove(context.world, r);
                let units = context.units.as_deref_mut().unwrap();
                units.unit_types.remove_map_definition(r);
                units.content_unit_count = context.registry.count(ContentType::Unit);
            }
            PatchTarget::Weather(r) => context.weather.borrow_mut().remove_map_definition(r),
            _ => unreachable!("ContentAsset.loadableContent"),
        }
    }

    /// New patch sets replace the old set; original values survive repeated edits
    /// of the same field and are restored in reverse modification order.
    pub fn apply(
        &mut self,
        patches: &mut Vec<AssetRef>,
        content: &mut [AssetRef],
        context: &mut PatchContext<'_>,
    ) -> Result<PatchReport, String> {
        self.apply_with_reload(patches, content, context, true, None)
    }

    pub fn apply_with_reload(
        &mut self,
        patches: &mut Vec<AssetRef>,
        content: &mut [AssetRef],
        context: &mut PatchContext<'_>,
        reload_content_world: bool,
        mut load_regions: Option<&mut super::data_manager::ContentRegionLoader<'_>>,
    ) -> Result<PatchReport, String> {
        if self.applied {
            self.unapply_with_reload(context, reload_content_world)?;
        }
        let mut report = PatchReport::default();
        if patches.is_empty() && content.is_empty() {
            return Ok(report);
        }
        self.applied = true;
        if let Some(combat) = context.combat.as_deref() {
            context.registry.bind_bullets(
                (context.registry.count(ContentType::Bullet)..combat.bullet_types.len())
                    .map(|id| id as ContentId),
            );
            self.original_bullet_count = combat.bullet_types.len();
        }
        self.original_registry = Some(context.registry.clone());
        self.original_attribute_count = context.registry.attributes.read().unwrap().all.len();
        self.original_items = context.world.items.snapshot_membership();
        self.original_liquids = context.world.liquids.snapshot_membership();
        self.original_blocks = context.world.blocks.snapshot_membership();
        self.original_team_entries = context.world.team_entries.snapshot_membership();
        self.original_units = context.units.as_deref().map(|units| units.unit_types.snapshot_membership());
        self.original_statuses = context
            .units
            .as_deref()
            .map(|units| units.status_effects.snapshot_membership());
        content.sort_by(|left, right| left.compare_to(right));
        let mut pending = Vec::new();
        for (index, reference) in content.iter().enumerate() {
            let kind = {
                let mut asset = reference.content_mut();
                asset.errored = false;
                asset.content = None;
                asset.warnings.clear();
                if !ContentAsset::LOADABLE_CONTENT.contains(&asset.content_type) {
                    let warning = format!(
                        "Content {} is of type '{}', which is not supported. Skipping.",
                        asset.base.path, asset.content_type.name(),
                    );
                    asset.warnings.push(warning.clone());
                    report.warnings.push(warning);
                    continue;
                }
                if matches!(asset.content_type, ContentType::Item | ContentType::Liquid | ContentType::Block) {
                    context.content_array_fix.set(true);
                }
                asset.content_type
            };
            let previous = context.registry.last_added_value();
            let declaration = if kind == ContentType::Weather {
                super::content_parser::weather_content::declare_map(
                    reference, index, &mut **context.weather.borrow_mut(), context.registry,
                )
            } else {
                super::content_parser::ContentParser::declare(
                    reference, index, context.world, context.units.as_deref_mut(), context.registry,
                )
            };
            match declaration {
                Ok(mut value) => {
                    reference.content_mut().warnings.extend(value.warnings.iter().cloned());
                    report.warnings.append(&mut value.warnings);
                    pending.push(value);
                }
                Err(error) => {
                    let mut asset = reference.content_mut();
                    asset.content = None;
                    asset.errored = true;
                    asset.warnings.push(error.clone());
                    let path = asset.base.path.clone();
                    drop(asset);
                    if let Some(last) = context.registry.last_added_value().filter(|last| Some(last) != previous.as_ref()) {
                        self.remove_failed_content(context, &last);
                        context.mark_content_error(&last, ContentFailure::Declaration(&path), error, &mut report)?;
                    } else {
                        eprintln!("Error loading content: {path}: {error}");
                        report.warnings.push(format!("{path}: {error}"));
                    }
                }
            }
        }

        // All declarations must remain visible until the deferred reads finish.
        let loaded_sounds: HashSet<_> = context.world.processors.globals.vars.keys()
            .filter_map(|name| name.strip_prefix("@sfx-").map(str::to_owned)).collect();
        let mut map_bullets = Vec::new();
        for value in &mut pending {
            // DataPatcher.createParser disables tech-tree edits. Consume the
            // directive before reflection and warn after a successful read.
            let research = super::content_research::take_research(&mut value.fields).is_some();
            let mut assets = super::declared_assets::DeclaredReadAssets {
                bullets: context.combat.as_deref().map(|combat| BulletReads::new(combat, BulletPhase::Map)),
                effect: context.effect_reader, sounds: &context.sounds,
                headless: context.headless, allow_asset_loading: false,
                loaded_sounds: &loaded_sounds,
            };
            context.registry.set_current_mod(Some("dp".into()));
            let result = match &value.target {
                PatchTarget::Unit(r) => super::content_parser::unit_content::read_map_fields(
                    context.world, context.units.as_deref_mut(), context.waves, r,
                    &value.fields, context.registry, &mut assets, &mut self.map_units,
                ),
                PatchTarget::Weather(_) => super::content_parser::weather_content::finish_map(
                    value, context.weather, context.units.as_deref_mut(), context.registry, &mut assets,
                ),
                _ => super::content_parser::ContentParser::read_definition_fields(
                    context.world, context.units.as_deref_mut(), &value.target, &value.fields,
                    context.registry, &mut assets,
                ),
            };
            context.registry.set_current_mod(None);
            if let Some(reads) = assets.bullets {
                map_bullets.extend(reads.publish(context.combat.as_deref_mut().unwrap(), context.registry));
            }
            match result {
                Ok(mut warnings) => {
                    let mut asset = content[value.asset_index].content_mut();
                    if research {
                        warnings.push(format!("Modifying the tech tree is not allowed ({})", asset.base.path));
                    }
                    asset.warnings.extend(warnings.iter().cloned());
                    report.warnings.extend(warnings);
                }
                Err(error) => {
                    context.mark_content_error(&value.target, ContentFailure::Fields, error, &mut report)?;
                }
            }
        }

        // Snapshot in loader order before pruning errored objects. Nested declarations
        // (e.g. a Weather's inline StatusEffect) have no standalone ContentAsset.
        let mut all = Vec::new();
        let original = self.original_registry.as_ref().unwrap();
        for kind in ContentAsset::LOADABLE_CONTENT {
            for ordinal in original.count(kind)..context.registry.count(kind) {
                let target = context.registry.value(ContentKey { content_type: kind, id: ordinal as ContentId });
                if context.with_map_content(&target, |value| value.is_patch_content())? {
                    all.push(target);
                }
            }
        }
        for target in &all {
            let failed = context.with_map_content(target, |value| {
                if let Some(error) = &value.minfo.error {
                    if let Some(asset) = &value.minfo.asset {
                        asset.content_mut().warnings.push(error.clone());
                    }
                    return true;
                }
                false
            })?;
            if failed {
                self.remove_failed_content(context, target);
            }
        }
        self.map_units.refresh_factories(context.world);
        // ContentType.bullet is between block and liquid. Its anonymous
        // definitions have no UnlockableContent, globals or asset icons.
        let bullet_slot = all.partition_point(|target| target.key().content_type < ContentType::Bullet);
        for (index, target) in all.iter().enumerate() {
            if index == bullet_slot && !map_bullets.is_empty() {
                initialize_bullets(&map_bullets, context.combat.as_deref_mut().unwrap(),
                    context.units.as_deref(), context.registry)?;
            }
            let result = match target {
                PatchTarget::Unit(r) => super::content_parser::unit_content::initialize_map_unit(
                    context.units.as_deref_mut(), context.combat.as_deref_mut(),
                    &mut **context.effects.borrow_mut(), r, context.registry,
                ),
                PatchTarget::Weather(_) => Ok(()),
                // Only the top-level status parser installs the transition init block.
                PatchTarget::Status(r) if context.units.as_deref().unwrap()
                    .status_effects.resolve(r).minfo.asset.is_none() => Ok(()),
                _ => super::content_parser::initialize_init(
                    context.world, context.units.as_deref_mut(),
                    context.combat.as_deref().map(|combat| combat.bullet_types.as_slice()),
                    target, context.registry,
                ),
            };
            if let Err(error) = result {
                self.remove_failed_content(context, target);
                context.mark_content_error(target, ContentFailure::InitOrLoad, error, &mut report)?;
            }
        }
        if bullet_slot == all.len() && !map_bullets.is_empty() {
            initialize_bullets(&map_bullets, context.combat.as_deref_mut().unwrap(),
                context.units.as_deref(), context.registry)?;
        }
        for target in &all {
            let result = match target {
                PatchTarget::Weather(r) => {
                    context.weather.borrow_mut().definition_mut(r).unlockable.post_init();
                    Ok(())
                }
                _ => super::content_parser::initialize_post(
                    context.world, context.units.as_deref_mut(), target,
                    &mut *context.block_post_init, context.planets,
                ),
            };
            if let Err(error) = result {
                self.remove_failed_content(context, target);
                context.mark_content_error(target, ContentFailure::InitOrLoad, error, &mut report)?;
            }
        }
        self.map_units.refresh_factories(context.world);
        self.added_content = all;
        for target in &self.added_content {
            let Some(name) = context.with_map_content(target, |value| {
                (!value.has_errored()).then(|| value.name.clone())
            })? else { continue };
            let variable = if matches!(target, PatchTarget::Status(_)) {
                format!("@status-{name}")
            } else {
                format!("@{name}")
            };
            if !context
                .world
                .processors
                .globals
                .vars
                .contains_key(&variable)
            {
                context.world.processors.globals.put_object(
                    &variable,
                    Some(match target {
                        PatchTarget::Block(reference) => crate::logic::LogicObject::Block(reference.clone()),
                        PatchTarget::Weather(reference) => crate::logic::LogicObject::Weather(reference.clone()),
                        PatchTarget::TeamEntry(reference) => crate::logic::LogicObject::TeamEntry(reference.clone()),
                        PatchTarget::Item(reference) => crate::logic::LogicObject::Item(reference.clone()),
                        PatchTarget::Liquid(reference) => crate::logic::LogicObject::Liquid(reference.clone()),
                        PatchTarget::Status(reference) => crate::logic::LogicObject::Status(reference.clone()),
                        PatchTarget::Unit(reference) => crate::logic::LogicObject::UnitType(reference.clone()),
                        PatchTarget::Other(key) => crate::logic::LogicObject::Content {
                            kind: key.content_type as u8,
                            id: key.id,
                        },
                    }),
                    false,
                );
                self.added_vars.push(variable);
            }
            report.added_content.push(target.key());
        }
        context.world.processors.registry = context.registry.clone();
        if !context.headless {
            for target in &self.added_content {
                if let Err(error) = load_regions.as_deref_mut().unwrap()(context, target) {
                    // Client-only failures must not change synchronized membership or globals.
                    context.mark_content_error(target, ContentFailure::InitOrLoad, error, &mut report)?;
                }
            }
        }
        let mut registry = context.registry.clone();
        registry.set_current_mod(Some("dp".into()));
        if reload_content_world && !content.is_empty() {
            fix_content_arrays(context)?;
        }
        let mut index = 0;
        while index < patches.len() {
            let reference = patches[index].clone();
            let mut asset = reference.patch_mut();
            asset.warnings.clear();
            asset.error = false;
            // The patch document and its metadata share one per-asset error scope.
            let parsed = (|| -> Result<_, String> {
                let Jval::Object(mut fields) = parse_hjson_document(&asset.patch)
                    .map_err(|error| error.to_string())?
                else {
                    return Err("Patch must be a JSON object.".into());
                };
                if let Some(planet) = context.planet {
                    if let Some(index) = fields.iter().position(|(name, _)| name == "requiredPlanets") {
                        let (_, required) = fields.remove(index);
                        if context.headless {
                            let names = match required {
                                Jval::Array(values) => values,
                                value => vec![value],
                            };
                            let names = names.iter().map(string).collect::<Result<Vec<_>, _>>()?;
                            if !names.iter().any(|name| name == planet) {
                                return Ok(None);
                            }
                        }
                    }
                }
                asset.base.name = match fields.iter().position(|(name, _)| name == "name") {
                    Some(index) => string(&fields.remove(index).1)?,
                    None => String::new(),
                };
                Ok(Some(fields))
            })();
            let value = match parsed {
                Ok(Some(fields)) => fields,
                Ok(None) => {
                    patches.remove(index);
                    report.removed_for_planet += 1;
                    continue;
                }
                Err(error) => {
                    asset.error = true;
                    asset.base.name.clear();
                    eprintln!("Failed to apply patch: {}: {error}", asset.patch);
                    asset.warnings.push(error);
                    index += 1;
                    continue;
                }
            };
            asset.json = Jval::Object(value.clone());
            drop(asset);
            // DataPatcher.warnContext attributes nested assignment warnings to the active patch.
            let warning_start = report.warnings.len();
            for (field, value) in value {
                if let Err(error) = self.assign_root(
                    context,
                    &registry,
                    field.split('.').map(str::to_owned).collect(),
                    &value,
                    &mut report,
                ) {
                    report.warnings.push(error);
                }
            }
            reference
                .patch_mut()
                .warnings
                .extend_from_slice(&report.warnings[warning_start..]);
            report.applied_assets += 1;
            index += 1;
        }
        for content in &self.after_callbacks {
            context.after_patch(content)?;
        }
        context.refresh_ammo_views();
        Ok(report)
    }

    fn assign_root(
        &mut self,
        context: &mut PatchContext<'_>,
        registry: &ContentRegistry,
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
        let target = match kind {
            ContentType::Item => PatchTarget::Item(registry.item_reference(id)),
            ContentType::Liquid => PatchTarget::Liquid(registry.liquid_reference(id)),
            ContentType::Status => PatchTarget::Status(registry.status_reference(id)),
            ContentType::Block => PatchTarget::Block(registry.block_reference(id)),
            ContentType::Unit => PatchTarget::Unit(registry.unit_reference(id)),
            ContentType::Weather => PatchTarget::Weather(registry.weather_reference(id)),
            ContentType::Team => PatchTarget::TeamEntry(registry.team_entry_reference(id)),
            _ => PatchTarget::Other(key),
        };
        self.visit(&target);
        if path.len() == 2 {
            let Jval::Object(values) = value else {
                return Err(format!(
                    "Content '{}' cannot be replaced by a scalar",
                    path.join(".")
                ));
            };
            for (name, value) in values {
                let child: Vec<_> = name.split('.').map(str::to_owned).collect();
                if let Err(error) = self.assign_field(context, registry, target.clone(), child, value, report)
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
        registry: &ContentRegistry,
        target: PatchTarget,
        mut path: Vec<String>,
        value: &Jval,
        report: &mut PatchReport,
    ) -> Result<(), String> {
        if path.last().is_some_and(String::is_empty) { return Ok(()); }
        let append = path.last().is_some_and(|part| part == "+");
        if append { path.pop(); }
        let (target, mut path, attribute_entry) =
            context.canonical_path(target, &path, self).inspect_err(|error| {
                if !is_no_patch_warning(error) { report.unimplemented.push(error.clone()); }
            })?;
        let key = target.key();
        if path.first().is_some_and(|name| name == "research") && !matches!(&target, PatchTarget::Other(_)) {
            let class = match &target {
                PatchTarget::Block(reference) => context.world.resolve_block(reference)
                    .subclass.as_deref().unwrap_or("Block"),
                _ => key.content_type.content_class().unwrap().java_name()
                    .rsplit('.').next().unwrap(),
            };
            return Err(format!("Unknown field 'research' for class '{class}'"));
        }
        let receiver = if attribute_entry { &path[..path.len() - 1] } else { &path[..] };
        let (content_target, nested, attributes, requirement_entry) = context.with_field(&target, receiver, |field| {
            Ok((field.content_target(), field.nested(), matches!(field, Field::Attributes(_)),
                field.requirement_entry() || matches!(field, Field::CanvasColor(_))))
        }).inspect_err(|error| {
            if !is_no_patch_warning(error) {
                report.unimplemented.push(format!("{}#{}.{}: {error}", key.content_type.name(), key.id, path.join(".")));
            }
        })?;
        // DataPatcher.assign handles an Attributes receiver before reflection.
        // Each successful set has its own resetter. Unknown names and non-number
        // values are patch warnings and must not reject the map as unsupported.
        if attributes && (attribute_entry || append) {
            // '+' is a literal name on Attributes. Only arrays append.
            if append { path.push("+".into()); }
            let previous = context.with_field(&target, &path, |field| {
                let previous = field.snapshot()?;
                field.assign(value, registry)?;
                Ok(previous)
            })?;
            self.records.push(PatchRecord { content: target, path, previous });
            report.assignments += 1;
            return Ok(());
        }
        let has_constructor = matches!(value, Jval::Object(values) if values.iter().any(|(name, _)| name == "type"));
        if has_constructor && content_target.as_ref().is_some_and(|target|
            target.key().content_type != ContentType::Bullet) {
            let error = "Constructing replacement content references requires a concrete ContentParser constructor".to_owned();
            report.unimplemented.push(error.clone());
            return Err(error);
        }
        // assign resolves a dotted path to its final receiver before choosing
        // the array branch. Only a terminal array index copies the parent array;
        // `items.0.amount` is an ItemStack field and must not replace its array.
        // This record precedes recursive mutation of an existing entry object.
        if requirement_entry {
            let parent_path = path[..path.len() - 1].to_vec();
            let shared_parent = context.with_field(&target, &parent_path, |field| Ok(field.shared_field_identity()))?;
            let record = match shared_parent.as_ref() {
                Some(identity) => !self.recorded_shared_fields.contains(identity),
                None => !self.recorded.contains(&(target.clone(), parent_path.clone())),
            };
            if record {
                let previous = context.with_field(&target, &parent_path,
                    |field| Ok(field.requirement_parent_snapshot().unwrap()))?;
                if let Some(identity) = shared_parent {
                    self.recorded_shared_fields.insert(identity);
                } else {
                    self.recorded.insert((target.clone(), parent_path.clone()));
                }
                self.records.push(PatchRecord { content: target.clone(), path: parent_path, previous });
            }
        }
        if !append && !has_constructor {
            if let (Some(next), Jval::Object(values)) = (content_target, value) {
                self.visit(&next);
                for (name, value) in values {
                    if let Err(error) = self.assign_field(context, registry, next.clone(), name.split('.').map(str::to_owned).collect(), value, report) {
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
                    if let Err(error) = self.assign_field(context, registry, target.clone(), child, value, report) {
                        report.warnings.push(error);
                    }
                }
                return Ok(());
            }
        }
        let headless = context.headless;
        let sound_assets: HashSet<_> = context.world.processors.globals.vars.keys()
            .filter_map(|name| name.strip_prefix("@sfx-").map(str::to_owned)).collect();
        let effect_reader = context.effect_reader;
        let sounds = context.sounds.clone();
        let mut assets = super::declared_assets::DeclaredReadAssets {
            effect: effect_reader, sounds: &sounds, headless,
            allow_asset_loading: false, loaded_sounds: &sound_assets,
            bullets: context.combat.as_deref().map(|combat| BulletReads::new(combat, BulletPhase::Patch)),
        };
        let mut asset_warnings = Vec::new();
        // Unit parts own their children by value. Keep one snapshot of the
        // tree so later replacements cannot invalidate indexed reset paths.
        let unit_parts = matches!(&target, PatchTarget::Unit(_))
            && path.first().is_some_and(|name| name == "parts");
        if unit_parts {
            let root = path[..1].to_vec();
            if !self.recorded.contains(&(target.clone(), root.clone())) {
                let previous = context.with_field(&target, &root, |field| field.snapshot())?;
                self.recorded.insert((target.clone(), root.clone()));
                self.records.push(PatchRecord { content: target.clone(), path: root, previous });
            }
        }
        let result = context.with_field(&target, &path, |field| {
            let requirement_field = field.requirement_field_identity();
            let shared_field = field.shared_field_identity();
            // The parent copy already owns every primitive palette slot. A
            // later replacement can be shorter than the original index.
            let record = if unit_parts || matches!(field, Field::CanvasColor(_)) {
                false
            } else if let Some(identity) = shared_field.as_ref() {
                !self.recorded_shared_fields.contains(identity)
            } else if let Some(identity) = requirement_field {
                !self.recorded_requirement_fields.contains(&identity)
            } else if field.requirement_entry() {
                // Array-slot resetters retain each original receiver/setter;
                // the source does not deduplicate these as reflected fields.
                true
            } else {
                !self.recorded.contains(&(target.clone(), path.clone()))
            };
            if record {
                // The original array '+' branch records copyArray before
                // constructing its new array, even though neither mutates the
                // old member sequence. A direct field assignment retains the
                // old array object itself instead.
                let previous = if append {
                    match field.requirement_parent_snapshot() {
                        Some(previous) => previous,
                        None => field.snapshot().inspect_err(|error| report.unimplemented.push(error.clone()))?,
                    }
                } else {
                    field.snapshot().inspect_err(|error| report.unimplemented.push(error.clone()))?
                };
                if let Some(identity) = shared_field {
                    self.recorded_shared_fields.insert(identity);
                } else if let Some(identity) = requirement_field {
                    self.recorded_requirement_fields.insert(identity);
                } else if !field.requirement_entry() {
                    self.recorded.insert((target.clone(), path.clone()));
                }
                self.records.push(PatchRecord { content: target.clone(), path: path.clone(), previous });
            }
            let mut write = |field: Field<'_>| {
                if append {
                    assets.append(field, value, registry, &mut asset_warnings)
                } else {
                    assets.assign(field, value, registry, &mut asset_warnings)
                }
            };
            // DataPatcher.created runs only for new objects. Appends keep the
            // existing parts' loaded regions, including mirrored sequences.
            let created_weapon = |weapon: &mut crate::type_::Weapon| {
                weapon.init();
                if !headless { weapon.load_parts(); }
            };
            let mut write_parts = |field: Field<'_>, prefix: &str| -> Result<(), String> {
                match field {
                    Field::Parts(parts) => {
                        let first = if append { parts.len() } else { 0 };
                        write(Field::Parts(parts))?;
                        for part in &mut parts[first..] { part.load(prefix); }
                    }
                    Field::Part(part) => {
                        write(Field::Part(part))?;
                        part.load(prefix);
                    }
                    Field::PartArray(parts) => {
                        let first = if append { parts.len() } else { 0 };
                        write(Field::PartArray(parts))?;
                        for part in &parts.borrow()[first..] { part.borrow_mut().load(prefix); }
                    }
                    Field::PartRef(part) => {
                        write(Field::PartRef(part))?;
                        part.borrow_mut().load(prefix);
                    }
                    field => write(field)?,
                }
                Ok(())
            };
            match field {
                Field::Weapons(weapons) => {
                    let first = if append { weapons.len() } else { 0 };
                    write(Field::Weapons(weapons))?;
                    for weapon in &weapons.borrow()[first..] { weapon.write(created_weapon); }
                }
                Field::Shared(SharedField::WeaponEntry(weapons, index)) => {
                    write(Field::Shared(SharedField::WeaponEntry(weapons.clone(), index)))?;
                    weapons.get(index).write(created_weapon);
                }
                Field::Shared(shared) => {
                    // Resolve the owner's name before borrowing its parts mutably.
                    if let Some(prefix) = (!headless).then(|| shared.part_prefix()).flatten() {
                        shared.with_field(|field| write_parts(field, &prefix))?;
                    } else {
                        write(Field::Shared(shared))?;
                    }
                }
                field @ (Field::Parts(_) | Field::Part(_)) => {
                    if let (false, PatchTarget::Unit(unit)) = (headless, &target) {
                        write_parts(field, registry.unit_name(unit))?;
                    } else {
                        write(field)?;
                    }
                }
                field @ (Field::Music(_) | Field::TextureRegion(..) | Field::EffectName(_) | Field::OptionalEffectName(_)
                    | Field::SoundName(_) | Field::NullableSoundName(_) | Field::SoundChoice(_) | Field::BlockDestroySound(_, _) | Field::Abilities(_) | Field::Ability(_)
                    | Field::Consumers(_, _) | Field::TurretCoolant(_)) => write(field)?,
                field if append || field.bullet_field() => write(field)?,
                field => return field.assign_with_assets(value, registry, &sound_assets, headless),
            }
            Ok(None)
        });
        // Release the field borrow before growing the definition vector.
        // Completed nested reads survive a later constructor error.
        if let Some(reads) = assets.bullets {
            let combat = context.combat.as_deref_mut().unwrap();
            let created = reads.publish(combat, context.registry);
            initialize_bullets(&created, combat, context.units.as_deref(), context.registry)?;
        }
        report.warnings.extend(asset_warnings);
        match result {
            Ok(warning) => {
                if let Some(warning) = warning { report.warnings.push(warning); }
                report.assignments += 1;
                Ok(())
            }
            Err(error) => {
                if error.contains("constructor") || error.contains("not implemented") || error.contains("unimplemented")
                    || error.contains("not-yet-mapped") || error.contains("typed factory") {
                    report.unimplemented.push(error.clone());
                }
                Err(format!("Failed to assign {}#{}.{}: {error}", key.content_type.name(), key.id, path.join(".")))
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
        if !self.applied { return Ok(()); }
        for reference in context.world.blocks.snapshot_membership() {
            let block = context.world.resolve_block_mut(&reference);
            if block.content.is_patch_content() {
                block.content.removed = true;
            }
        }
        for target in &self.added_content {
            // callContentRemove visits only active loader members.
            if context.registry.map_ordinal(target).is_none() { continue; }
            match target {
                PatchTarget::Item(reference) => context.world.items.resolve_mut(reference).removed = true,
                PatchTarget::Liquid(reference) => context.world.liquids.resolve_mut(reference).removed = true,
                PatchTarget::Status(reference) => context.units.as_deref_mut().unwrap().status_effects.resolve_mut(reference).removed = true,
                PatchTarget::Block(_) => {}
                PatchTarget::Unit(reference) => {
                    context.units.as_deref_mut().ok_or("Missing added unit owner during unapply")?
                        .resolve_unit_type_mut(reference).removed = true;
                }
                PatchTarget::TeamEntry(reference) => context.world.team_entries.resolve_mut(reference).removed = true,
                PatchTarget::Weather(_) | PatchTarget::Other(_) => {},
            }
        }
        // The added snapshot includes failed Weather assets. Mark only those
        // still active beyond the copied loader's original Weather membership.
        let original = self.original_registry.take().unwrap();
        context.weather.borrow_mut().restore_map_membership(original.count(ContentType::Weather));
        *context.registry = original;
        context.world.items.restore_membership(std::mem::take(&mut self.original_items));
        context.world.liquids.restore_membership(std::mem::take(&mut self.original_liquids));
        if let Some(original) = self.original_statuses.take() { context.units.as_deref_mut().unwrap().status_effects.restore_membership(original); }
        context.world.blocks.restore_membership(std::mem::take(&mut self.original_blocks));
        context.world.team_entries.restore_membership(std::mem::take(&mut self.original_team_entries));
        if let Some(original) = self.original_units.take() {
            let units = context.units.as_deref_mut().unwrap();
            units.unit_types.restore_membership(original);
            units.content_unit_count = context.registry.count(ContentType::Unit);
        }
        context.world.processors.registry = context.registry.clone();
        self.applied = false;
        let reset_registry = context.registry.clone();
        for record in self.records.drain(..).rev() {
            match record.previous.restore_shared_receiver(&reset_registry) {
                Ok(true) => continue,
                Ok(false) => {},
                Err(error) => {
                    eprintln!("Failed to un-apply patch: {error}");
                    continue;
                }
            }
            if record.previous.restore_requirement_receiver() { continue; }
            if let Err(error) = context.with_field(&record.content, &record.path, |field| field.restore(record.previous, &reset_registry)) {
                eprintln!("Failed to un-apply patch: {error}");
            }
        }
        // Recipe and wave appends preceded ordinary field patches. Revert
        // those appends after the later field resetters, on original owners.
        self.map_units.unapply(context.world);
        // The first resetter registered by apply runs last. Dotted field
        // resetters above can still resolve names introduced by this map.
        context.registry.attributes.write().unwrap()
            .restore_membership(self.original_attribute_count);
        if let Some(combat) = context.combat.as_deref_mut() {
            combat.bullet_types.truncate(self.original_bullet_count);
        }
        for variable in self.added_vars.drain(..) {
            context.world.processors.globals.vars.remove(&variable);
        }
        for target in &self.after_callbacks { context.after_patch(target)?; }
        self.after_callbacks.clear();
        self.used_patches.clear();
        self.recorded.clear();
        self.recorded_requirement_fields.clear();
        self.recorded_shared_fields.clear();
        self.added_content.clear();
        if reload_content_world { fix_content_arrays(context)?; }
        context.refresh_ammo_views();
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

pub fn fix_content_arrays(context: &mut PatchContext<'_>) -> Result<(), String> {
    if !context.content_array_fix.get() { return Ok(()); }
    let item_count = context.registry.count(ContentType::Item);
    let liquid_count = context.registry.count(ContentType::Liquid);
    context.world.item_count = item_count;
    context.world.liquid_count = liquid_count;
    for reference in context.world.blocks.snapshot_membership() {
        let block = context.world.resolve_block(&reference);
        if !block.synthetic() { continue; }
        let clear_config = block.last_config.as_deref().is_some_and(|config| match config {
            crate::io::type_io::Object::Block(original) => context.world.resolve_block(original).content.removed,
            crate::io::type_io::Object::Item(reference) => context.world.items.resolve(reference).removed,
            crate::io::type_io::Object::Liquid(reference) => context.world.liquids.resolve(reference).removed,
            crate::io::type_io::Object::Status(reference) => context.units.as_deref().unwrap().status_effects.resolve(reference).removed,
            crate::io::type_io::Object::UnitType(reference) => context.units.as_deref().unwrap().resolve_unit_type(reference).removed,
            crate::io::type_io::Object::Weather(reference) => context.weather.borrow().definition(reference).removed,
            _ => false,
        });
        let block = context.world.resolve_block_mut(&reference);
        if clear_config { block.last_config = None; }
        block.check_content_array_capacity(item_count, liquid_count);
        if let Some(mut assembler) = super::assembler_content::assembler_mut(&context.world.payloads, &reference) {
            assembler.check_content_array_capacity(item_count);
        }
        if let Some(mut factory) = super::unit_factory_content::factory_mut(&context.world.payloads, &reference) {
            factory.check_content_array_capacity(item_count);
        }
        if let Some(mut config) = super::reconstructor_content::config_mut(&context.world.payloads, &reference) {
            config.check_content_array_capacity(item_count);
        }
        context.world.logistics.check_content_array_capacity(
            &reference, item_count, liquid_count,
        );
    }
    if context.editor && !context.headless {
        let size = context.world.width() * context.world.height();
        for index in 0..size as usize {
            let tile = context.world.tiles.geti(index).object_ref();
            let floor = context.world.resolve_tile(&tile).floor.clone();
            if context.world.resolve_block(&floor).content.removed {
                let mapped = replacement_block(context, &floor);
                context.world_lifecycle.as_deref_mut().unwrap().set_floor(
                    context.world,
                    context.units.as_deref_mut().unwrap(),
                    context.combat.as_deref_mut().unwrap(),
                    context.planets,
                    context.sector_presets,
                    context.registry,
                    &tile,
                    mapped,
                ).map_err(|error| error.to_string())?;
            }
            let overlay = context.world.resolve_tile(&tile).overlay.clone();
            if context.world.resolve_block(&overlay).content.removed {
                let mapped = replacement_block(context, &overlay);
                context.world_lifecycle.as_deref_mut().unwrap().set_overlay(
                    context.world,
                    context.units.as_deref_mut().unwrap(),
                    context.combat.as_deref_mut().unwrap(),
                    context.planets,
                    context.sector_presets,
                    context.registry,
                    &tile,
                    mapped,
                ).map_err(|error| error.to_string())?;
            }
            let block = context.world.resolve_tile(&tile).block.clone();
            if context.world.resolve_block(&block).content.removed {
                let mapped = replacement_block(context, &block);
                if mapped == context.world.block_ref(crate::content::Blocks::AIR) {
                    let host = context.world_lifecycle.as_deref_mut()
                        .ok_or("Editor data patch removal requires its actual world lifecycle host")?;
                    let units = context.units.as_deref_mut()
                        .ok_or("Editor data patch removal requires the actual UnitWorld")?;
                    let combat = context.combat.as_deref_mut()
                        .ok_or("Editor data patch removal requires the actual CombatWorld")?;
                    host.remove_tile(
                        context.world,
                        units,
                        combat,
                        context.planets,
                        context.sector_presets,
                        context.registry,
                        &tile,
                    )
                        .map_err(|error| error.to_string())?;
                } else {
                    context.world.resolve_tile_mut(&tile).update_block_reference(mapped);
                }
            }
            let building = context.world.resolve_tile(&tile).build.clone();
            if let Some(reference) = building {
                let units = context.units.as_deref_mut()
                    .ok_or("Editor data patch modules require the actual UnitWorld")?;
                let building = context.world.resolve_building_ref_mut(units, &reference, None);
                if building.tile_ref() != &tile { continue; }
                if let Some(items) = &mut building.items { items.check_array_capacity(item_count); }
                // DataPatcher.java passes items to both original building modules.
                if let Some(liquids) = &mut building.liquids { liquids.check_array_capacity(item_count); }
            }
        }
    }
    context.content_array_fix.set(false);
    Ok(())
}
