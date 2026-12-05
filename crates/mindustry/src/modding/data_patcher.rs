// Source: core/src/mindustry/mod/DataPatcher.java
use super::{
    data::{ContentAsset, PatchAsset},
    patch_fields::{Field, Stored, string},
};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentKey, ContentType},
    entities::{CombatWorld, UnitWorld},
    io::json_reader::{Jval, parse_hjson_document},
    world::blocks::distribution::runtime::LogisticsBlock,
};
use std::{collections::HashSet, sync::Arc};

pub const MAX_IMAGE_SIZE: i32 = 2000;
pub const PATCH_FORMAT_VERSION: i32 = 2;

/// A synchronous host borrows application services separately from content
/// mutation, then binds the current registry for each original Tile.remove.
pub trait PatchWorldLifecycle {
    fn remove_tile(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        registry: &ContentRegistry,
        tile: &crate::world::TileRef,
    ) -> std::io::Result<()>;
}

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
    pub world_lifecycle: Option<&'a mut dyn PatchWorldLifecycle>,
}

impl PatchContext<'_> {
    fn root(&mut self, key: ContentKey) -> Result<Field<'_>, String> {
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
            ContentType::Block => Field::BlockObject(self.world, key.id),
            ContentType::Unit => {
                let units = self
                    .units
                    .as_deref_mut()
                    .ok_or("Unit patches require the live UnitWorld owner")?;
                let unit = units.unit_types.get_mut(&key.id).ok_or(
                    "Unit exists in registry but its concrete definition has not been ported",
                )?;
                Field::Object(Arc::<crate::type_::UnitType>::make_mut(unit))
            }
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
    fn field(&mut self, key: ContentKey, path: &[String]) -> Result<Field<'_>, String> {
        let mut registry = self.registry.clone();
        registry.set_current_mod(Some("dp".into()));
        let mut field = self.root(key)?;
        for part in path {
            field = field.child(part, &registry)?;
        }
        Ok(field)
    }
    fn canonical_path(
        &mut self,
        mut key: ContentKey,
        path: &[String],
    ) -> Result<(ContentKey, Vec<String>, Vec<ContentKey>), String> {
        let mut local = Vec::new();
        let mut visited = Vec::new();
        for part in path {
            if let Some(target) = self.field(key, &local)?.content_target() {
                key = target;
                local.clear();
                visited.push(key);
            }
            local.push(part.clone());
        }
        Ok((key, local, visited))
    }
    fn after_patch(&mut self, key: ContentKey) -> Result<(), String> {
        match key.content_type {
            ContentType::Item => self.world.items[key.id as usize].after_patch(),
            ContentType::Liquid => self.world.liquids[key.id as usize].after_patch(),
            ContentType::Status => self
                .units
                .as_deref_mut()
                .ok_or("Missing status owner while applying afterPatch")?
                .status_effects[key.id as usize]
                .after_patch(),
            ContentType::Unit => Arc::make_mut(
                self.units
                    .as_deref_mut()
                    .ok_or("Missing unit owner while applying afterPatch")?
                    .unit_types
                    .get_mut(&key.id)
                    .ok_or("Missing patched UnitType")?,
            )
            .after_patch(),
            ContentType::Block => {
                let item_count = self.registry.count(ContentType::Item);
                let liquid_count = self.registry.count(ContentType::Liquid);
                // Floor's inherited Block and the name/ID table represent the same Java object.
                if let Some(floor) = self.world.floors.get_mut(&key.id) {
                    floor.block.content.after_patch();
                    floor.block.offset = ((floor.block.size + 1) % 2) as f32 * 4.0;
                    floor.block.size_offset = -((floor.block.size - 1) / 2);
                    after_patch_block_consumers(
                        &mut floor.block,
                        &self.world.items[..item_count],
                        &self.world.liquids[..liquid_count],
                    );
                    self.world.blocks[key.id as usize] = floor.block.clone();
                } else {
                    let block = &mut self.world.blocks[key.id as usize];
                    block.content.after_patch();
                    block.offset = ((block.size + 1) % 2) as f32 * 4.0;
                    block.size_offset = -((block.size - 1) / 2);
                    after_patch_block_consumers(
                        block,
                        &self.world.items[..item_count],
                        &self.world.liquids[..liquid_count],
                    );
                }
                match self.world.logistics.definitions.get(&key.id) {
                    Some(LogisticsBlock::ConsumeGenerator(generator)) => {
                        generator.after_patch(&mut self.world.blocks[key.id as usize]);
                    }
                    Some(LogisticsBlock::HeaterGenerator(generator)) => {
                        generator.after_patch(&mut self.world.blocks[key.id as usize]);
                    }
                    _ => {}
                }
                self.world
                    .production
                    .after_patch(key.id, &mut self.world.blocks[key.id as usize]);
                refresh_block_views(self.world, key.id);
            }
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
    content: ContentKey,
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
    recorded: HashSet<(ContentKey, Vec<String>)>,
    used_patches: HashSet<ContentKey>,
    after_callbacks: Vec<ContentKey>,
    original_registry: Option<ContentRegistry>,
    original_item_count: usize,
    original_liquid_count: usize,
    original_block_count: usize,
    original_status_count: Option<usize>,
    added_content: Vec<ContentKey>,
    added_vars: Vec<String>,
}

impl DataPatcher {
    pub fn is_applied(&self) -> bool {
        self.applied
    }
    pub fn is_patched(&self, content: ContentKey) -> bool {
        self.used_patches.contains(&content)
    }
    pub fn added_content(&self) -> &[ContentKey] {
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
        if self.applied {
            self.unapply(context)?;
        }
        let mut report = PatchReport::default();
        if patches.is_empty() && content.is_empty() {
            return Ok(report);
        }
        self.applied = true;
        self.original_registry = Some(context.registry.clone());
        self.original_item_count = context.world.items.len();
        self.original_liquid_count = context.world.liquids.len();
        self.original_block_count = context.world.blocks.len();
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
            match super::content_parser::ContentParser::declare(
                asset,
                index,
                context.world,
                context.units.as_deref_mut(),
                context.registry,
            ) {
                Ok(value) => {
                    self.added_content.push(value.key);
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
        for value in &pending {
            match super::content_parser::ContentParser::read_definition_fields(
                context.world,
                context.units.as_deref_mut(),
                value.key,
                &value.fields,
                &registry,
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
            super::content_parser::initialize(
                context.world,
                context.units.as_deref_mut(),
                value.key,
            )?;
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
                    Some(crate::logic::LogicObject::Content {
                        kind: value.key.content_type as u8,
                        id: value.key.id,
                    }),
                    false,
                );
                self.added_vars.push(variable);
            }
            report.added_content.push(value.key);
        }
        if pending.iter().any(|value| {
            matches!(
                value.key.content_type,
                ContentType::Item | ContentType::Liquid | ContentType::Block
            )
        }) {
            fix_content_arrays(context)?;
            context.world.processors.registry = context.registry.clone();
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
        for &content in &self.after_callbacks {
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
        if self.used_patches.insert(key) {
            self.after_callbacks.push(key);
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
                if let Err(error) = self.assign_field(context, registry, key, child, value, report)
                {
                    report.warnings.push(error);
                }
            }
            Ok(())
        } else {
            self.assign_field(context, registry, key, path[2..].to_vec(), value, report)
        }
    }

    fn assign_field(
        &mut self,
        context: &mut PatchContext<'_>,
        registry: &ContentRegistry,
        key: ContentKey,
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
        let (key, path, visited) = match context.canonical_path(key, &path) {
            Ok(value) => value,
            Err(error) => {
                if !error.contains("@NoPatch") {
                    report.unimplemented.push(error.clone());
                }
                return Err(error);
            }
        };
        for visited in visited {
            if self.used_patches.insert(visited) {
                self.after_callbacks.push(visited);
            }
        }
        let bullets = context
            .combat
            .as_deref()
            .and_then(|combat| combat.special_bullets);
        let headless = context.headless;
        let sound_assets: HashSet<_> = context
            .world
            .processors
            .globals
            .vars
            .keys()
            .filter_map(|name| name.strip_prefix("@sfx-").map(str::to_owned))
            .collect();
        let field = match context.field(key, &path) {
            Ok(field) => field,
            Err(error) => {
                if !error.contains("@NoPatch") {
                    report.unimplemented.push(format!(
                        "{}#{}.{}: {error}",
                        key.content_type.name(),
                        key.id,
                        path.join(".")
                    ));
                }
                return Err(error);
            }
        };
        let has_constructor =
            matches!(value,Jval::Object(values) if values.iter().any(|(name,_)|name=="type"));
        if has_constructor && field.content_target().is_some() {
            let error="Constructing replacement content references requires a concrete ContentParser constructor".to_owned();
            report.unimplemented.push(error.clone());
            return Err(error);
        }
        if !append && !has_constructor {
            if let (Some(target), Jval::Object(values)) = (field.content_target(), value) {
                drop(field);
                if self.used_patches.insert(target) {
                    self.after_callbacks.push(target);
                }
                for (name, value) in values {
                    if let Err(error) = self.assign_field(
                        context,
                        registry,
                        target,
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
        if !append && field.nested() && !matches!(field, Field::Attributes(_)) && !has_constructor {
            if let Jval::Object(values) = value {
                drop(field);
                for (name, value) in values {
                    let mut child = path.clone();
                    child.extend(name.split('.').map(str::to_owned));
                    if let Err(error) =
                        self.assign_field(context, registry, key, child, value, report)
                    {
                        report.warnings.push(error);
                    }
                }
                return Ok(());
            }
        }
        if !self.recorded.contains(&(key, path.clone())) {
            let previous = match field.snapshot() {
                Ok(previous) => previous,
                Err(error) => {
                    report.unimplemented.push(error.clone());
                    return Err(error);
                }
            };
            self.recorded.insert((key, path.clone()));
            self.records.push(PatchRecord {
                content: key,
                path: path.clone(),
                previous,
            });
        }
        let result = if append {
            field
                .append_with_bullets(value, registry, bullets)
                .map(|()| None)
        } else {
            field.assign_with_assets(value, registry, bullets, &sound_assets, headless)
        };
        match result {
            Ok(warning) => {
                if let Some(warning) = warning {
                    report.warnings.push(warning);
                }
                report.assignments += 1;
                Ok(())
            }
            Err(error) => {
                if error.contains("constructor")
                    || error.contains("not implemented")
                    || error.contains("unimplemented")
                    || error.contains("not-yet-mapped")
                    || error.contains("typed factory")
                {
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
        if !self.applied {
            return Ok(());
        }
        for &key in &self.added_content {
            match key.content_type {
                ContentType::Item => context.world.items[key.id as usize].removed = true,
                ContentType::Liquid => context.world.liquids[key.id as usize].removed = true,
                // These declared Block classes inherit Content.removeContent's
                // empty body; remove their registry-owned definition below.
                ContentType::Block => context.world.blocks[key.id as usize].content.removed = true,
                ContentType::Status => {
                    context
                        .units
                        .as_deref_mut()
                        .ok_or("Missing added status owner during unapply")?
                        .status_effects[key.id as usize]
                        .removed = true
                }
                _ => {}
            }
        }
        // Restore loader membership before resetters, while the removed original
        // definitions still exist for source-object restores and Tile callbacks.
        *context.registry = self.original_registry.take().unwrap();
        context.world.processors.registry = context.registry.clone();
        self.applied = false;
        for record in self.records.drain(..).rev() {
            // Java logs a failing resetter and continues with the remaining ones.
            if let Err(error) = context.field(record.content, &record.path)
                .and_then(|field| field.restore(record.previous))
            {
                eprintln!("Failed to un-apply patch: {error}");
            }
        }
        for variable in self.added_vars.drain(..) {
            context.world.processors.globals.vars.remove(&variable);
        }
        for &content in &self.after_callbacks {
            context.after_patch(content)?;
        }
        if self.added_content.iter().any(|value| {
            matches!(value.content_type, ContentType::Item | ContentType::Liquid | ContentType::Block)
        }) {
            fix_content_arrays(context)?;
        }
        // Current editor Tiles have now run original remove/remap while their
        // old definitions and real subtype state were still available.
        context.world.items.truncate(self.original_item_count);
        context.world.liquids.truncate(self.original_liquid_count);
        context.world.blocks.truncate(self.original_block_count);
        context.world.logistics.definitions.retain(|id, _| {
            (*id as usize) < self.original_block_count
        });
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
        self.added_content.clear();
        context.refresh_ammo_views();
        self.recorded.clear();
        self.used_patches.clear();
        self.after_callbacks.clear();
        Ok(())
    }
}

fn replacement_block(context: &PatchContext<'_>, id: crate::ContentId) -> crate::ContentId {
    let old = context.world.block(id);
    let Some(replacement) = context.registry.id(ContentType::Block, &old.name) else {
        return crate::content::Blocks::AIR;
    };
    // The concrete runtime class must match, not merely its parent Block type.
    if context.world.block(replacement).subclass == old.subclass {
        replacement
    } else {
        crate::content::Blocks::AIR
    }
}

pub fn fix_content_arrays(context: &mut PatchContext<'_>) -> Result<(), String> {
    let item_count = context.registry.count(ContentType::Item);
    let liquid_count = context.registry.count(ContentType::Liquid);
    context.world.item_count = item_count;
    context.world.liquid_count = liquid_count;
    for index in 0..context.registry.count(ContentType::Block) {
        let block = &context.world.blocks[index];
        if block.synthetic() {
            let clear_config = block.last_config.as_deref().is_some_and(|config| {
                if let crate::io::type_io::Object::Content(kind, id) = config {
                    let index = *id as usize;
                    match kind {
                        ContentType::Block => context.world.blocks[index].content.removed,
                        ContentType::Item => context.world.items[index].removed,
                        ContentType::Liquid => context.world.liquids[index].removed,
                        ContentType::Status => context.units.as_deref().unwrap().status_effects[index].removed,
                        _ => false,
                    }
                } else { false }
            });
            let block = &mut context.world.blocks[index];
            if clear_config { block.last_config = None; }
            block.check_content_array_capacity(item_count, liquid_count);
        }
    }
    for index in 0..context.registry.count(ContentType::Block) {
        refresh_block_views(context.world, index as crate::ContentId);
    }
    if !context.editor || context.headless { return Ok(()); }
    let size = context.world.width() * context.world.height();
    for index in 0..size as usize {
        // Source captures this exact Tile before any reentrant mutation.
        let tile = context.world.tiles.geti(index).object_ref();
        let floor = context.world.resolve_tile(&tile).floor;
        if context.world.block(floor).content.removed {
            let mapped = replacement_block(context, floor);
            context.world.set_floor_on_tile(&tile, mapped);
        }
        let overlay = context.world.resolve_tile(&tile).overlay;
        if context.world.block(overlay).content.removed {
            let mapped = replacement_block(context, overlay);
            context.world.set_overlay_on_tile(&tile, mapped);
        }
        let block = context.world.resolve_tile(&tile).block;
        if context.world.block(block).content.removed {
            let mapped = replacement_block(context, block);
            if mapped == crate::content::Blocks::AIR {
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
    Ok(())
}

pub(crate) fn refresh_block_views(world: &mut World, id: crate::ContentId) {
    let block = &world.blocks[id as usize];
    world.production.refresh_block_base(id, block);
    world.defense.refresh_block_base(id, block);
    world.payloads.refresh_block_base(id, block);
    crate::world::blocks::environment::EnvironmentRuntime::refresh_block_base(world, id);
}
