// Source: core/src/mindustry/content/TechTree.java
// Source: core/src/mindustry/content/ErekirTechTree.java
// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/type/Planet.java
// Source: core/src/mindustry/type/UnitType.java
// Source: core/src/mindustry/world/Block.java (postInit)
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java (postInit)
// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/net/NetworkIO.java
// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/game/SectorInfo.java
use super::{
    ContentRegistry, ErekirTechTree, Planets, SectorPresets, SerpuloTechTree, TechTree,
    TechTreeContext, tech_tree::TechNodeSaveContext,
};
use crate::{
    ContentId,
    arc::settings::{SettingValue, Settings},
    core::{Logic, World},
    ctype::{ContentKey, ContentRef, ContentType, ContentValue, UnlockableContent},
    entities::UnitWorld,
    type_::{
        ItemStack, Planet, SectorPreset, TeamEntry, UnitProductionRecipe, UnitRequirementSource,
        UnitType, Weather,
    },
    ui::Bundle,
    world::blocks::{
        defense::turrets::TurretDefinition, distribution::runtime::LogisticsBlock, units::content,
    },
};
use std::{collections::HashSet, io, sync::Arc};

/// Team lore lives in the mutable content registry, not in the world or campaign tables.
pub enum UnlockableRef<'a> {
    Direct(&'a UnlockableContent),
    Team(std::cell::Ref<'a, TeamEntry>),
}
impl std::ops::Deref for UnlockableRef<'_> {
    type Target = UnlockableContent;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Direct(content) => content,
            Self::Team(entry) => &entry.unlockable,
        }
    }
}

/// A technology-tree mutation writes to the same definition read by the UI.
pub enum UnlockableMut<'a> {
    Direct(&'a mut UnlockableContent),
    Team(std::cell::RefMut<'a, TeamEntry>),
}
impl std::ops::Deref for UnlockableMut<'_> {
    type Target = UnlockableContent;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Direct(content) => content,
            Self::Team(entry) => &entry.unlockable,
        }
    }
}
impl std::ops::DerefMut for UnlockableMut<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match self {
            Self::Direct(content) => content,
            Self::Team(entry) => &mut entry.unlockable,
        }
    }
}

/// Borrowed access to the content objects owned by the running application.
/// Mutable unit-content access is used during content initialization, before units retain their types.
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
        unlockable_content_name(
            self.world,
            self.units,
            self.weathers,
            self.planets,
            self.presets,
            content,
        )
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
/// `unlockable_content_value` so a reused Block ordinal cannot change the receiver.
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

pub(crate) fn unlockable_content_slices<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [Weather],
    planets: &'a [Planet],
    presets: &'a [SectorPreset],
    key: ContentKey,
) -> &'a UnlockableContent {
    match key.content_type {
        ContentType::Block => &world.blocks[key.id as usize].content,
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

/// Resolves a retained content value without rebinding its Block identity.
pub fn unlockable_content_value<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [Weather],
    planets: &'a Planets,
    presets: &'a SectorPresets,
    content: &ContentValue,
) -> UnlockableRef<'a> {
    let key = content.key();
    if key.content_type == ContentType::Team {
        return UnlockableRef::Team(world.processors.registry.team_entry_ref(key.id));
    }
    UnlockableRef::Direct(unlockable_content_value_slices(
        world, units, weathers, &planets.all, &presets.all, content,
    ))
}

/// Team names live in the registry independent of a temporary entry borrow.
/// A retained block instead owns its name even after its ordinal has been reused.
pub fn unlockable_content_name<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [Weather],
    planets: &'a [Planet],
    presets: &'a [SectorPreset],
    content: &ContentValue,
) -> &'a str {
    let key = content.key();
    if key.content_type == ContentType::Team {
        return world.processors.registry.name(ContentType::Team, key.id).unwrap();
    }
    &unlockable_content_value_slices(world, units, weathers, planets, presets, content).name
}

fn unlockable_content_value_slices<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [Weather],
    planets: &'a [Planet],
    presets: &'a [SectorPreset],
    content: &ContentValue,
) -> &'a UnlockableContent {
    match content {
        ContentValue::Block(reference) => &world.resolve_block(reference).content,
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
    unlocked_with_tech_node_registry(logic, planets, presets, &logic.world.processors.registry, key)
}

/// NetworkIO's writer supplies its active registry even while the world is being loaded.
pub fn unlocked_with_tech_node_registry(
    logic: &Logic,
    planets: &Planets,
    presets: &SectorPresets,
    registry: &ContentRegistry,
    key: ContentKey,
) -> bool {
    match key.content_type {
        ContentType::Team => {
            let entry = registry.team_entry_ref(key.id);
            entry.unlocked_rules(logic.network_client, &logic.state.rules.researched)
                && entry.tech_node.is_some()
        }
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
            content.unlocked_rules(logic.network_client, &logic.state.rules.researched)
                && content.tech_node.is_some()
        }
    }
}

impl UnitRequirementSource for RuntimeUnitRequirements<'_> {
    fn unit_type(&self, unit: ContentId) -> &UnitType {
        self.units.unit_type(unit)
    }
    fn block_requirements(&self, block: &ContentRef) -> &[ItemStack] {
        &self.world.resolve_block(block).requirements
    }
    fn item_count(&self) -> usize {
        self.world.items.len()
    }
    fn item_cost(&self, item: ContentId) -> f32 {
        self.world.items[item as usize].cost
    }
    fn production_recipe(&self, unit: ContentId) -> Option<UnitProductionRecipe> {
        content::production_recipe(&self.world.blocks, &self.world.payloads.definitions, unit)
    }
    fn reconstructor_dependencies(&self, unit: ContentId) -> Vec<ContentRef> {
        content::reconstructor_dependencies(
            &self.world.blocks,
            &self.world.payloads.definitions,
            unit,
        )
    }
}

impl UnitRequirementSource for RuntimeTechContext<'_> {
    fn unit_type(&self, unit: ContentId) -> &UnitType {
        self.units.unit_type(unit)
    }
    fn block_requirements(&self, block: &ContentRef) -> &[ItemStack] {
        &self.world.resolve_block(block).requirements
    }
    fn item_count(&self) -> usize {
        self.world.items.len()
    }
    fn item_cost(&self, item: ContentId) -> f32 {
        self.world.items[item as usize].cost
    }
    fn production_recipe(&self, unit: ContentId) -> Option<UnitProductionRecipe> {
        content::production_recipe(&self.world.blocks, &self.world.payloads.definitions, unit)
    }
    fn reconstructor_dependencies(&self, unit: ContentId) -> Vec<ContentRef> {
        content::reconstructor_dependencies(
            &self.world.blocks,
            &self.world.payloads.definitions,
            unit,
        )
    }
}

impl TechTreeContext for RuntimeTechContext<'_> {
    fn bind_content(&self, key: ContentKey) -> ContentValue {
        if key.content_type == ContentType::Block {
            ContentValue::Block(self.world.block_ref(key.id))
        } else {
            ContentValue::Other(key)
        }
    }
    fn content_name(&self, content: &ContentValue) -> &str {
        unlockable_content_name(
            self.world,
            self.units,
            self.weathers,
            &self.planets.all,
            &self.presets.all,
            content,
        )
    }
    fn content(&self, content: &ContentValue) -> UnlockableRef<'_> {
        unlockable_content_value(
            self.world,
            self.units,
            self.weathers,
            self.planets,
            self.presets,
            content,
        )
    }
    fn content_mut(&mut self, content: &ContentValue) -> UnlockableMut<'_> {
        let key = match content {
            ContentValue::Block(reference) => {
                return UnlockableMut::Direct(&mut self.world.resolve_block_mut(reference).content);
            }
            ContentValue::Other(key) => key,
        };
        UnlockableMut::Direct(match key.content_type {
            ContentType::Team => {
                return UnlockableMut::Team(self.world.processors.registry.team_entry_mut(key.id));
            }
            ContentType::Item => &mut self.world.items[key.id as usize].unlockable,
            ContentType::Liquid => &mut self.world.liquids[key.id as usize].unlockable,
            ContentType::Unit => {
                &mut Arc::get_mut(self.units.unit_types.get_mut(&key.id).unwrap())
                    .unwrap()
                    .unlockable
            }
            ContentType::Status => &mut self.units.status_effects[key.id as usize].unlockable,
            ContentType::Weather => &mut self.weathers[key.id as usize].unlockable,
            ContentType::Planet => &mut self.planets.all[key.id as usize].unlockable,
            ContentType::Sector => &mut self.presets.all[key.id as usize].unlockable,
            kind => panic!("{kind} is not technology-tree content"),
        })
    }
    fn research_requirements(&mut self, content: &ContentValue) -> Vec<ItemStack> {
        let key = match content {
            ContentValue::Block(reference) => {
                return self.world.resolve_block(reference).research_requirements();
            }
            ContentValue::Other(key) => key,
        };
        match key.content_type {
            ContentType::Unit => self
                .units
                .unit_type(key.id)
                .research_requirements(self)
                .to_vec(),
            ContentType::Item
            | ContentType::Liquid
            | ContentType::Planet
            | ContentType::Sector
            | ContentType::Status
            | ContentType::Team
            | ContentType::Weather => Vec::new(),
            kind => panic!("{kind} is not technology-tree content"),
        }
    }
    fn dependencies(&mut self, content: &ContentValue) -> Vec<ContentValue> {
        let key = match content {
            ContentValue::Block(reference) => {
                let mut result = Vec::new();
                self.world
                    .resolve_block(reference)
                    .get_dependencies(|dependency| result.push(ContentValue::Other(dependency)));
                return result;
            }
            ContentValue::Other(key) => key,
        };
        match key.content_type {
            ContentType::Unit => self.units.unit_type(key.id).get_dependencies(self),
            ContentType::Item
            | ContentType::Liquid
            | ContentType::Planet
            | ContentType::Sector
            | ContentType::Status
            | ContentType::Team
            | ContentType::Weather => Vec::new(),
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
fn rebalance(logic: &mut Logic, serpulo_items: &[ContentId]) {
    let mut balanced = HashSet::new();
    for unit in logic.units.unit_types.values() {
        if unit.type_class().is_erekir() {
            balanced.extend(unit.weapons.iter().map(|weapon| weapon.bullet));
        }
    }
    for block in logic.world.blocks.active() {
        let Some(definition) = logic.world.defense.turrets.blocks.get(&block.object_id()) else {
            continue;
        };
        if block
            .requirements
            .iter()
            .any(|stack| !serpulo_items.contains(&stack.item))
        {
            match &*definition.borrow() {
                TurretDefinition::Item(turret) => {
                    balanced.extend(turret.ammo_types.iter().map(|&(_, bullet)| bullet));
                }
                TurretDefinition::ContinuousLiquid(turret) => {
                    balanced.extend(turret.ammo_types.iter().map(|&(_, bullet)| bullet));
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

/// Runs after unit/factory/turret registration and before any live unit retains an Arc<UnitType>.
pub fn initialize(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut Planets,
    presets: &mut SectorPresets,
    settings: &mut Settings,
    bundle: Option<&Bundle>,
    serpulo_items: &[ContentId],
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
    serpulo_items: &[ContentId],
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
    for item in &mut logic.world.items {
        load_services(&mut item.unlockable);
    }
    logic.world.refresh_ore_names(bundle);
    for liquid in &mut logic.world.liquids {
        load_services(&mut liquid.unlockable);
    }
    for status in &mut logic.units.status_effects {
        load_services(&mut status.unlockable);
    }
    for unit in logic.units.unit_types.values_mut() {
        load_services(&mut Arc::get_mut(unit).unwrap().unlockable);
    }
    for weather in &mut logic.weather.definitions {
        load_services(&mut weather.unlockable);
    }
    for planet in &mut planets.all {
        load_services(&mut planet.unlockable);
    }
    for preset in &mut presets.all {
        load_services(&mut preset.unlockable);
    }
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

/// Block.postInit infers planet tabs from requirements before UnlockableContent.postInit.
pub(crate) fn assign_block_planets(
    block: &mut crate::world::Block,
    items: &[crate::type_::Item],
    planets: &Planets,
) {
    if !block.requirements.is_empty() && block.shown_planets.is_empty() {
        for planet in &planets.all {
            if planet.is_landable()
                && block.requirements.iter().all(|stack| {
                    items[stack.item as usize].is_on_planet(Some(planet.id), Planets::SUN)
                })
            {
                block.shown_planets.insert(planet.id);
            }
        }
    }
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
    // OreBlock.init takes its name from the final item, including mod overrides.
    logic.world.refresh_ore_names(bundle);
    logic.combat.initialize_definitions(|id| {
        let unit = logic.units.unit_type(id);
        unit.lifetime * unit.speed
    });
    let unit_ids: Vec<_> = logic.units.unit_types.keys().copied().collect();
    for id in unit_ids {
        let unit = Arc::get_mut(logic.units.unit_types.get_mut(&id).unwrap()).unwrap();
        unit.init_tread_effect(&mut logic.effects);
        unit.init_gameplay(&mut logic.combat);
        logic.units.estimate_dps(id, &logic.combat.bullet_types);
    }
    presets
        .init(&mut planets.all)
        .map_err(io::Error::other)?;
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
            let (id, assigned, auto) = (planet.id, planet.tech_tree, planet.auto_assign_planet);
            let root = tree.initialize_planet(id, assigned, auto, &mut context);
            let planet = &mut context.planets.all[index];
            planet.tech_tree = root;
            planet.initialize_sector_progression(
                context.settings,
                registry,
                &logic.state,
                &context.presets.all,
            )?;
        }
    }
    // ContentLoader's postInit pass follows every content.init, in ContentType order.
    for item in &mut logic.world.items {
        item.unlockable.post_init();
    }
    let items = &logic.world.items;
    logic.world.blocks.for_each_active_mut(|block| {
        assign_block_planets(block, items, planets);
        if block.database_tag.as_deref().is_none_or(str::is_empty) {
            block.database_tag = Some(block.category.name().to_owned());
        }
        block.content.post_init();
        if let Some(LogisticsBlock::Core(core)) =
            logic.world.logistics.definition(&block.reference()).as_deref()
        {
            core.post_init(block, &mut logic.units);
        }
    });
    for liquid in &mut logic.world.liquids {
        liquid.unlockable.post_init();
    }
    for status in &mut logic.units.status_effects {
        status.unlockable.post_init();
    }
    for unit in logic.units.unit_types.values_mut() {
        Arc::get_mut(unit).unwrap().post_init();
    }
    for weather in &mut logic.weather.definitions {
        weather.unlockable.post_init();
    }
    for preset in &mut presets.all {
        preset.unlockable.post_init();
    }
    for planet in &mut planets.all {
        planet.unlockable.post_init();
    }
    for id in 0..registry.count(ContentType::Team) {
        registry
            .with_team_entry_mut(id as ContentId, |entry| entry.unlockable.post_init())
            .unwrap();
    }
    Ok(())
}

/// SaveVersion.writeMeta saves every live TechTree node before writing the metadata tags.
pub fn flush_tech_nodes<C: TechNodeSaveContext + ?Sized>(tree: &TechTree, context: &mut C) {
    for &id in &tree.all {
        tree.get(id).save(context);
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
    let key = logic.state.rules.sector.unwrap();
    let planet = &mut planets[key.planet as usize];
    let sector = &mut planet.sectors[key.id as usize];
    let preset_name = sector.preset.map(|id| presets[id as usize].name.as_str());
    let launch_pad_efficiencies = logic
        .world
        .block_indexer
        .flagged(logic.state.rules.default_team, crate::world::meta::BlockFlag::LaunchPad)
        .iter()
        .map(|reference| logic.world.resolve_building_ref(&logic.units, reference, None).efficiency);
    sector.info.prepare(
        &logic.state,
        &logic.world,
        &logic.units,
        preset_name,
        logic.spawner.count_spawns(),
        launch_pad_efficiencies,
    );
    sector.save_info(
        &planet.unlockable.mappable.name,
        settings,
        registry,
        &logic.world.blocks,
    )
}

/// Source: Logic's SaveLoadEvent listener.
pub fn restore_campaign(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut Planets,
    presets: &SectorPresets,
    settings: &mut Settings,
    is_map: bool,
) -> io::Result<()> {
    let Some(key) = logic.state.rules.sector else {
        return Ok(());
    };
    logic.state.rules.core_incinerates = true;
    logic.state.rules.can_game_over = true;
    logic.state.rules.allow_edit_rules = false;
    let planet = &mut planets.all[key.planet as usize];
    let preset = planet.sectors[key.id as usize]
        .preset
        .map(|id| &presets.all[id as usize]);
    if !is_map {
        planet.sectors[key.id as usize].info.write_to_state(
            &mut logic.state,
            &mut logic.world,
            &mut logic.units,
            planet.allow_waves,
            preset.map(|preset| preset.capture_wave),
        );
        let mut reset_team = None;
        let is_game = logic.state.is_game();
        planet
            .apply_rules_with_registry(
                &mut logic.state.rules,
                false,
                is_game,
                registry,
                |team| reset_team = Some(team),
            )
            .map_err(io::Error::other)?;
        if let Some(team) = reset_team {
            let group = logic.units.unit_group.clone();
            group.begin_update();
            while let Some(reference) = group.next_update() {
                let unit = logic.units.resolve_ref(&logic.world, &reference, None);
                if unit.team == team && !unit.is_player() {
                    logic
                        .units
                        .reset_controller_ref(&mut logic.world, &reference, &logic.state.rules)
                        .map_err(io::Error::other)?;
                }
            }
        }
        let sector = &mut planet.sectors[key.id as usize];
        sector.info.has_core = true;
        sector.save_info(
            &planet.unlockable.mappable.name,
            settings,
            registry,
            &logic.world.blocks,
        )?;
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
    if let Some(key) = state.rules.sector {
        let planet = &planets[key.planet as usize];
        let rules = &mut state.rules;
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
