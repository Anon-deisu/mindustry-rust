// Source: core/src/mindustry/game/Schematics.java
//! The canonical user collection and launch-loadout index; rendering owns its preview buffers.
use super::{SchematicBlockKind, SchematicHandle, Schematics, rules_collections::RuleSet};
use crate::{
    TilePosition,
    core::World,
    entities::UnitWorld,
    ctype::{ContentKey, ContentRef, ContentValue},
    arc::structs::object_map::ObjectMap,
    content::{ContentRegistry, Loadouts, TechNodeRef},
    world::{
        Block, BlockStore, Building, BuildingRef,
        blocks::distribution::runtime::LogisticsBlock,
        meta::BuildVisibility,
    },
};
use std::{
    cell::RefCell,
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
};

pub struct SchematicLibraryContext<'a> {
    pub registry: &'a ContentRegistry,
    pub blocks: &'a BlockStore,
    pub world: &'a World,
    pub units: &'a UnitWorld,
    pub tech_node: &'a dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
    pub network_client: bool,
    pub researched: &'a RuleSet<ContentValue>,
}

#[derive(Default, Debug)]
pub struct SchematicLoadReport {
    pub failures: Vec<(PathBuf, String)>,
}

pub struct SchematicsLibrary {
    pub directory: PathBuf,
    all: Vec<SchematicHandle>,
    loadouts: ObjectMap<ContentRef, Vec<SchematicHandle>>,
    default_loadouts: ObjectMap<ContentRef, SchematicHandle>,
}

impl SchematicsLibrary {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            all: Vec::new(),
            loadouts: ObjectMap::new(),
            default_loadouts: ObjectMap::new(),
        }
    }
    pub fn all(&self) -> &[SchematicHandle] {
        &self.all
    }
    pub fn loadouts(&self) -> &ObjectMap<ContentRef, Vec<SchematicHandle>> {
        &self.loadouts
    }
    pub fn get_loadouts(&mut self, core: &ContentRef) -> &[SchematicHandle] {
        self.loadouts.get_or_insert_with(core.clone(), Vec::new)
    }
    pub fn get_default_loadout(&self, core: &ContentRef) -> Option<&SchematicHandle> {
        self.default_loadouts.get(core)
    }
    pub fn is_default_loadout(&self, schematic: &SchematicHandle) -> bool {
        self.default_loadouts
            .values()
            .any(|value| value.is_some_and(|value| Rc::ptr_eq(value, schematic)))
    }
    pub fn get_max_launch_size(block: &Block) -> i32 {
        block.size + 5 * 2
    }
    pub fn load(
        &mut self,
        builtins: &Loadouts,
        workshop_files: &[PathBuf],
        mod_files: &[(String, PathBuf)],
        context: &SchematicLibraryContext<'_>,
        kind: impl Fn(&ContentRef) -> SchematicBlockKind,
    ) -> io::Result<SchematicLoadReport> {
        self.all.clear();
        for schematic in builtins.all() {
            self.check_loadout(&schematic, false, context);
        }
        let mut files = Vec::new();
        walk(&self.directory, &mut files)?;
        files.extend(workshop_files.iter().cloned());
        let mut report = SchematicLoadReport::default();
        for path in files {
            if let Err(error) = self.load_file(&path, context, &kind) {
                report.failures.push((path, error.to_string()));
            }
        }
        for (mod_name, path) in mod_files {
            match self.load_file(path, context, &kind) {
                Ok(Some(schematic)) => schematic.borrow_mut().mod_name = Some(mod_name.clone()),
                Ok(None) => {}
                Err(error) => report.failures.push((path.clone(), error.to_string())),
            }
        }
        self.sort();
        Ok(report)
    }
    pub fn load_file(
        &mut self,
        path: &Path,
        context: &SchematicLibraryContext<'_>,
        kind: impl Fn(&ContentRef) -> SchematicBlockKind,
    ) -> io::Result<Option<SchematicHandle>> {
        if path.extension().and_then(|value| value.to_str()) != Some("msch") {
            return Ok(None);
        }
        let schematic = Rc::new(RefCell::new(Schematics::read_file(
            path,
            context.registry,
            context.blocks,
            kind,
            &|position| context.world.build_at(position).map(Building::object_ref),
            &|id| context.units.unit_ref(id),
            &context.world.team_entries,
            context.tech_node,
        )?));
        self.all.push(Rc::clone(&schematic));
        self.check_loadout(&schematic, true, context);
        if path.parent().unwrap() != self.directory {
            schematic.borrow_mut().tags.insert(
                "steamid".into(),
                path.parent()
                    .unwrap()
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        Ok(Some(schematic))
    }
    pub fn add(
        &mut self,
        schematic: SchematicHandle,
        context: &SchematicLibraryContext<'_>,
    ) -> io::Result<()> {
        self.all.push(Rc::clone(&schematic));
        let name = crate::arc::util::strings::sanitize_filename(&schematic.borrow().name());
        let path = self.find_file(&name);
        let result = self.write_file(
            &schematic, &path, context.registry, context.blocks,
            &|reference| context.world.resolve_building_ref(context.units, reference, None).tile,
        );
        if result.is_ok() {
            schematic.borrow_mut().file = Some(crate::arc::files::Fi::new(path));
        }
        // Schematics.add catches the file error, then still checks/sorts the same object.
        self.check_loadout(&schematic, true, context);
        self.sort();
        result
    }
    pub fn save_changes(
        &mut self,
        schematic: &SchematicHandle,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<()> {
        let result = self.write_changes(schematic, registry, blocks, position);
        self.sort();
        result
    }
    /// Original saveChanges reports a write exception before sorting the library.
    /// The script service supplies the application's actual UI error state.
    pub fn save_changes_with_feedback(
        &mut self,
        schematic: &SchematicHandle,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
        report: impl FnOnce(io::Error),
    ) {
        if let Err(cause) = self.write_changes(schematic, registry, blocks, position) {
            report(cause);
        }
        self.sort();
    }
    fn write_changes(
        &self,
        schematic: &SchematicHandle,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<()> {
        let file = schematic.borrow().file.clone();
        match file {
            Some(file) => self.write_file(schematic, &file, registry, blocks, position),
            None => Ok(()),
        }
    }
    pub fn remove(
        &mut self,
        schematic: &SchematicHandle,
        mut dispose_preview: impl FnMut(&SchematicHandle),
    ) {
        remove_identity(&mut self.all, schematic);
        let mut entries = self.loadouts.entries();
        while entries.has_next() {
            remove_identity(entries.next_entry_mut().value.unwrap(), schematic);
        }
        if let Some(file) = &schematic.borrow().file {
            // Fi.delete is a boolean; Schematics.remove does not inspect it.
            let _ = fs::remove_file(file);
        }
        dispose_preview(schematic);
        self.sort();
    }
    pub fn overwrite(
        &mut self,
        target: &SchematicHandle,
        replacement: &SchematicHandle,
        context: &SchematicLibraryContext<'_>,
        mut dispose_preview: impl FnMut(&SchematicHandle),
    ) -> io::Result<()> {
        dispose_preview(target);
        {
            let mut target = target.borrow_mut();
            let mut replacement = replacement.borrow_mut();
            target.tiles.clear();
            let copied_tiles = replacement.tiles.borrow().clone();
            target.tiles.extend(copied_tiles);
            target.width = replacement.width;
            target.height = replacement.height;
            replacement.labels = target.labels.clone();
            let copied_tags = target.tags.borrow().clone();
            replacement.tags.extend(copied_tags);
            replacement.file = target.file.clone();
        }
        let mut entries = self.loadouts.entries();
        while entries.has_next() {
            remove_identity(entries.next_entry_mut().value.unwrap(), target);
        }
        self.check_loadout(target, true, context);
        self.write_file(
            replacement,
            target.borrow().file.as_ref().unwrap(),
            context.registry,
            context.blocks,
            &|reference| context.world.resolve_building_ref(context.units, reference, None).tile,
        )
    }
    pub fn export_file(
        &self,
        schematic: &SchematicHandle,
        path: &Path,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<()> {
        self.write_file(schematic, path, registry, blocks, position)
    }
    pub fn export_base64(
        &self,
        schematic: &SchematicHandle,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<String> {
        Schematics::write_base64(&mut schematic.borrow_mut(), registry, blocks, position)
    }
    pub fn import_file(
        &mut self,
        path: &Path,
        context: &SchematicLibraryContext<'_>,
        kind: impl Fn(&ContentRef) -> SchematicBlockKind,
    ) -> io::Result<SchematicHandle> {
        let schematic = Rc::new(RefCell::new(Schematics::read_file(
            path,
            context.registry,
            context.blocks,
            kind,
            &|position| context.world.build_at(position).map(Building::object_ref),
            &|id| context.units.unit_ref(id),
            &context.world.team_entries,
            context.tech_node,
        )?));
        self.add(Rc::clone(&schematic), context)?;
        Ok(schematic)
    }
    pub fn import_base64(
        &mut self,
        text: &str,
        context: &SchematicLibraryContext<'_>,
        kind: impl Fn(&ContentRef) -> SchematicBlockKind,
    ) -> io::Result<SchematicHandle> {
        let schematic = Rc::new(RefCell::new(Schematics::read_base64(
            text,
            context.registry,
            context.blocks,
            kind,
            &|position| context.world.build_at(position).map(Building::object_ref),
            &|id| context.units.unit_ref(id),
            &context.world.team_entries,
            context.tech_node,
        )?));
        self.add(Rc::clone(&schematic), context)?;
        Ok(schematic)
    }
    fn write_file(
        &self,
        schematic: &SchematicHandle,
        path: &Path,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        Schematics::write_file(&mut schematic.borrow_mut(), path, registry, blocks, position)
    }
    fn find_file(&self, name: &str) -> PathBuf {
        let name = if name.is_empty() { "empty" } else { name };
        let mut index = 0;
        loop {
            let file = self.directory.join(if index == 0 {
                format!("{name}.msch")
            } else {
                format!("{name}_{index}.msch")
            });
            if !file.exists() {
                return file;
            }
            index += 1;
        }
    }
    // Schematics.checkLoadout and Schematic.findCore use instanceof CoreBlock.
    // A block's AI flags can be reassigned independently of its definition.
    pub(crate) fn is_loadout_core(world: &World, block: &ContentRef) -> bool {
        matches!(world.logistics.definition(block).as_deref(), Some(LogisticsBlock::Core(_)))
    }
    fn check_loadout(
        &mut self,
        schematic: &SchematicHandle,
        custom: bool,
        context: &SchematicLibraryContext<'_>,
    ) {
        let value = schematic.borrow();
        let is_core = |block: &ContentRef| Self::is_loadout_core(context.world, block);
        let tiles = value.tiles.borrow();
        let Some(core) = tiles.iter().find(|tile| is_core(&tile.borrow().block)) else {
            return;
        };
        let core_block = core.borrow().block.clone();
        let max_size = Self::get_max_launch_size(context.blocks.resolve(&core_block));
        if custom
            && (value.width > max_size
                || value.height > max_size
                || tiles.iter().any(|tile| {
                    let tile = tile.borrow();
                    let block = context.blocks.resolve(&tile.block);
                    matches!(block.build_visibility, BuildVisibility::SandboxOnly)
                        || !block.unlocked_rules(context.network_client, context.researched)
                })
                || tiles
                    .iter()
                    .filter(|tile| is_core(&tile.borrow().block))
                    .count()
                    > 1)
        {
            return;
        }
        self.loadouts
            .get_or_insert_with(core_block.clone(), Vec::new)
            .push(Rc::clone(schematic));
        if !custom {
            self.default_loadouts
                .put(core_block, Rc::clone(schematic));
        }
    }
    fn sort(&mut self) {
        self.all
            .sort_by(|left, right| left.borrow().compare_to(&right.borrow()));
    }
}
fn remove_identity(values: &mut Vec<SchematicHandle>, value: &SchematicHandle) {
    if let Some(index) = values.iter().position(|item| Rc::ptr_eq(item, value)) {
        values.remove(index);
    }
}
fn walk(directory: &Path, output: &mut Vec<PathBuf>) -> io::Result<()> {
    if !directory.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            walk(&entry.path(), output)?;
        } else if entry
            .path()
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("msch"))
        {
            output.push(entry.path());
        }
    }
    Ok(())
}
