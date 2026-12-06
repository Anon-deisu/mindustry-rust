// Source: core/src/mindustry/mod/DataPatcher.java
use super::{
    data::{ContentAsset, PatchAsset},
    patch_fields::{Field, Stored, RequirementFieldIdentity, string},
    patch_weapons::SharedFieldIdentity,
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

/// A synchronous host borrows application services separately from content
/// mutation, then binds the current registry for each original Tile setter.
pub trait PatchWorldLifecycle {
    fn remove_tile(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        registry: &ContentRegistry,
        tile: &crate::world::TileRef,
    ) -> std::io::Result<()>;
    fn set_floor(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        registry: &ContentRegistry,
        tile: &crate::world::TileRef,
        floor: ContentRef,
    ) -> std::io::Result<()>;
    fn set_overlay(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        registry: &ContentRegistry,
        tile: &crate::world::TileRef,
        overlay: ContentRef,
    ) -> std::io::Result<()>;
}

/// The host lends its original planet collection for the block's synchronous
/// virtual postInit call, without retaining it across other patch callbacks.
pub type BlockPostInit<'a> = dyn FnMut(&mut crate::world::Block, &[crate::type_::Item]) + 'a;

/// The canonical owners are borrowed, never copied into a parallel patch model.
/// Maps can omit a unit owner only when their patches do not address unit/status content.
pub struct PatchContext<'a> {
    pub world: &'a mut World,
    pub units: Option<&'a mut UnitWorld>,
    pub combat: Option<&'a mut CombatWorld>,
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
        mut resolved_requirement: impl FnMut(PatchTarget, Vec<String>, Stored),
    ) -> Result<(PatchTarget, Vec<String>, Vec<PatchTarget>), String> {
        let mut local = Vec::new();
        let mut visited = Vec::new();
        for part in path {
            let (next, reset) = self.with_field(&target, &local, |field| {
                let reset = if field.requirement_entry() { Some(field.snapshot()?) } else { None };
                Ok((field.content_target(), reset))
            })?;
            // DataPatcher.resolve(array, index) captures the original array
            // slot even when the final receiver is a stack or its content.
            // Introspection with_field calls elsewhere have no reset effects.
            if let Some(previous) = reset {
                resolved_requirement(target.clone(), local.clone(), previous);
            }
            if let Some(next) = next {
                target = next;
                local.clear();
                visited.push(target.clone());
            }
            local.push(part.clone());
        }
        Ok((target, local, visited))
    }
    fn after_patch(&mut self, target: &PatchTarget) -> Result<(), String> {
        if let PatchTarget::Block(reference) = target {
            let item_count = self.registry.count(ContentType::Item);
            let liquid_count = self.registry.count(ContentType::Liquid);
            let block = self.world.blocks.resolve_mut(reference);
            block.content.after_patch();
            block.offset = ((block.size + 1) % 2) as f32 * 4.0;
            block.size_offset = -((block.size - 1) / 2);
            after_patch_block_consumers(block, &self.world.items[..item_count], &self.world.liquids[..liquid_count]);
            if let Some(definition) = self.world.logistics.definitions.get(&reference.object_id()).cloned() {
                match &mut *definition.borrow_mut() {
                    LogisticsBlock::ConsumeGenerator(generator) => generator.after_patch(block),
                    LogisticsBlock::HeaterGenerator(generator) => generator.after_patch(block),
                    // The anonymous ConsumeLiquid's efficiency captures its
                    // outer consumeLiquid; inherited liquid/amount stay fixed.
                    LogisticsBlock::LandingPad(config) => config.prepare_consumption(block),
                    _ => {}
                }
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
        let key = target.key();
        match key.content_type {
            ContentType::Item => self.world.items[key.id as usize].after_patch(),
            ContentType::Liquid => self.world.liquids[key.id as usize].after_patch(),
            ContentType::Status => self
                .units
                .as_deref_mut()
                .ok_or("Missing status owner while applying afterPatch")?
                .status_effects[key.id as usize]
                .after_patch(),
            ContentType::Bullet => {}
            kind => return Err(format!("afterPatch for {} is not implemented", kind.name())),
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
    items: &[crate::type_::Item],
    liquids: &[crate::type_::Liquid],
) {
    // Block.afterPatch reapplies consumer filters, but does not call init or
    // recompute negative liquidCapacity/build times like init_consumers does.
    block.item_filter = vec![false; items.len()];
    block.liquid_filter = vec![false; liquids.len()];
    let context = crate::world::consumers::ConsumerContext { items, liquids };
    for consumer in block.consumers.clone() {
        consumer.apply(block, context);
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
    original_item_count: usize,
    original_liquid_count: usize,
    original_blocks: Vec<ContentRef>,
    original_team_entries: Vec<ContentRef>,
    original_units: Option<BTreeMap<ContentId, ContentRef>>,
    original_status_count: Option<usize>,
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
    pub fn added_content(&self) -> &[PatchTarget] {
        &self.added_content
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
        self.applied = true;
        self.original_registry = Some(context.registry.clone());
        self.original_item_count = context.world.items.len();
        self.original_liquid_count = context.world.liquids.len();
        self.original_blocks = context.world.blocks.snapshot_membership();
        self.original_team_entries = context.world.team_entries.snapshot_membership();
        self.original_units = context.units.as_deref().map(|units| units.unit_types.snapshot_membership());
        self.original_status_count = context
            .units
            .as_deref()
            .map(|units| units.status_effects.len());
        content.sort_by(|left, right| left.compare_to(right));
        let mut pending = Vec::new();
        for (index, asset) in content.iter_mut().enumerate() {
            asset.errored = false;
            asset.content = None;
            asset.warnings.clear();
            if matches!(asset.content_type, ContentType::Item | ContentType::Liquid | ContentType::Block) {
                context.content_array_fix.set(true);
            }
            match super::content_parser::ContentParser::declare(
                asset,
                index,
                context.world,
                context.units.as_deref_mut(),
                context.registry,
            ) {
                Ok(value) => {
                    self.added_content.push(value.target.clone());
                    pending.push(value);
                }
                Err(error) => {
                    asset.errored = true;
                    asset.warnings.push(error.clone());
                    report.unimplemented.push(error);
                }
            }
        }
        let mut registry = context.registry.clone();
        registry.set_current_mod(Some("dp".into()));
        let loaded_sounds: HashSet<_> = context.world.processors.globals.vars.keys()
            .filter_map(|name| name.strip_prefix("@sfx-").map(str::to_owned)).collect();
        let mut assets = super::declared_assets::DeclaredReadAssets {
            effect: context.effect_reader, sounds: &context.sounds,
            headless: context.headless, allow_asset_loading: false,
            loaded_sounds: &loaded_sounds,
        };
        for value in &pending {
            match super::content_parser::ContentParser::read_definition_fields(
                context.world,
                context.units.as_deref_mut(),
                &value.target,
                &value.fields,
                &registry,
                &mut assets,
            ) {
                Ok(warnings) => {
                    content[value.asset_index].warnings.extend(warnings.iter().cloned());
                    report.warnings.extend(warnings);
                }
                Err(error) => {
                    content[value.asset_index].errored = true;
                    content[value.asset_index].warnings.push(error.clone());
                    report.unimplemented.push(error);
                }
            }
        }
        for value in &pending {
            if content[value.asset_index].errored {
                continue;
            }
            super::content_parser::initialize_init(
                context.world,
                context.units.as_deref_mut(),
                &value.target,
            )?;
        }
        // DataPatcher performs all init calls before the virtual postInit pass.
        for value in &pending {
            if content[value.asset_index].errored {
                continue;
            }
            super::content_parser::initialize_post(
                context.world,
                context.units.as_deref_mut(),
                &value.target,
                &mut *context.block_post_init,
            )?;
        }
        for value in &pending {
            if content[value.asset_index].errored {
                continue;
            }
            let name = registry.name(value.key.content_type, value.key.id).unwrap();
            let variable = if value.key.content_type == ContentType::Status {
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
                    Some(match &value.target {
                        PatchTarget::Block(reference) => crate::logic::LogicObject::Block(reference.clone()),
                        PatchTarget::Weather(reference) => crate::logic::LogicObject::Weather(reference.clone()),
                        PatchTarget::TeamEntry(reference) => crate::logic::LogicObject::TeamEntry(reference.clone()),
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
            report.added_content.push(value.key);
        }
        context.world.processors.registry = context.registry.clone();
        if reload_content_world && !content.is_empty() {
            fix_content_arrays(context)?;
        }
        let mut index = 0;
        while index < patches.len() {
            let asset = &mut patches[index];
            asset.warnings.clear();
            asset.error = false;
            let parsed = parse_hjson_document(&asset.patch);
            let mut value = match parsed {
                Ok(Jval::Object(values)) => values,
                Ok(_) => {
                    asset.error = true;
                    asset.base.name.clear();
                    asset.warnings.push("Patch must be a JSON object.".into());
                    index += 1;
                    continue;
                }
                Err(error) => {
                    asset.error = true;
                    asset.base.name.clear();
                    asset.warnings.push(error.to_string());
                    index += 1;
                    continue;
                }
            };
            if let Some(planet) = context.planet {
                if let Some(required_index) =
                    value.iter().position(|(name, _)| name == "requiredPlanets")
                {
                    let (_, required) = value.remove(required_index);
                    if context.headless {
                        let required = match required {
                            Jval::Array(values) => values,
                            value => vec![value],
                        };
                        let matches = required.iter().map(string).collect::<Result<Vec<_>, _>>()?;
                        if !matches.iter().any(|name| name == planet) {
                            patches.remove(index);
                            report.removed_for_planet += 1;
                            continue;
                        }
                    }
                }
            }
            asset.base.name = match value.iter().find(|(name, _)| name == "name") {
                Some((_, value)) => string(value)?,
                None => String::new(),
            };
            if let Some(name_index) = value.iter().position(|(name, _)| name == "name") {
                value.remove(name_index);
            }
            asset.json = Jval::Object(value.clone());
            for (field, value) in value {
                if let Err(error) = self.assign_root(
                    context,
                    &registry,
                    field.split('.').map(str::to_owned).collect(),
                    &value,
                    &mut report,
                ) {
                    asset.warnings.push(error.clone());
                    report.warnings.push(error);
                }
            }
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
            ContentType::Block => PatchTarget::Block(registry.block_reference(id)),
            ContentType::Unit => PatchTarget::Unit(registry.unit_reference(id)),
            ContentType::Weather => PatchTarget::Weather(registry.weather_reference(id)),
            ContentType::Team => PatchTarget::TeamEntry(registry.team_entry_reference(id)),
            _ => PatchTarget::Other(key),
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
        let (target, path, visited) = context.canonical_path(target, &path, |content, path, previous| {
            self.records.push(PatchRecord { content, path, previous });
        }).inspect_err(|error| {
            if !error.contains("@NoPatch") { report.unimplemented.push(error.clone()); }
        })?;
        for visited in visited {
            if self.used_patches.insert(visited.clone()) { self.after_callbacks.push(visited); }
        }
        let key = target.key();
        let (content_target, nested, attributes, requirement_entry) = context.with_field(&target, &path, |field| {
            Ok((field.content_target(), field.nested(), matches!(field, Field::Attributes(_)),
                field.requirement_entry()))
        }).inspect_err(|error| {
            if !error.contains("@NoPatch") {
                report.unimplemented.push(format!("{}#{}.{}: {error}", key.content_type.name(), key.id, path.join(".")));
            }
        })?;
        let has_constructor = matches!(value, Jval::Object(values) if values.iter().any(|(name, _)| name == "type"));
        if has_constructor && content_target.is_some() {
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
                if self.used_patches.insert(next.clone()) { self.after_callbacks.push(next.clone()); }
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
        let bullets = context.combat.as_deref().and_then(|combat| combat.special_bullets);
        let headless = context.headless;
        let sound_assets: HashSet<_> = context.world.processors.globals.vars.keys()
            .filter_map(|name| name.strip_prefix("@sfx-").map(str::to_owned)).collect();
        let effect_reader = context.effect_reader;
        let sounds = context.sounds.clone();
        let mut assets = super::declared_assets::DeclaredReadAssets {
            effect: effect_reader, sounds: &sounds, headless,
            allow_asset_loading: false, loaded_sounds: &sound_assets,
        };
        let mut asset_warnings = Vec::new();
        let result = context.with_field(&target, &path, |field| {
            let requirement_field = field.requirement_field_identity();
            let shared_field = field.shared_field_identity();
            let record = if let Some(identity) = shared_field.as_ref() {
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
            if append {
                assets.append(field, value, registry, bullets, &mut asset_warnings).map(|()| None)
            } else {
                match field {
                    field @ (Field::EffectName(_) | Field::OptionalEffectName(_)
                        | Field::SoundName(_) | Field::SoundChoice(_) | Field::BlockDestroySound(_, _) | Field::Weapons(_)
                        | Field::Consumers(_, _) | Field::Shared(_)) => {
                        assets.assign(field, value, registry, &mut asset_warnings).map(|()| None)
                    }
                    field => field.assign_with_assets(value, registry, bullets, &sound_assets, headless),
                }
            }
        });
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
            match target {
                PatchTarget::Block(_) => {}
                PatchTarget::Unit(reference) => {
                    context.units.as_deref_mut().ok_or("Missing added unit owner during unapply")?
                        .resolve_unit_type_mut(reference).removed = true;
                }
                PatchTarget::TeamEntry(reference) => context.world.team_entries.resolve_mut(reference).removed = true,
                target => match target.key().content_type {
                    ContentType::Item => context.world.items[target.key().id as usize].removed = true,
                    ContentType::Liquid => context.world.liquids[target.key().id as usize].removed = true,
                    ContentType::Status => context.units.as_deref_mut()
                        .ok_or("Missing added status owner during unapply")?
                        .status_effects[target.key().id as usize].removed = true,
                    _ => {}
                },
            }
        }
        // Restoring loader membership never destroys original Block or UnitType bodies.
        *context.registry = self.original_registry.take().unwrap();
        context.world.blocks.restore_membership(std::mem::take(&mut self.original_blocks));
        context.world.team_entries.restore_membership(std::mem::take(&mut self.original_team_entries));
        if let Some(original) = self.original_units.take() {
            context.units.as_deref_mut().unwrap().unit_types.restore_membership(original);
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
        // Item, liquid and status content retains its existing representation.
        context.world.items.truncate(self.original_item_count);
        context.world.liquids.truncate(self.original_liquid_count);
        if let (Some(units), Some(original_status_count)) = (context.units.as_deref_mut(), self.original_status_count) {
            units.status_effects.truncate(original_status_count);
            for effect in &mut units.status_effects {
                effect.opposites.retain(|id| (*id as usize) < original_status_count);
                effect.affinities.retain(|id| (*id as usize) < original_status_count);
                effect.transitions.retain(|id, _| (*id as usize) < original_status_count);
            }
        }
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
            crate::io::type_io::Object::Content(kind, id) => {
                let index = *id as usize;
                match kind {
                    ContentType::Item => context.world.items[index].removed,
                    ContentType::Liquid => context.world.liquids[index].removed,
                    ContentType::Status => context.units.as_deref().unwrap().status_effects[index].removed,
                    _ => false,
                }
            }
            _ => false,
        });
        let block = context.world.resolve_block_mut(&reference);
        if clear_config { block.last_config = None; }
        block.check_content_array_capacity(item_count, liquid_count);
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
                    host.remove_tile(context.world, units, combat, context.registry, &tile)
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
