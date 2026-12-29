// Source: core/src/mindustry/core/ContentLoader.java
//! The loader publishes references to Rust-owned content before Mod.loadContent,
//! after deferred JSON reads, and after the init pass adds internal units.
mod fields;
use super::{ContentDeclaration, FieldValue, Mods, item_declaration};
use crate::{
    ContentId,
    arc::{graphics::Color, structs::ObjectMap},
    content::{ContentRegistry, Planets, SectorPresets},
    core::World,
    ctype::{ContentKey, ContentType, MappableContent, UnlockableContent},
    entities::{CombatWorld, UnitWorld},
    io::{entity_save::unit_class, save_file_reader::MOD_CONTENT_NAME_MAP},
    modding::{content_parser::CampaignContentOwners, data_patcher::PatchContext},
    type_::{ItemStack, UnitType, UnitTypeClass, Weather},
    world::{
        Block, BlockClass,
        blocks::{defense::runtime::DefenseBlock, distribution::runtime::LogisticsBlock},
        meta::{BlockGroup, BuildVisibility},
    },
};
use std::io;

type Fields = Vec<(&'static str, FieldValue)>;

fn color(c: Color) -> FieldValue {
    FieldValue::Color([c.r, c.g, c.b, c.a])
}

fn mappable(value: &MappableContent) -> ContentDeclaration {
    ContentDeclaration {
        kind: value.content_type as i32,
        id: value.id,
        name: value.name.clone(),
        native_type: Some(
            value
                .content_type
                .content_class()
                .unwrap()
                .java_name()
                .into(),
        ),
        fields: vec![("removed", FieldValue::Bool(value.removed))],
    }
}

pub(super) fn unlockable(value: &UnlockableContent) -> ContentDeclaration {
    use FieldValue::{Bool, Float, Text};
    let mut entry = mappable(value);
    entry.fields.extend([
        ("localizedName", Text(value.localized_name.clone())),
        ("alwaysUnlocked", Bool(value.always_unlocked)),
        ("inlineDescription", Bool(value.inline_description)),
        ("hideDetails", Bool(value.hide_details)),
        ("hideDatabase", Bool(value.hide_database)),
        ("generateIcons", Bool(value.generate_icons)),
        ("allDatabaseTabs", Bool(value.all_database_tabs)),
        ("fullOverride", Text(value.full_override.clone())),
        ("selectionSize", Float(value.selection_size)),
    ]);
    for (key, text) in [
        ("description", &value.description),
        ("details", &value.details),
        ("credit", &value.credit),
        ("databaseCategory", &value.database_category),
        ("databaseTag", &value.database_tag),
    ] {
        entry.fields.push((
            key,
            match text {
                Some(text) => Text(text.clone()),
                None => FieldValue::Null("Ljava/lang/String;"),
            },
        ));
    }
    entry
}

fn link(fields: &mut Fields, key: &'static str, kind: ContentType, id: Option<ContentId>) {
    fields.push((key, FieldValue::Link(kind as i32, id)));
}

fn seq(kind: ContentType, ids: &[ContentId]) -> FieldValue {
    FieldValue::Sequence(kind as i32, ids.to_vec())
}

fn stacks(entries: &[ItemStack]) -> FieldValue {
    FieldValue::Stacks(
        entries
            .iter()
            .map(|item| (item.item, item.amount))
            .collect(),
    )
}

fn group(value: BlockGroup) -> &'static str {
    match value {
        BlockGroup::None => "none",
        BlockGroup::Walls => "walls",
        BlockGroup::Projectors => "projectors",
        BlockGroup::Turrets => "turrets",
        BlockGroup::Transportation => "transportation",
        BlockGroup::Power => "power",
        BlockGroup::Liquids => "liquids",
        BlockGroup::Drills => "drills",
        BlockGroup::Units => "units",
        BlockGroup::Logic => "logic",
        BlockGroup::Payloads => "payloads",
        BlockGroup::Heat => "heat",
    }
}

fn visibility(value: BuildVisibility) -> Option<&'static str> {
    Some(match value {
        BuildVisibility::Hidden => "hidden",
        BuildVisibility::Shown => "shown",
        BuildVisibility::DebugOnly => "debugOnly",
        BuildVisibility::EditorOnly => "editorOnly",
        BuildVisibility::CoreZoneOnly => "coreZoneOnly",
        BuildVisibility::WorldProcessorOnly => "worldProcessorOnly",
        BuildVisibility::SandboxOnly => "sandboxOnly",
        BuildVisibility::CampaignOnly => "campaignOnly",
        BuildVisibility::LegacyLaunchPadOnly => "legacyLaunchPadOnly",
        BuildVisibility::NotLegacyLaunchPadOnly => "notLegacyLaunchPadOnly",
        BuildVisibility::LightingOnly => "lightingOnly",
        BuildVisibility::FogOnly => "fogOnly",
        BuildVisibility::Custom(_) => return None,
    })
}

fn block(world: &World, value: &Block) -> ContentDeclaration {
    use FieldValue::{Bool, Float, Int, Symbol};
    let mut entry = unlockable(value);
    let fields = &mut entry.fields;
    fields::block(value, fields);
    fields.extend([
        ("mapColor", color(value.map_color)),
        ("lightColor", color(value.light_color)),
        ("outlineColor", color(value.outline_color)),
        ("requirements", stacks(&value.requirements)),
        (
            "group",
            Symbol("mindustry.world.meta.BlockGroup", group(value.group)),
        ),
        (
            "category",
            Symbol("mindustry.type.Category", value.category.name()),
        ),
    ]);
    if let Some(key) = visibility(value.build_visibility) {
        fields.push((
            "buildVisibility",
            Symbol("mindustry.world.meta.BuildVisibility", key),
        ));
    }
    if let Some(cost) = &value.research_cost {
        fields.push(("researchCost", stacks(cost)));
    } else {
        fields.push((
            "researchCost",
            FieldValue::Null("[Lmindustry/type/ItemStack;"),
        ));
    }
    link(fields, "itemDrop", ContentType::Item, value.item_drop);
    link(
        fields,
        "lightLiquid",
        ContentType::Liquid,
        value.light_liquid,
    );
    let identity = value.object_id();
    if let Some(definition) = world.defense.blocks.get(&identity)
        && let DefenseBlock::Wall(wall) = &*definition.borrow()
    {
        entry.native_type = BlockClass::Wall.java_name().map(str::to_owned);
        fields.extend([
            ("lightningChance", Float(wall.lightning_chance)),
            ("lightningDamage", Float(wall.lightning_damage)),
            ("lightningLength", Int(wall.lightning_length)),
            ("lightningColor", color(wall.lightning_color)),
            ("chanceDeflect", Float(wall.chance_deflect)),
            ("flashHit", Bool(wall.flash_hit)),
            ("flashColor", color(wall.flash_color)),
            ("autotile", Bool(wall.autotile)),
        ]);
    }
    if let Some(definition) = world.logistics.definitions.get(&identity) {
        match &*definition.borrow() {
            LogisticsBlock::Storage(storage) => {
                entry.native_type = BlockClass::StorageBlock.java_name().map(str::to_owned);
                fields.push(("coreMerge", Bool(storage.core_merge)));
            }
            LogisticsBlock::Conveyor(belt) | LogisticsBlock::ArmoredConveyor(belt) => {
                entry.native_type = BlockClass::Conveyor.java_name().map(str::to_owned);
                fields.extend([
                    ("speed", Float(belt.speed)),
                    ("displayedSpeed", Float(belt.displayed_speed)),
                    ("pushUnits", Bool(belt.push_units)),
                ]);
                for (key, block) in [
                    ("junctionReplacement", &belt.junction_replacement),
                    ("bridgeReplacement", &belt.bridge_replacement),
                ] {
                    link(
                        fields,
                        key,
                        ContentType::Block,
                        block.as_ref().map(|b| b.id()),
                    );
                }
            }
            _ => {}
        }
    }
    entry
}

fn unit(value: &UnitType) -> io::Result<ContentDeclaration> {
    let mut entry = unlockable(value);
    entry.native_type = Some(
        match value.type_class() {
            UnitTypeClass::Unit => "mindustry.type.UnitType",
            UnitTypeClass::Erekir => "mindustry.type.unit.ErekirUnitType",
            UnitTypeClass::Missile => "mindustry.type.unit.MissileUnitType",
            UnitTypeClass::Tank => "mindustry.type.unit.TankUnitType",
            UnitTypeClass::Neoplasm => "mindustry.type.unit.NeoplasmUnitType",
        }
        .to_owned(),
    );
    let fields = &mut entry.fields;
    fields::unit_type(value, fields);
    fields.extend([
        (
            "constructor",
            FieldValue::Constructor(unit_class(value)?.into()),
        ),
        ("mineItems", seq(ContentType::Item, &value.mine_items)),
        ("healColor", color(value.heal_color)),
        ("lightColor", color(value.light_color)),
        ("engineColorInner", color(value.engine_color_inner)),
        ("outlineColor", color(value.outline_color)),
        ("mechLegColor", color(value.mech_leg_color)),
    ]);
    for (key, c) in [
        ("shieldColor", value.shield_color),
        ("engineColor", value.engine_color),
        ("trailColor", value.trail_color),
    ] {
        if let Some(c) = c {
            fields.push((key, color(c)));
        } else {
            fields.push((key, FieldValue::Null("Larc/graphics/Color;")));
        }
    }
    link(fields, "segmentUnit", ContentType::Unit, value.segment_unit);
    link(
        fields,
        "segmentEndUnit",
        ContentType::Unit,
        value.segment_end_unit,
    );
    Ok(entry)
}

fn bullets(combat: &CombatWorld, entries: &mut Vec<ContentDeclaration>) {
    for (id, bullet) in combat.bullet_types.iter().enumerate() {
        let mut fields = Vec::new();
        fields::bullet_type(bullet, &mut fields);
        for (key, kind, value) in [
            ("fragBullet", ContentType::Bullet, bullet.frag_bullet),
            (
                "intervalBullet",
                ContentType::Bullet,
                bullet.interval_bullet,
            ),
            ("lightningType", ContentType::Bullet, bullet.lightning_type),
            ("spawnUnit", ContentType::Unit, bullet.spawn_unit),
            ("despawnUnit", ContentType::Unit, bullet.despawn_unit),
            ("puddleLiquid", ContentType::Liquid, bullet.puddle_liquid),
            ("status", ContentType::Status, Some(bullet.status)),
        ] {
            link(&mut fields, key, kind, value);
        }
        fields.push((
            "spawnBullets",
            seq(ContentType::Bullet, &bullet.spawn_bullets),
        ));
        entries.push(ContentDeclaration {
            kind: ContentType::Bullet as i32,
            id: id as ContentId,
            name: String::new(),
            native_type: Some("mindustry.entities.bullet.BulletType".to_owned()),
            fields,
        });
    }
}

fn planets((planets, presets): (&Planets, &SectorPresets), entries: &mut Vec<ContentDeclaration>) {
    for planet in &planets.all {
        let mut entry = unlockable(planet);
        let fields = &mut entry.fields;
        fields::planet(planet, fields);
        fields.extend([
            ("children", seq(ContentType::Planet, &planet.children)),
            (
                "launchCandidates",
                seq(ContentType::Planet, &planet.launch_candidates),
            ),
        ]);
        link(fields, "parent", ContentType::Planet, planet.parent);
        link(
            fields,
            "statParent",
            ContentType::Planet,
            planet.stat_parent,
        );
        link(
            fields,
            "solarSystem",
            ContentType::Planet,
            Some(planet.solar_system),
        );
        entries.push(entry);
    }
    for preset in &presets.all {
        let mut entry = unlockable(preset);
        fields::sector_preset(preset, &mut entry.fields);
        link(
            &mut entry.fields,
            "planet",
            ContentType::Planet,
            preset.planet,
        );
        entries.push(entry);
    }
}

fn actions(world: &World, entries: &mut Vec<ContentDeclaration>) {
    for command in &world.unit_commands {
        let mut entry = mappable(command);
        fields::unit_command(command, &mut entry.fields);
        entry.fields.push((
            "extraStances",
            seq(ContentType::UnitStance, &command.extra_stances),
        ));
        entries.push(entry);
    }
    for stance in &world.unit_stances.all {
        let mut entry = mappable(stance);
        fields::unit_stance(stance, &mut entry.fields);
        entry.fields.extend([
            (
                "incompatibleCommands",
                seq(ContentType::UnitCommand, &stance.incompatible_commands),
            ),
            (
                "incompatibleStances",
                seq(ContentType::UnitStance, &stance.incompatible_stances),
            ),
        ]);
        if let Some(stance) = stance.as_item() {
            entry.native_type = Some("mindustry.ai.ItemUnitStance".to_owned());
            link(
                &mut entry.fields,
                "item",
                ContentType::Item,
                Some(stance.item),
            );
        }
        entries.push(entry);
    }
}

impl Mods {
    pub(in crate::modding) fn sync_java_content(
        &self,
        world: &World,
        units: Option<&UnitWorld>,
        registry: &ContentRegistry,
        campaign: Option<&CampaignContentOwners<'_>>,
        combat: Option<&CombatWorld>,
    ) -> io::Result<()> {
        let Some(provider) = &self.java.provider else {
            return Ok(());
        };
        publish(
            &provider.0.host,
            world,
            units,
            registry,
            campaign.map(|c| (&*c.planets, &*c.presets)),
            combat,
            &registry.weather_definitions(),
        )
    }
}

impl PatchContext<'_> {
    pub(in crate::modding) fn sync_java_content(&self) -> Result<(), String> {
        let Some(provider) = self
            .registry
            .java_content
            .as_ref()
            .and_then(|view| view.0.upgrade())
        else {
            return Ok(());
        };
        publish(
            &provider.host,
            self.world,
            self.units.as_deref(),
            self.registry,
            Some((&*self.planets, &*self.sector_presets)),
            self.combat.as_deref(),
            self.weather
                .as_deref()
                .map_or(&[], |w| w.definitions.as_slice()),
        )
        .map_err(|error| error.to_string())
    }
}

fn publish(
    host: &mindustry_jvm_host::JavaHost,
    world: &World,
    units: Option<&UnitWorld>,
    registry: &ContentRegistry,
    campaign: Option<(&Planets, &SectorPresets)>,
    combat: Option<&CombatWorld>,
    weather: &[Weather],
) -> io::Result<()> {
    let mut entries = Vec::new();
    entries.extend(world.items.iter().map(item_declaration));
    entries.extend(world.blocks.iter().map(|b| block(world, b)));
    if let Some(combat) = combat {
        bullets(combat, &mut entries);
    }
    for liquid in &world.liquids {
        let mut entry = unlockable(liquid);
        fields::liquid(liquid, &mut entry.fields);
        link(
            &mut entry.fields,
            "effect",
            ContentType::Status,
            Some(liquid.effect),
        );
        entries.push(entry);
    }
    if let Some(units) = units {
        for status in &units.status_effects {
            let mut entry = unlockable(status);
            fields::status_effect(status, &mut entry.fields);
            entries.push(entry);
        }
        for unit_type in units.unit_types.values() {
            entries.push(unit(unit_type)?);
        }
    }
    for weather in weather {
        let mut entry = unlockable(weather);
        fields::weather(weather, &mut entry.fields);
        link(
            &mut entry.fields,
            "status",
            ContentType::Status,
            Some(weather.status),
        );
        entries.push(entry);
    }
    for error in registry.errors() {
        entries.push(ContentDeclaration {
            kind: ContentType::Error as i32,
            id: error.id,
            name: String::new(),
            native_type: Some("mindustry.type.ErrorContent".into()),
            fields: vec![("removed", FieldValue::Bool(error.removed))],
        });
    }
    if let Some(campaign) = campaign {
        planets(campaign, &mut entries);
    }
    for team in registry.team_entries() {
        let mut entry = unlockable(&team);
        entry.fields.push(("team", FieldValue::Team(team.team)));
        entries.push(entry);
    }
    actions(world, &mut entries);
    let mut names = Vec::new();
    for kind in ContentType::ALL {
        if !entries.iter().any(|entry| entry.kind == kind as i32) {
            continue;
        }
        let mut order = ObjectMap::new();
        for (id, name) in registry.names(kind).iter().enumerate() {
            order.put(name.clone(), id as ContentId);
        }
        for (name, id) in &order {
            let key = ContentKey {
                content_type: kind,
                id: *id.unwrap(),
            };
            names.push((kind as i32, key.id, registry.by_name(name) == Some(key)));
        }
    }
    let last = registry
        .last_added()
        .map(|key| (key.content_type as i32, key.id));
    let mut counts = ContentType::ALL.map(|kind| registry.count(kind));
    if let Some(combat) = combat {
        counts[ContentType::Bullet as usize] = combat.bullet_types.len();
    }
    host.bind_content_catalog(&entries, counts, &names, last, MOD_CONTENT_NAME_MAP)
}
