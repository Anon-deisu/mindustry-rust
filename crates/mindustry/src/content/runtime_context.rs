// Source: core/src/mindustry/content/TechTree.java
// Source: core/src/mindustry/content/ErekirTechTree.java
// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/type/Planet.java
// Source: core/src/mindustry/type/UnitType.java
// Source: core/src/mindustry/world/Block.java (postInit)
// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/net/NetworkIO.java
// Source: core/src/mindustry/core/Logic.java
use super::{
    ContentRegistry, ErekirTechTree, Planets, SectorPresets, SerpuloTechTree, TechTree,
    TechTreeContext, tech_tree::TechNodeSaveContext,
};
use crate::{
    ContentId,
    arc::settings::{SettingValue, Settings},
    core::{Logic, World, logic::CampaignSimulation},
    ctype::{ContentKey, ContentRef, ContentType, ContentValue, UnlockableContent},
    entities::UnitWorld,
    type_::{ItemStack, ItemStackArrayRef, Planet, SectorPreset, UnitProductionRecipe, UnitRequirementSource, UnitType, Weather},
    ui::Bundle,
    world::{
        blocks::{defense::turrets::TurretDefinition, units::content},
        meta::BlockFlag,
    },
};
use std::{collections::HashSet, io};

/// Borrowed access to the content objects owned by the running application.
/// Unit content retains the same body before and after initialization or patches.
pub struct RuntimeTechContext<'a> {
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub weathers: &'a mut [Weather],
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub settings: &'a mut Settings,
    pub bundle: Option<&'a Bundle>,
}

/// SaveVersion's TechNode pass needs only the original read-only content views.
pub struct RuntimeTechSaveContext<'a> {
    pub world: &'a World,
    pub units: &'a UnitWorld,
    pub weathers: &'a [Weather],
    pub planets: &'a [Planet],
    pub presets: &'a [SectorPreset],
    pub settings: &'a mut Settings,
}

impl TechNodeSaveContext for RuntimeTechSaveContext<'_> {
    fn save_content_name(&self, content: &ContentValue) -> &str {
        &unlockable_content_value_slices(
            self.world, self.units, self.weathers, self.planets, self.presets, content,
        ).name
    }
    fn save_item_name(&self, item: ContentId) -> &str {
        &self.world.items[item as usize].name
    }
    fn save_setting_int(&self, key: &str) -> Option<i32> {
        self.settings.get(key).map(|_| self.settings.get_int(key))
    }
    fn save_set_setting_int(&mut self, key: &str, value: i32) {
        self.settings.put(key, SettingValue::Int(value));
    }
}

/// The production graph needs no mutable gameplay or progression state.
pub struct RuntimeUnitRequirements<'a> {
    pub world: &'a World,
    pub units: &'a UnitWorld,
}

/// Resolves a current-loader enumeration entry. Retained values use
/// `unlockable_content_value` so ordinal reuse cannot change a retained receiver.
pub fn unlockable_content<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [Weather],
    planets: &'a Planets,
    presets: &'a SectorPresets,
    key: ContentKey,
) -> &'a UnlockableContent {
    unlockable_content_slices(world, units, weathers, &planets.all, &presets.all, key)
}

fn unlockable_content_slices<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [Weather],
    planets: &'a [Planet],
    presets: &'a [SectorPreset],
    key: ContentKey,
) -> &'a UnlockableContent {
    match key.content_type {
        ContentType::Block => &world.blocks[key.id as usize].content,
        ContentType::Team => &world.team_entries.resolve(&world.team_entries.current(key.id).unwrap()).unlockable,
        ContentType::Item => &world.items[key.id as usize].unlockable,
        ContentType::Liquid => &world.liquids[key.id as usize].unlockable,
        ContentType::Unit => &units.unit_type(key.id).unlockable,
        ContentType::Status => &units.status_effects[key.id as usize].unlockable,
        ContentType::Weather => &weathers[key.id as usize].unlockable,
        ContentType::Planet => &planets[key.id as usize].unlockable,
        ContentType::Sector => &presets[key.id as usize].unlockable,
        kind => panic!("{kind} is not registered unlockable content"),
    }
}

/// TypeIO tag9 reads the current original content's actual TechNode once.
pub fn read_tech_node(
    world: &World,
    units: &UnitWorld,
    weathers: &[Weather],
    planets: &[Planet],
    presets: &[SectorPreset],
    key: ContentKey,
) -> io::Result<Option<super::TechNodeRef>> {
    read_tech_node_parts(
        &world.blocks, &world.team_entries, &world.items, &world.liquids,
        units, weathers, planets, presets, key,
    )
}

/// The same lookup with disjoint original World fields for a nested building reader.
pub fn read_tech_node_parts(
    blocks: &crate::world::BlockStore,
    team_entries: &crate::type_::TeamEntryStore,
    items: &crate::type_::ItemStore,
    liquids: &crate::type_::LiquidStore,
    units: &UnitWorld,
    weathers: &[Weather],
    planets: &[Planet],
    presets: &[SectorPreset],
    key: ContentKey,
) -> io::Result<Option<super::TechNodeRef>> {
    let index = key.id as usize;
    let content = match key.content_type {
        ContentType::Block => blocks.get(index).map(|block| &block.content),
        ContentType::Team => team_entries.current(key.id)
            .map(|reference| &team_entries.resolve(&reference).unlockable),
        ContentType::Item => items.get(index).map(|value| &value.unlockable),
        ContentType::Liquid => liquids.get(index).map(|value| &value.unlockable),
        ContentType::Unit => units.unit_types.get(&key.id).map(|value| &value.unlockable),
        ContentType::Status => units.status_effects.get(index).map(|value| &value.unlockable),
        ContentType::Weather => weathers.get(index).map(|value| &value.unlockable),
        ContentType::Planet => planets.get(index).map(|value| &value.unlockable),
        ContentType::Sector => presets.get(index).map(|value| &value.unlockable),
        _ => None,
    }.ok_or_else(|| io::Error::new(
        io::ErrorKind::InvalidData, "TechNode content is not a live UnlockableContent",
    ))?;
    Ok(content.tech_node.clone())
}

/// Resolves a retained content value without rebinding its Block or UnitType identity.
pub fn unlockable_content_value<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [Weather],
    planets: &'a Planets,
    presets: &'a SectorPresets,
    content: &ContentValue,
) -> &'a UnlockableContent {
    unlockable_content_value_slices(world, units, weathers, &planets.all, &presets.all, content)
}

pub fn unlockable_content_value_slices<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [Weather],
    planets: &'a [Planet],
    presets: &'a [SectorPreset],
    content: &ContentValue,
) -> &'a UnlockableContent {
    match content {
        ContentValue::Item(reference) => &world.items.resolve(reference).unlockable,
        ContentValue::Liquid(reference) => &world.liquids.resolve(reference).unlockable,
        ContentValue::Status(reference) => &units.status_effects.resolve(reference).unlockable,
        ContentValue::Block(reference) => &world.resolve_block(reference).content,
        ContentValue::Weather(reference) => &Weather::resolve(weathers, reference).unlockable,
        ContentValue::Unit(reference) => &units.resolve_unit_type(reference).unlockable,
        ContentValue::TeamEntry(reference) => &world.team_entries.resolve(reference).unlockable,
        ContentValue::Other(key) => {
            unlockable_content_slices(world, units, weathers, planets, presets, *key)
        }
    }
}

/// Source: NetworkIO.writeWorld's instanceof UnlockableContent/unlocked/techNode predicate.
pub fn unlocked_with_tech_node(
    logic: &Logic,
    planets: &Planets,
    presets: &SectorPresets,
    key: ContentKey,
) -> bool {
    match key.content_type {
        ContentType::Bullet
        | ContentType::UnitCommand
        | ContentType::UnitStance
        | ContentType::MechUnused
        | ContentType::EffectUnused
        | ContentType::LoadoutUnused
        | ContentType::TypeidUnused
        | ContentType::Error
        | ContentType::AmmoUnused => false,
        _ => {
            let content = unlockable_content(
                &logic.world,
                &logic.units,
                &logic.weather.definitions,
                planets,
                presets,
                key,
            );
            content.unlocked_rules(logic.network_client, &logic.state.rules.borrow().researched)
                && content.tech_node.is_some()
        }
    }
}

impl UnitRequirementSource for RuntimeUnitRequirements<'_> {
    fn unit_type(&self, unit: &ContentRef) -> &UnitType {
        self.units.resolve_unit_type(unit)
    }
    fn block_requirements(&self, block: &ContentRef) -> &ItemStackArrayRef {
        &self.world.resolve_block(block).requirements
    }
    fn item_reference(&self, item: ContentId) -> ContentRef { self.world.items.current_ref(item) }
    fn item_id(&self, item: &ContentRef) -> ContentId { self.world.items.resolve(item).id() }
    fn item_count(&self) -> usize {
        self.world.items.len()
    }
    fn item_cost(&self, item: &ContentRef) -> f32 {
        self.world.items.resolve(item).cost
    }
    fn production_recipe(&self, unit: &ContentRef) -> Option<UnitProductionRecipe> {
        content::production_recipe(&self.world.blocks, &self.world.payloads.definitions, unit)
    }
    fn reconstructor_dependencies(&self, unit: &ContentRef) -> Vec<ContentRef> {
        content::reconstructor_dependencies(&self.world.blocks, &self.world.payloads.definitions, unit)
    }
}

impl UnitRequirementSource for RuntimeTechContext<'_> {
    fn unit_type(&self, unit: &ContentRef) -> &UnitType {
        self.units.resolve_unit_type(unit)
    }
    fn block_requirements(&self, block: &ContentRef) -> &ItemStackArrayRef {
        &self.world.resolve_block(block).requirements
    }
    fn item_reference(&self, item: ContentId) -> ContentRef { self.world.items.current_ref(item) }
    fn item_id(&self, item: &ContentRef) -> ContentId { self.world.items.resolve(item).id() }
    fn item_count(&self) -> usize {
        self.world.items.len()
    }
    fn item_cost(&self, item: &ContentRef) -> f32 {
        self.world.items.resolve(item).cost
    }
    fn production_recipe(&self, unit: &ContentRef) -> Option<UnitProductionRecipe> {
        content::production_recipe(&self.world.blocks, &self.world.payloads.definitions, unit)
    }
    fn reconstructor_dependencies(&self, unit: &ContentRef) -> Vec<ContentRef> {
        content::reconstructor_dependencies(&self.world.blocks, &self.world.payloads.definitions, unit)
    }
}

impl TechTreeContext for RuntimeTechContext<'_> {
    fn bind_content(&self, key: ContentKey) -> ContentValue {
        match key.content_type {
            ContentType::Item => ContentValue::Item(self.world.items.current_ref(key.id)),
            ContentType::Liquid => ContentValue::Liquid(self.world.liquids.current_ref(key.id)),
            ContentType::Status => ContentValue::Status(self.units.status_effects.current_ref(key.id)),
            ContentType::Block => ContentValue::Block(self.world.block_ref(key.id)),
            ContentType::Unit => ContentValue::Unit(self.units.unit_type_ref(key.id)),
            ContentType::Weather => ContentValue::Weather(self.weathers[key.id as usize].reference()),
            ContentType::Team => ContentValue::TeamEntry(self.world.team_entries.current(key.id).unwrap()),
            _ => ContentValue::Other(key),
        }
    }
    fn content(&self, content: &ContentValue) -> &UnlockableContent {
        unlockable_content_value(self.world, self.units, self.weathers, self.planets, self.presets, content)
    }
    fn content_mut(&mut self, content: &ContentValue) -> &mut UnlockableContent {
        let key = match content {
            ContentValue::Item(reference) => return &mut self.world.items.resolve_mut(reference).unlockable,
            ContentValue::Liquid(reference) => return &mut self.world.liquids.resolve_mut(reference).unlockable,
            ContentValue::Status(reference) => return &mut self.units.status_effects.resolve_mut(reference).unlockable,
            ContentValue::Block(reference) => return &mut self.world.resolve_block_mut(reference).content,
            ContentValue::Weather(reference) => return &mut Weather::resolve_mut(self.weathers, reference).unlockable,
            ContentValue::Unit(reference) => return &mut self.units.resolve_unit_type_mut(reference).unlockable,
            ContentValue::TeamEntry(reference) => return &mut self.world.team_entries.resolve_mut(reference).unlockable,
            ContentValue::Other(key) => key,
        };
        match key.content_type {
            ContentType::Weather => &mut self.weathers[key.id as usize].unlockable,
            ContentType::Planet => &mut self.planets.all[key.id as usize].unlockable,
            ContentType::Sector => &mut self.presets.all[key.id as usize].unlockable,
            kind => panic!("{kind} is not technology-tree content"),
        }
    }
    fn research_requirements(&mut self, content: &ContentValue) -> ItemStackArrayRef {
        let key = match content {
            ContentValue::Block(reference) => return self.world.resolve_block(reference).research_requirements(),
            ContentValue::Item(_) | ContentValue::Liquid(_) | ContentValue::Status(_) | ContentValue::Weather(_) | ContentValue::TeamEntry(_) => return ItemStackArrayRef::empty(),
            ContentValue::Unit(reference) => return self.units.resolve_unit_type(reference).research_requirements(self),
            ContentValue::Other(key) => key,
        };
        match key.content_type {
            ContentType::Item | ContentType::Liquid | ContentType::Planet | ContentType::Sector
                | ContentType::Status | ContentType::Weather => ItemStackArrayRef::empty(),
            kind => panic!("{kind} is not technology-tree content"),
        }
    }
    fn item_reference(&self, item: ContentId) -> ContentRef { self.world.items.current_ref(item) }
    fn copper_reference(&self) -> ContentRef { self.world.processors.registry.item_builtin_reference(crate::content::Items::COPPER) }
    fn dependencies(&mut self, content: &ContentValue) -> Vec<ContentValue> {
        let key = match content {
            ContentValue::Block(reference) => {
                let mut result = Vec::new();
                self.world.resolve_block(reference).get_dependencies(|dependency| result.push(ContentValue::Item(dependency)));
                return result;
            }
            ContentValue::Item(_) | ContentValue::Liquid(_) | ContentValue::Status(_) | ContentValue::Weather(_) | ContentValue::TeamEntry(_) => return Vec::new(),
            ContentValue::Unit(reference) => return self.units.resolve_unit_type(reference).get_dependencies(self),
            ContentValue::Other(key) => key,
        };
        match key.content_type {
            ContentType::Item | ContentType::Liquid | ContentType::Planet | ContentType::Sector
                | ContentType::Status | ContentType::Weather => Vec::new(),
            kind => panic!("{kind} is not technology-tree content"),
        }
    }
    fn item_name(&self, item: ContentId) -> &str {
        &self.world.items[item as usize].name
    }
    fn setting_int(&self, key: &str) -> Option<i32> {
        self.settings.get(key).map(|_| self.settings.get_int(key))
    }
    fn set_setting_int(&mut self, key: &str, value: i32) {
        self.settings.put(key, SettingValue::Int(value));
    }
    fn localized(&self, key: &str) -> Option<&str> {
        self.bundle.and_then(|bundle| bundle.get(key))
    }
}

/// ErekirTechTree.rebalance visits the canonical projectile definitions once per load.
fn rebalance(logic: &mut Logic, serpulo_items: &[ContentRef]) {
    let mut balanced = HashSet::new();
    for unit in logic.units.unit_types.values() {
        if unit.type_class().is_erekir() {
            balanced.extend(unit.weapons.iter().map(|weapon| weapon.borrow().bullet));
        }
    }
    for block in logic.world.blocks.active() {
        let Some(definition) = logic.world.defense.turrets.blocks.get(&block.object_id()) else {
            continue;
        };
        if block
            .requirements
            .iter()
            .any(|stack| !serpulo_items.contains(stack.borrow().item.as_ref().unwrap()))
        {
            match &*definition.borrow() {
                TurretDefinition::Item(turret) => {
                    balanced.extend(turret.ammo_types.iter().map(|(_, bullet)| *bullet));
                }
                TurretDefinition::ContinuousLiquid(turret) => {
                    balanced.extend(turret.ammo_types.iter().map(|(_, bullet)| *bullet));
                }
                TurretDefinition::Continuous(turret) => {
                    balanced.insert(turret.shoot_type);
                }
                _ => {}
            }
        }
    }
    for bullet in balanced {
        logic.combat.bullet_types[bullet as usize].damage *= 0.75;
    }
}

/// Runs after unit/factory/turret registration against the original content bodies.
pub fn initialize(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut Planets,
    presets: &mut SectorPresets,
    settings: &mut Settings,
    bundle: Option<&Bundle>,
    serpulo_items: &[ContentRef],
) -> io::Result<TechTree> {
    let tree = load_tech_tree(logic, planets, presets, settings, bundle, serpulo_items);
    initialize_progression(logic, registry, planets, presets, settings, bundle, &tree)?;
    Ok(tree)
}

/// ContentLoader.createBaseContent's two technology trees, before Content.init/postInit.
pub fn load_tech_tree(
    logic: &mut Logic,
    planets: &mut Planets,
    presets: &mut SectorPresets,
    settings: &mut Settings,
    bundle: Option<&Bundle>,
    serpulo_items: &[ContentRef],
) -> TechTree {
    let mut tree = TechTree::new();
    let load_services = |content: &mut UnlockableContent| {
        if let Some(bundle) = bundle {
            content.load_services(bundle, Some(settings));
        } else {
            content.load_unlock_settings(settings);
        }
    };
    logic.world.blocks.for_each_active_mut(|block| {
        load_services(&mut block.content);
    });
    for reference in logic.world.items.snapshot_membership() {
        let item = logic.world.items.resolve_mut(&reference);
        load_services(&mut item.unlockable);
    }
    for reference in logic.world.liquids.snapshot_membership() {
        let liquid = logic.world.liquids.resolve_mut(&reference);
        load_services(&mut liquid.unlockable);
    }
    for reference in logic.units.status_effects.snapshot_membership() {
        let status = logic.units.status_effects.resolve_mut(&reference);
        load_services(&mut status.unlockable);
    }
    logic.units.unit_types.for_each_active_mut(|unit| {
        load_services(&mut unit.unlockable);
    });
    for weather in &mut logic.weather.definitions {
        load_services(&mut weather.unlockable);
    }
    for planet in &mut planets.all {
        load_services(&mut planet.unlockable);
    }
    for preset in &mut presets.all {
        load_services(&mut preset.unlockable);
    }
    logic.world.team_entries.for_each_active_mut(|entry| load_services(&mut entry.unlockable));
    {
        let mut context = RuntimeTechContext {
            world: &mut logic.world,
            units: &mut logic.units,
            weathers: &mut logic.weather.definitions,
            planets,
            presets,
            settings,
            bundle,
        };
        let root = SerpuloTechTree::load(&mut tree, &mut context);
        context.planets.all[Planets::SERPULO as usize].tech_tree = Some(root);
    }
    rebalance(logic, serpulo_items);
    let item_count = logic.world.items.len();
    {
        let mut context = RuntimeTechContext {
            world: &mut logic.world,
            units: &mut logic.units,
            weathers: &mut logic.weather.definitions,
            planets,
            presets,
            settings,
            bundle,
        };
        let root = ErekirTechTree::load_tree(&mut tree, &mut context, 0..item_count as ContentId);
        context.planets.all[Planets::EREKIR as usize].tech_tree = Some(root);
    }
    tree
}

/// Deferred mod research is resolved after load_tech_tree and before this initialization pass.
pub fn initialize_progression(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut Planets,
    presets: &mut SectorPresets,
    settings: &mut Settings,
    bundle: Option<&Bundle>,
    tree: &TechTree,
) -> io::Result<()> {
    let wall_ore_suffix = bundle
        .and_then(|bundle| bundle.get("wallore"))
        .unwrap_or("???wallore???");
    let ore_blocks: Vec<_> = logic.world.blocks.active()
        .filter(|block| block.is_vanilla() && block.kind == crate::world::BlockKind::OreBlock)
        .map(|block| block.reference())
        .collect();
    for reference in ore_blocks {
        let (item_ref, item_name, item_color) = {
            let block = logic.world.blocks.resolve(&reference);
            let item_ref = block.item_drop.clone().unwrap();
            let item = logic.world.items.resolve(&item_ref);
            (item_ref, item.localized_name.clone(), item.color)
        };
        let mut definition = logic.world.environment.definitions[&reference.object_id()].borrow_mut();
        let crate::world::blocks::environment::EnvironmentBlock::OreBlock(ore) = &mut *definition else {
            unreachable!()
        };
        ore.setup(
            logic.world.blocks.resolve_mut(&reference),
            item_ref,
            &item_name,
            item_color,
            wall_ore_suffix,
        );
    }
    logic.combat.initialize_definitions(|reference| {
        let unit = logic.units.resolve_unit_type(reference);
        unit.lifetime * unit.speed
    }, registry);
    let unit_refs = logic.units.unit_types.snapshot_membership();
    for reference in unit_refs.values() {
        logic.units.resolve_unit_type_mut(reference).init_gameplay(&mut logic.combat, &mut logic.effects, registry);
        logic.units.estimate_dps_ref(reference, &logic.combat.bullet_types);
    }
    presets.init(&mut planets.all);
    {
        let mut context = RuntimeTechContext {
            world: &mut logic.world,
            units: &mut logic.units,
            weathers: &mut logic.weather.definitions,
            planets,
            presets,
            settings,
            bundle,
        };
        for index in 0..context.planets.all.len() {
            let planet = &mut context.planets.all[index];
            planet.initialize_rules_and_stats(context.settings, registry)?;
            let (id, assigned, auto) = (planet.id(), planet.tech_tree, planet.auto_assign_planet);
            let root = tree.initialize_planet(id, assigned, auto, &mut context);
            let planet = &mut context.planets.all[index];
            planet.tech_tree = root;
            planet.initialize_sector_progression(
                context.settings,
                registry,
                &logic.state,
                &context.presets.all, &context.world.items
            )?;
        }
    }
    // ContentLoader's postInit pass follows every content.init, in ContentType order.
    for reference in logic.world.items.snapshot_membership() {
        let item = logic.world.items.resolve_mut(&reference);
        item.unlockable.post_init();
    }
    let items = &logic.world.items;
    let logistics = &logic.world.logistics;
    logic.world.blocks.for_each_active_mut(|block| {
        block.post_init(items, &planets.all, Planets::SUN);
        if let Some(crate::world::blocks::distribution::runtime::LogisticsBlock::Core(core)) =
            logistics.definition(&block.reference()).as_deref()
        {
            core.post_init(block, &mut logic.units);
        }
    });
    for reference in logic.world.liquids.snapshot_membership() {
        let liquid = logic.world.liquids.resolve_mut(&reference);
        liquid.unlockable.post_init();
    }
    for reference in logic.units.status_effects.snapshot_membership() {
        let status = logic.units.status_effects.resolve_mut(&reference);
        status.unlockable.post_init();
    }
    logic.units.unit_types.for_each_active_mut(|unit| unit.post_init());
    for weather in &mut logic.weather.definitions {
        weather.unlockable.post_init();
    }
    for preset in &mut presets.all {
        preset.unlockable.post_init();
    }
    for planet in &mut planets.all {
        planet.unlockable.post_init();
    }
    logic.world.team_entries.for_each_active_mut(|entry| entry.post_init());
    Ok(())
}

/// SaveVersion.writeMeta saves every live TechTree node before writing the metadata tags.
pub fn flush_tech_nodes<C: TechNodeSaveContext + ?Sized>(tree: &TechTree, context: &mut C) {
    for &id in &tree.all {
        tree.original_ref(id).save(context);
    }
}

/// Source: SaveVersion.writeMeta, through SectorInfo.prepare and Sector.saveInfo.
/// The client invokes the planet generator's beforeSaveWrite immediately after this function.
pub fn prepare_campaign(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut Planets,
    presets: &SectorPresets,
    settings: &mut Settings,
) -> io::Result<()> {
    prepare_campaign_slices(logic, registry, &mut planets.all, &presets.all, settings)
}

pub fn prepare_campaign_slices(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut [Planet],
    presets: &[SectorPreset],
    settings: &mut Settings,
) -> io::Result<()> {
    prepare_campaign_parts(
        &logic.state, &logic.world, &logic.units, &logic.spawner,
        registry, planets, presets, settings,
    )
}

/// The same pre-write metadata pass over the live frame owners, including
/// synchronous saves fired while GameOverEvent holds the event context.
pub fn prepare_campaign_parts(
    state: &crate::game::GameState,
    world: &World,
    units: &UnitWorld,
    spawner: &crate::ai::WaveSpawner,
    registry: &ContentRegistry,
    planets: &mut [Planet],
    presets: &[SectorPreset],
    settings: &mut Settings,
) -> io::Result<()> {
    let key = state.rules.borrow().sector.unwrap();
    let planet = &mut planets[key.planet as usize];
    let mut sector_borrow = planet.sectors[key.id as usize].borrow_mut();
    let sector = &mut *sector_borrow;
    let preset_name = sector
        .preset
        .map(|id| presets[id as usize].name.as_str());
    let launch_pad_efficiencies = world.block_indexer
        .flagged(state.rules.borrow().default_team, BlockFlag::LaunchPad)
        .iter()
        .map(|id| world.buildings[id].efficiency);
    sector.info.borrow_mut().prepare(
        state,
        world,
        units,
        preset_name,
        spawner.count_spawns(),
        launch_pad_efficiencies,
    );
    sector.save_info(&planet.unlockable.mappable.name, settings, registry, &world.blocks, &world.items)
}

/// Source: Logic's SaveLoadEvent listener and the campaign values read by Logic.update/play.
pub fn restore_campaign(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut Planets,
    presets: &SectorPresets,
    settings: &mut Settings,
    is_map: bool,
    marker_textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>,
) -> io::Result<()> {
    let Some(key) = logic.state.rules.borrow().sector else {
        logic.campaign = None;
        return Ok(());
    };
    logic.state.rules.borrow_mut().core_incinerates = true;
    logic.state.rules.borrow_mut().can_game_over = true;
    logic.state.rules.borrow_mut().allow_edit_rules = false;
    let planet = &mut planets.all[key.planet as usize];
    let preset = planet.sectors[key.id as usize].borrow()
        .preset
        .map(|id| &presets.all[id as usize]);
    logic.campaign = Some(CampaignSimulation {
        wave_time_multiplier: planet.campaign_rules.difficulty.wave_time_multiplier(),
        enemy_spawn_multiplier: planet.campaign_rules.difficulty.enemy_spawn_multiplier(),
        allow_launch_loadout: planet.allow_launch_loadout,
        preset_add_starting_items: preset.is_some_and(|preset| preset.add_starting_items),
        legacy_launch_pads: planet.campaign_rules.legacy_launch_pads,
    });
    if !is_map {
        planet.sectors[key.id as usize].borrow().info.borrow_mut().write_to_state(
            &mut logic.state,
            &mut logic.world,
            &mut logic.units,
            planet.allow_waves,
            preset.map(|preset| preset.capture_wave),
        );
        let mut reset_team = None;
        let is_game = logic.state.is_game();
        planet.apply_rules(
            &mut logic.state.rules.borrow_mut(),
            registry,
            &crate::io::json_io::JsonReadContext {
                building: &|position| logic.world.current_build_ref(position),
                marker_textures,
                unit_internal: &|reference| logic.units.resolve_unit_type(reference).internal,
            },
            false,
            is_game,
            |team| reset_team = Some(team),
        );
        if let Some(team) = reset_team {
            let group = logic.units.unit_group.clone();
            group.begin_update();
            while let Some(reference) = group.next_update() {
                let unit = logic.units.resolve_ref(&logic.world, &reference, None);
                if unit.team == team && !unit.is_player() {
                    logic
                        .units
                        .reset_controller_ref(&mut logic.world, &reference, &logic.state.rules.borrow())
                        .map_err(io::Error::other)?;
                }
            }
        }
        let mut sector_borrow = planet.sectors[key.id as usize].borrow_mut();
        let sector = &mut *sector_borrow;
        sector.info.borrow_mut().has_core = true;
        sector.save_info(&planet.unlockable.mappable.name, settings, registry, &logic.world.blocks, &logic.world.items)?;
    }
    Ok(())
}

/// Source: Logic's WorldLoadEvent listener, before Control's client listeners.
pub fn world_loaded(
    logic: &mut Logic,
    planets: &Planets,
    settings: &mut Settings,
) -> io::Result<()> {
    world_loaded_state(&mut logic.state, &planets.all, settings)
}

pub fn world_loaded_state(
    state: &mut crate::game::GameState,
    planets: &[crate::type_::Planet],
    settings: &mut Settings,
) -> io::Result<()> {
    let sector = state.rules.borrow().sector;
    if let Some(key) = sector {
        let planet = &planets[key.planet as usize];
        let rules = &mut *state.rules.borrow_mut();
        rules.core_incinerates = true;
        rules.infinite_resources = false;
        rules.allow_edit_rules = false;
        rules.allow_edit_world_processors = false;
        rules.world_processor_player_link = false;
        let enemy = rules.teams.get_mut(rules.wave_team);
        if planet.enemy_infinite_items {
            enemy.infinite_resources = true;
            enemy.fill_items = true;
        }
        enemy.build_speed_multiplier *= planet.enemy_build_speed_multiplier;
        if planet.enemy_factory_activation_delay > 0.0 && enemy.unit_factory_activation_delay == 0.0
        {
            enemy.unit_factory_activation_delay = planet.enemy_factory_activation_delay;
        }
    }
    settings.manual_save()
}
