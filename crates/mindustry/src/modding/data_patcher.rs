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
};
use std::{collections::HashSet, sync::Arc};

pub const MAX_IMAGE_SIZE: i32 = 2000;
pub const PATCH_FORMAT_VERSION: i32 = 2;

/// The canonical owners are borrowed, never copied into a parallel patch model.
/// Maps can omit a unit owner only when their patches do not address unit/status content.
pub struct PatchContext<'a> {
    pub world: &'a mut World,
    pub units: Option<&'a mut UnitWorld>,
    pub combat: Option<&'a mut CombatWorld>,
    pub registry: &'a ContentRegistry,
    pub headless: bool,
    pub planet: Option<&'a str>,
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
            ContentType::Block => {
                if self.world.floors.contains_key(&key.id) {
                    Field::Object(self.world.floors.get_mut(&key.id).unwrap())
                } else {
                    Field::Object(
                        self.world
                            .blocks
                            .get_mut(index)
                            .ok_or("Block exists in registry but has no live definition")?,
                    )
                }
            }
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
        let registry = self.registry;
        let mut field = self.root(key)?;
        for part in path {
            field = field.child(part, registry)?;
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
                // Floor's inherited Block and the name/ID table represent the same Java object.
                if let Some(floor) = self.world.floors.get_mut(&key.id) {
                    floor.block.content.after_patch();
                    floor.block.offset = ((floor.block.size + 1) % 2) as f32 * 4.0;
                    floor.block.size_offset = -((floor.block.size - 1) / 2);
                    floor
                        .block
                        .init_consumers(&self.world.items, &self.world.liquids);
                    self.world.blocks[key.id as usize] = floor.block.clone();
                } else {
                    let block = &mut self.world.blocks[key.id as usize];
                    block.content.after_patch();
                    block.offset = ((block.size + 1) % 2) as f32 * 4.0;
                    block.size_offset = -((block.size - 1) / 2);
                    block.init_consumers(&self.world.items, &self.world.liquids);
                }
            }
            ContentType::Bullet => {}
            kind => return Err(format!("afterPatch for {} is not implemented", kind.name())),
        }
        Ok(())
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
}

#[derive(Default)]
pub struct DataPatcher {
    applied: bool,
    records: Vec<PatchRecord>,
    recorded: HashSet<(ContentKey, Vec<String>)>,
    used_patches: HashSet<ContentKey>,
    after_callbacks: Vec<ContentKey>,
}

impl DataPatcher {
    pub fn is_applied(&self) -> bool {
        self.applied
    }
    pub fn is_patched(&self, content: ContentKey) -> bool {
        self.used_patches.contains(&content)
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
        for asset in content {
            asset.errored = true;
            asset.content = None;
            asset.warnings.clear();
            let message = format!(
                "Content creation for '{}' requires the typed ContentParser initialization lifecycle",
                asset.base.path
            );
            asset.warnings.push(message.clone());
            report.unimplemented.push(message);
        }
        let registry = context.registry.clone();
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
            let previous = field.snapshot()?;
            self.recorded.insert((key, path.clone()));
            self.records.push(PatchRecord {
                content: key,
                path: path.clone(),
                previous,
            });
        }
        let result = if append {
            field.append(value, registry)
        } else {
            field.assign(value, registry)
        };
        match result {
            Ok(()) => {
                report.assignments += 1;
                Ok(())
            }
            Err(error) => Err(format!(
                "Failed to assign {}.{}: {error}",
                format!("{}#{}", key.content_type.name(), key.id),
                path.join(".")
            )),
        }
    }

    pub fn unapply(&mut self, context: &mut PatchContext<'_>) -> Result<(), String> {
        if !self.applied {
            return Ok(());
        }
        for record in self.records.drain(..).rev() {
            context
                .field(record.content, &record.path)?
                .restore(record.previous)?;
        }
        for &content in &self.after_callbacks {
            context.after_patch(content)?;
        }
        self.recorded.clear();
        self.used_patches.clear();
        self.after_callbacks.clear();
        self.applied = false;
        Ok(())
    }
}
