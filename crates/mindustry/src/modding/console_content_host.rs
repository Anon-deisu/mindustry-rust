// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/ctype/UnlockableContent.java
// Source: core/src/mindustry/content/TechTree.java
// Source: core/src/mindustry/type/Planet.java
// Sources: world/Block.java, type/Category.java, world/meta/{BlockGroup,BuildVisibility}.java
//! Script content receivers retain canonical ContentValue/TechNodeRef identities.
use super::{
    console_host::{CanonicalRuntime, HostObject, argument, boolean, error, missing, nullable, number, object, string},
    console_sector_children::{PlanetList, SectorChildObject},
    script_host::{HostError, HostValue},
};
use crate::{
    ContentId,
    content::runtime_context::{RuntimeUnitRequirements, unlockable_content_value_slices},
    ctype::{ContentKey, ContentRef, ContentType, ContentValue, UnlockableContent},
    type_::{Category, ItemStackRef, ItemStackArrayRef},
    world::{Block, meta::{BlockGroup, BuildVisibility, VisibilityContext}},
};

// Lazy roots follow scripts_bootstrap.js. There is no runtime during realm creation.
pub(super) const BLOCK_IMPORTS: &str = r#"
(() => {
    const world = Packages.mindustry.world ??= Object.create(null);
    const meta = world.meta ??= Object.create(null);
    for (const [name, pkg] of [["Category", Packages.mindustry.type], ["BlockGroup", meta], ["BuildVisibility", meta]]) {
        const property = {enumerable: true, get: () => globalThis.__hostRoot(name)};
        Object.defineProperty(pkg, name, property);
        Object.defineProperty(globalThis, name, property);
    }
})();
"#;

#[derive(Clone, Copy, Debug)]
pub enum BlockMeta {
    CategoryClass,
    Category(Category),
    Categories,
    GroupClass,
    Group(BlockGroup),
    VisibilityClass,
    Visibility(BuildVisibility),
}

macro_rules! meta_constants {
    ($ty:ident, $names:ident, $values:ident, $($name:literal => $variant:ident,)+) => {
        const $names: &[&str] = &[$($name,)+];
        static $values: &[$ty] = &[$($ty::$variant,)+];
    };
}
meta_constants!(BlockGroup, GROUP_NAMES, GROUP_VALUES,
    "none" => None, "walls" => Walls, "projectors" => Projectors, "turrets" => Turrets,
    "transportation" => Transportation, "power" => Power, "liquids" => Liquids, "drills" => Drills,
    "units" => Units, "logic" => Logic, "payloads" => Payloads, "heat" => Heat,
);
meta_constants!(BuildVisibility, VISIBILITY_NAMES, VISIBILITY_VALUES,
    "hidden" => Hidden, "shown" => Shown, "debugOnly" => DebugOnly, "editorOnly" => EditorOnly,
    "coreZoneOnly" => CoreZoneOnly, "worldProcessorOnly" => WorldProcessorOnly,
    "sandboxOnly" => SandboxOnly, "campaignOnly" => CampaignOnly,
    "legacyLaunchPadOnly" => LegacyLaunchPadOnly, "notLegacyLaunchPadOnly" => NotLegacyLaunchPadOnly,
    "lightingOnly" => LightingOnly, "fogOnly" => FogOnly,
);

impl BlockMeta {
    fn wrap(self) -> HostValue { object(HostObject::BlockMeta(self)) }

    pub(super) fn class_name(self) -> &'static str {
        match self {
            Self::CategoryClass | Self::Category(_) => "mindustry.type.Category",
            Self::Categories => "mindustry.type.Category[]",
            Self::GroupClass | Self::Group(_) => "mindustry.world.meta.BlockGroup",
            Self::VisibilityClass | Self::Visibility(_) => "mindustry.world.meta.BuildVisibility",
        }
    }

    pub(super) fn fields(self) -> &'static [&'static str] {
        match self {
            Self::CategoryClass => &[
                "turret", "production", "distribution", "liquid", "power", "defense",
                "crafting", "units", "effect", "logic", "all",
            ],
            Self::Categories => &["length"],
            Self::GroupClass => GROUP_NAMES,
            Self::Group(_) => &["anyReplace"],
            Self::VisibilityClass => VISIBILITY_NAMES,
            _ => &[],
        }
    }

    pub(super) fn methods(self) -> &'static [&'static str] {
        match self {
            Self::CategoryClass | Self::GroupClass => &["values", "valueOf"],
            Self::Categories => &["get", "__references"],
            Self::Category(_) => &["name", "ordinal", "prev", "next", "equals"],
            Self::Group(_) => &["name", "ordinal", "equals"],
            Self::Visibility(_) => &["visible"],
            Self::VisibilityClass => &[],
        }
    }

    pub(super) fn display_string(self) -> String {
        match self {
            Self::Category(v) => v.name().into(),
            Self::Group(v) => GROUP_NAMES[v as usize].into(),
            Self::Categories => format!("[Lmindustry.type.Category;@{:x}", Category::ALL.as_ptr() as usize as u32),
            Self::Visibility(v) => {
                let id = match v {
                    BuildVisibility::Custom(f) => f as usize,
                    _ => VISIBILITY_VALUES.iter()
                        .find(|other| std::mem::discriminant(*other) == std::mem::discriminant(&v))
                        .unwrap() as *const BuildVisibility as usize,
                };
                format!("{}@{:x}", self.class_name(), id as u32)
            }
            _ => format!("class {}", self.class_name()),
        }
    }

    fn enum_value(self, name: &str) -> Option<Self> {
        match self {
            Self::CategoryClass => Category::ALL.into_iter().find(|v| v.name() == name).map(Self::Category),
            Self::GroupClass => GROUP_VALUES.iter().find(|&&v| GROUP_NAMES[v as usize] == name)
                .copied().map(Self::Group),
            _ => None,
        }
    }

    fn get(self, name: &str) -> Result<HostValue, HostError> {
        let absent = || missing(&HostObject::BlockMeta(self), name);
        Ok(match (self, name) {
            (Self::CategoryClass, "all") => Self::Categories.wrap(),
            (Self::CategoryClass | Self::GroupClass, _) => self.enum_value(name).ok_or_else(absent)?.wrap(),
            (Self::Categories, "length") => HostValue::Number(Category::ALL.len() as f64),
            (Self::Group(group), "anyReplace") => HostValue::Bool(group.any_replace()),
            (Self::VisibilityClass, _) => Self::Visibility(VISIBILITY_VALUES[VISIBILITY_NAMES.iter()
                .position(|&field| field == name).ok_or_else(absent)?]).wrap(),
            _ => return Err(absent()),
        })
    }

    fn call(self, runtime: &CanonicalRuntime<'_>, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Number, Object};
        Ok(match (self, name, args) {
            (Self::CategoryClass, "values", []) | (Self::Categories, "__references", []) =>
                HostValue::Array(Category::ALL.into_iter().map(|v| Self::Category(v).wrap()).collect()),
            (Self::GroupClass, "values", []) =>
                HostValue::Array(GROUP_VALUES.iter().map(|&v| Self::Group(v).wrap()).collect()),
            (Self::CategoryClass | Self::GroupClass, "valueOf", [value]) => {
                let field = string(value)?;
                self.enum_value(field).ok_or_else(|| error(format!("No enum constant {}.{field}", self.class_name())))?.wrap()
            }
            (Self::Categories, "get", [index]) => {
                let index = number(index)? as i32;
                let category = Category::ALL.get(index as usize).copied()
                    .ok_or_else(|| error(format!("ArrayIndexOutOfBoundsException: {index}")))?;
                Self::Category(category).wrap()
            }
            (Self::Category(v), "name", []) => text(v.name()),
            (Self::Category(v), "ordinal", []) => Number(v as u8 as f64),
            (Self::Category(v), "prev", []) => Self::Category(v.prev()).wrap(),
            (Self::Category(v), "next", []) => Self::Category(v.next()).wrap(),
            (Self::Category(v), "equals", [other]) =>
                Bool(matches!(other, Object(HostObject::BlockMeta(Self::Category(rhs))) if v == *rhs)),
            (Self::Group(v), "name", []) => text(GROUP_NAMES[v as usize]),
            (Self::Group(v), "ordinal", []) => Number(v as u8 as f64),
            (Self::Group(v), "equals", [other]) =>
                Bool(matches!(other, Object(HostObject::BlockMeta(Self::Group(rhs))) if v == *rhs)),
            (Self::Visibility(v), "visible", []) => {
                let (context, unlocked) = runtime.block_visibility();
                Bool(v.visible(Some(&context), unlocked))
            }
            _ => return Err(missing(&HostObject::BlockMeta(self), name)),
        })
    }
}

// Boa installs descriptors once per receiver, including the inherited Java API.
macro_rules! unlockable_fields {
    ($($extra:literal),* $(,)?) => {
        &[
            "id", "name", "localizedName", "description", "details", "alwaysUnlocked", "techNode", "techNodes",
            "credit", "inlineDescription", "hideDetails", "hideDatabase", "generateIcons", "selectionSize",
            "uiIcon", "fullIcon", "fullOverride", "allDatabaseTabs", "databaseCategory", "databaseTag",
            "shownPlanets", "databaseTabs",
            $($extra,)*
        ]
    };
}
macro_rules! unlockable_methods {
    ($($extra:literal),* $(,)?) => {
        &[
            "getContentType", "unlocked", "unlockedNow", "unlockedHost", "unlockedNowHost", "locked",
            "isHidden", "isOnPlanet", "displayDescription", "getLogicId", "hasErrored", "isVanilla",
            "isModded", "isPatchContent", "researchRequirements", "logicVisible", "showUnlock", "isBanned",
            $($extra,)*
        ]
    };
}
pub(super) use {unlockable_fields, unlockable_methods};

pub(super) const UNLOCKABLE_FIELDS: &[&str] = unlockable_fields!();
pub(super) const UNLOCKABLE_METHODS: &[&str] = unlockable_methods!();
pub(super) const UNIT_FIELDS: &[&str] = unlockable_fields!(
    "hidden", "health", "speed", "hitSize", "targetPriority", "itemCapacity", "buildSpeed", "buildRange",
    "researchCostMultiplier",
);
pub(super) const UNIT_METHODS: &[&str] = unlockable_methods!(
    "getRequirements", "getFirstRequirements", "getTotalRequirements", "getBuildTime",
);
pub(super) const WEATHER_FIELDS: &[&str] = unlockable_fields!("hidden");
pub(super) const STATUS_FIELDS: &[&str] = unlockable_fields!(
    "damageMultiplier", "healthMultiplier", "speedMultiplier", "reloadMultiplier",
    "buildSpeedMultiplier", "dragMultiplier", "transitionDamage", "disarm", "damage",
    "intervalDamageTime", "intervalDamage", "intervalDamagePierce", "effectChance",
    "parentizeEffect", "permanent", "reactive", "dynamic", "show", "color", "applyExtend",
    "applyColor", "parentizeApplyEffect", "outline",
);
pub(super) const STATUS_METHODS: &[&str] = unlockable_methods!("reactsWith");
pub(super) const PRESET_FIELDS: &[&str] = unlockable_fields!("requireUnlock", "showHidden");

// Each entry supplies both the discoverable Java field and its live Rust getter.
macro_rules! block_properties {
    ($($name:literal => $kind:ident($field:ident),)+) => {
        pub(super) const BLOCK_FIELDS: &[&str] = unlockable_fields!(
            "configureSound", "itemDrop", "forceTeam", "requirements", "researchCost",
            "category", "group", "buildVisibility", "mapColor", "outlineColor", "lightColor",
            $($name,)+
        );

        fn block_property(block: &Block, name: &str) -> Option<HostValue> {
            match name {
                $($name => Some(HostValue::$kind(block.$field.into())),)+
                _ => None,
            }
        }
    };
}

block_properties! {
    "hasItems" => Bool(has_items),
    "hasLiquids" => Bool(has_liquids),
    "hasPower" => Bool(has_power),
    "outputsLiquid" => Bool(outputs_liquid),
    "consumesPower" => Bool(consumes_power),
    "outputsPower" => Bool(outputs_power),
    "connectedPower" => Bool(connected_power),
    "conductivePower" => Bool(conductive_power),
    "outputsPayload" => Bool(outputs_payload),
    "acceptsUnitPayloads" => Bool(accepts_unit_payloads),
    "acceptsPayload" => Bool(accepts_payload),
    "acceptsItems" => Bool(accepts_items),
    "alwaysAllowDeposit" => Bool(always_allow_deposit),
    "allowedInPayloads" => Bool(allowed_in_payloads),
    "depositCooldown" => Number(deposit_cooldown),
    "separateItemCapacity" => Bool(separate_item_capacity),
    "itemCapacity" => Number(item_capacity),
    "liquidCapacity" => Number(liquid_capacity),
    "liquidPressure" => Number(liquid_pressure),
    "outputFacing" => Bool(output_facing),
    "noSideBlend" => Bool(no_side_blend),
    "displayFlow" => Bool(display_flow),
    "inEditor" => Bool(in_editor),
    "editorConfigurable" => Bool(editor_configurable),
    "saveConfig" => Bool(save_config),
    "copyConfig" => Bool(copy_config),
    "clearOnDoubleTap" => Bool(clear_on_double_tap),
    "update" => Bool(update),
    "destructible" => Bool(destructible),
    "unloadable" => Bool(unloadable),
    "isDuct" => Bool(is_duct),
    "allowResupply" => Bool(allow_resupply),
    "solid" => Bool(solid),
    "solidifes" => Bool(solidifes),
    "teamPassable" => Bool(team_passable),
    "underBullets" => Bool(under_bullets),
    "rotate" => Bool(rotate),
    "rotateDraw" => Bool(rotate_draw),
    "rotateDrawEditor" => Bool(rotate_draw_editor),
    "visualRotationOffset" => Number(visual_rotation_offset),
    "lockRotation" => Bool(lock_rotation),
    "ignoreLineRotation" => Bool(ignore_line_rotation),
    "invertFlip" => Bool(invert_flip),
    "variants" => Number(variants),
    "drawArrow" => Bool(draw_arrow),
    "drawTeamOverlay" => Bool(draw_team_overlay),
    "saveData" => Bool(save_data),
    "breakable" => Bool(breakable),
    "unitMoveBreakable" => Bool(unit_move_breakable),
    "rebuildable" => Bool(rebuildable),
    "privileged" => Bool(privileged),
    "requiresWater" => Bool(requires_water),
    "placeableLiquid" => Bool(placeable_liquid),
    "placeablePlayer" => Bool(placeable_player),
    "placeableOn" => Bool(placeable_on),
    "insulated" => Bool(insulated),
    "squareSprite" => Bool(square_sprite),
    "absorbLasers" => Bool(absorb_lasers),
    "enableDrawStatus" => Bool(enable_draw_status),
    "drawDisabled" => Bool(draw_disabled),
    "autoResetEnabled" => Bool(auto_reset_enabled),
    "noUpdateDisabled" => Bool(no_update_disabled),
    "updateInUnits" => Bool(update_in_units),
    "alwaysUpdateInUnits" => Bool(always_update_in_units),
    "canPickup" => Bool(can_pickup),
    "deconstructDropAllLiquid" => Bool(deconstruct_drop_all_liquid),
    "useColor" => Bool(use_color),
    "playerUnmineable" => Bool(player_unmineable),
    "scaledHealth" => Number(scaled_health),
    "health" => Number(health),
    "armor" => Number(armor),
    "baseExplosiveness" => Number(base_explosiveness),
    "explosivenessScale" => Number(explosiveness_scale),
    "flammabilityScale" => Number(flammability_scale),
    "baseShake" => Number(base_shake),
    "destroyBulletSameTeam" => Bool(destroy_bullet_same_team),
    "drawCracks" => Bool(draw_cracks),
    "createRubble" => Bool(create_rubble),
    "floating" => Bool(floating),
    "size" => Number(size),
    "offset" => Number(offset),
    "sizeOffset" => Number(size_offset),
    "clipSize" => Number(clip_size),
    "lightClipSize" => Number(light_clip_size),
    "placeOverlapRange" => Number(place_overlap_range),
    "crushDamageMultiplier" => Number(crush_damage_multiplier),
    "crushFragile" => Bool(crush_fragile),
    "timers" => Number(timers),
    "drawDynamic" => Bool(draw_dynamic),
    "drawCached" => Bool(draw_cached),
    "fillsTile" => Bool(fills_tile),
    "forceDark" => Bool(force_dark),
    "alwaysReplace" => Bool(always_replace),
    "replaceable" => Bool(replaceable),
    "priority" => Number(priority),
    "unitCapModifier" => Number(unit_cap_modifier),
    "configurable" => Bool(configurable),
    "ignoreResizeConfig" => Bool(ignore_resize_config),
    "commandable" => Bool(commandable),
    "allowConfigInventory" => Bool(allow_config_inventory),
    "diagonalConfigInventory" => Bool(diagonal_config_inventory),
    "selectionRows" => Number(selection_rows),
    "selectionColumns" => Number(selection_columns),
    "logicConfigurable" => Bool(logic_configurable),
    "delayLandingConfig" => Bool(delay_landing_config),
    "consumesTap" => Bool(consumes_tap),
    "drawLiquidLight" => Bool(draw_liquid_light),
    "envRequired" => Number(env_required),
    "envEnabled" => Number(env_enabled),
    "envDisabled" => Number(env_disabled),
    "sync" => Bool(sync),
    "conveyorPlacement" => Bool(conveyor_placement),
    "allowDiagonal" => Bool(allow_diagonal),
    "swapDiagonalPlacement" => Bool(swap_diagonal_placement),
    "allowRectanglePlacement" => Bool(allow_rectangle_placement),
    "schematicPriority" => Number(schematic_priority),
    "hasColor" => Bool(has_color),
    "targetable" => Bool(targetable),
    "attacks" => Bool(attacks),
    "suppressable" => Bool(suppressable),
    "canOverdrive" => Bool(can_overdrive),
    "outlineIcon" => Bool(outline_icon),
    "outlineRadius" => Number(outline_radius),
    "outlinedIcon" => Number(outlined_icon),
    "hasShadow" => Bool(has_shadow),
    "customShadow" => Bool(custom_shadow),
    "placePitchChange" => Bool(place_pitch_change),
    "breakPitchChange" => Bool(break_pitch_change),
    "destroySoundVolume" => Number(destroy_sound_volume),
    "destroyPitchMin" => Number(destroy_pitch_min),
    "destroyPitchMax" => Number(destroy_pitch_max),
    "albedo" => Number(albedo),
    "emitLight" => Bool(emit_light),
    "obstructsLight" => Bool(obstructs_light),
    "lightRadius" => Number(light_radius),
    "fogRadius" => Number(fog_radius),
    "ambientSoundVolume" => Number(ambient_sound_volume),
    "buildTime" => Number(build_time),
    "buildCostMultiplier" => Number(build_cost_multiplier),
    "deconstructThreshold" => Number(deconstruct_threshold),
    "instantDeconstruct" => Bool(instant_deconstruct),
    "instantBuild" => Bool(instant_build),
    "ignoreBuildDarkness" => Bool(ignore_build_darkness),
    "researchCostMultiplier" => Number(research_cost_multiplier),
    "instantTransfer" => Bool(instant_transfer),
    "maxConsecutive" => Number(max_consecutive),
    "quickRotate" => Bool(quick_rotate),
    "allowDerelictRepair" => Bool(allow_derelict_repair),
    "selectScroll" => Number(select_scroll),
    "hasConsumers" => Bool(has_consumers),
    "regionRotated1" => Number(region_rotated1),
    "regionRotated2" => Number(region_rotated2),
    "dumpTime" => Number(dump_time),
}

pub(super) const BLOCK_METHODS: &[&str] = unlockable_methods!(
    "synthetic", "hasBuilding", "isAccessible", "isMultiblock",
    "isFloor", "isOverlay", "isAir", "isStatic", "canBeBuilt",
    "isVisible", "isPlaceable", "supportsEnv", "environmentBuildable", "canReplace",
    "outputsItems", "consumesItem", "consumesLiquid",
);

fn block_requirements(array: &ItemStackArrayRef) -> HostValue {
    if array.is_null() { return HostValue::Null; }
    if array.ptr_eq(&ItemStackArrayRef::empty()) { return array_value(array.clone()); }
    object(HostObject::BlockRequirements(array.clone()))
}

impl CanonicalRuntime<'_> {
    pub(super) fn block_field(&self, reference: &ContentRef, name: &str) -> Result<HostValue, HostError> {
        use super::console_resource_host::ResourcePart;
        let world = &self.logic.world;
        let block = world.resolve_block(reference);
        if let Some(value) = block_property(block, name) { return Ok(value); }
        Ok(match name {
            "configureSound" => match &block.configure_sound {
                Some(sound) => self.sound_value(world.declared_sounds.reference(sound)),
                None => HostValue::Null,
            },
            "itemDrop" => nullable(block.item_drop.clone(), |item| HostObject::Content(ContentValue::Item(item))),
            "forceTeam" => nullable(block.force_team, HostObject::Team),
            "requirements" => block_requirements(&block.requirements),
            "researchCost" => block_requirements(&block.research_cost),
            "category" => BlockMeta::Category(block.category).wrap(),
            "group" => BlockMeta::Group(block.group).wrap(),
            "buildVisibility" => BlockMeta::Visibility(block.build_visibility).wrap(),
            "mapColor" => object(HostObject::ResourcePart(ResourcePart::BlockMapColor(reference.clone()))),
            "outlineColor" => object(HostObject::ResourcePart(ResourcePart::BlockOutlineColor(reference.clone()))),
            "lightColor" => object(HostObject::ResourcePart(ResourcePart::BlockLightColor(reference.clone()))),
            _ => return Err(missing(&HostObject::Content(ContentValue::Block(reference.clone())), name)),
        })
    }

    fn block_visibility(&self) -> (VisibilityContext, bool) {
        let state = &self.logic.state;
        let world = &self.logic.world;
        let legacy = state.is_campaign() && self.services.planets[state.get_planet() as usize].campaign_rules.legacy_launch_pads;
        (
            crate::core::logic::build_visibility_for(world, state, legacy),
            crate::core::logic::advanced_launch_pad_unlocked_for(world, state, self.services.net.client()),
        )
    }

    pub(super) fn block_call(&self, reference: &ContentRef, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        use HostValue::Object;
        let world = &self.logic.world;
        let block = world.resolve_block(reference);
        let state = &self.logic.state;
        Ok(HostValue::Bool(match (name, args) {
            ("synthetic", []) => block.synthetic(),
            ("hasBuilding", []) => block.has_building(),
            ("isAccessible", []) => block.is_accessible(),
            ("isMultiblock", []) => block.is_multiblock(),
            ("isFloor", []) => block.is_floor(),
            ("isOverlay", []) => block.is_overlay(),
            ("isAir", []) => block.is_air(),
            ("isStatic", []) => block.is_static(),
            ("canBeBuilt", []) => block.can_be_built(),
            ("isPlaceable" | "isVisible", []) => {
                let (context, unlocked) = self.block_visibility();
                let rules = state.rules.borrow();
                if name == "isVisible" { block.is_visible(&rules, Some(&context), unlocked) }
                else { block.is_placeable(&rules, Some(&context), unlocked) }
            }
            ("supportsEnv", [env]) => block.supports_env(number(env)? as i32),
            ("environmentBuildable", []) => block.environment_buildable(Some(state.get_planet()), crate::content::Planets::SUN),
            ("canReplace", [Object(HostObject::Content(ContentValue::Block(other)))]) =>
                block.can_replace(world.resolve_block(other)),
            ("outputsItems", []) => crate::world::blocks::autotiler::outputs_items(world, block),
            ("consumesItem", [Object(HostObject::Content(ContentValue::Item(item)))]) =>
                filter_value(&block.item_filter, item.id())?,
            ("consumesLiquid", [Object(HostObject::Content(ContentValue::Liquid(liquid)))]) =>
                filter_value(&block.liquid_filter, liquid.id())?,
            _ => return Err(error(format!("No matching Block method {name} with {} arguments", args.len()))),
        }))
    }
}

// Content.id is script-writable. Java indexes the live filter with that public id.
fn filter_value(filter: &[bool], id: ContentId) -> Result<bool, HostError> {
    filter.get(id as usize).copied().ok_or_else(|| error(format!("ArrayIndexOutOfBoundsException: {id}")))
}

fn content_type(value: &HostValue) -> Result<ContentType, HostError> {
    match value {
        HostValue::Object(HostObject::ContentType(kind)) => Ok(*kind),
        _ => Err(error("Expected ContentType")),
    }
}
fn content_value(value: &HostValue) -> Result<ContentValue, HostError> {
    match value {
        HostValue::Object(HostObject::Content(value)) => Ok(value.clone()),
        _ => Err(error("Expected Content")),
    }
}
fn node_id(value: &HostValue) -> Result<Option<usize>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::TechNode(node)) => Ok(Some(node.id())),
        _ => Err(error("Expected TechNode or null")),
    }
}
fn text(value: &str) -> HostValue { HostValue::String(value.into()) }
fn optional_text(value: &Option<String>) -> HostValue {
    value.as_deref().map_or(HostValue::Null, text)
}
fn item_reference(value: &HostValue) -> Result<Option<crate::ctype::ContentRef>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::Content(ContentValue::Item(reference))) => Ok(Some(reference.clone())),
        _ => Err(error("Expected Item or null")),
    }
}
fn stack_reference(value: &HostValue) -> Result<Option<ItemStackRef>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::ItemStack(reference)) => Ok(Some(reference.clone())),
        _ => Err(error("Expected ItemStack or null")),
    }
}
fn stack_array(value: &HostValue) -> Result<ItemStackArrayRef, HostError> {
    match value {
        HostValue::Null => Ok(ItemStackArrayRef::null()),
        HostValue::Object(HostObject::ItemStackArray(reference)) => Ok(reference.clone()),
        _ => Err(error("Expected ItemStack[] or null")),
    }
}
fn array_value(array: ItemStackArrayRef) -> HostValue {
    if array.is_null() { HostValue::Null } else { object(HostObject::ItemStackArray(array)) }
}
fn array_index(array: &ItemStackArrayRef, value: &HostValue) -> Result<usize, HostError> {
    if array.is_null() { return Err(error("NullPointerException: ItemStack[]")); }
    let index = number(value)? as i32;
    if index < 0 || index as usize >= array.len() { return Err(error(format!("ArrayIndexOutOfBoundsException: {index}"))); }
    Ok(index as usize)
}
fn sequence_index(length: usize, value: &HostValue) -> Result<usize, HostError> {
    let index = number(value)? as i32;
    if index < 0 || index as usize >= length { return Err(error(format!("IndexOutOfBoundsException: {index}"))); }
    Ok(index as usize)
}
pub(super) const PLANET_FIELDS: &[&str] = unlockable_fields!(
    "parent", "solarSystem", "statParent", "children", "launchCandidates", "position", "sectors",
    "startSector", "sectorSeed", "sectorApproxRadius", "accessible", "visible",
    "icon", "defaultCore", "defaultEnv", "techTree", "radius", "camRadius", "minZoom", "maxZoom",
    "orbitSpacing", "orbitRadius", "totalRadius", "orbitTime", "orbitOffset", "rotateTime",
    "drawOrbit", "tidalLock", "hasAtmosphere", "allowLaunchSchematics", "allowLaunchLoadout",
    "allowLaunchToNumbered", "allowSectorInvasion", "allowSelfSectorLaunch",
);
pub(super) const PLANET_METHODS: &[&str] = unlockable_methods!(
    "getSector",
    "getStartSector", "getLastSector", "hasGrid", "isLandable", "getOrbitAngle", "getRotation",
);

pub(super) fn is_unlockable(kind: ContentType) -> bool {
    matches!(kind, ContentType::Block | ContentType::Unit | ContentType::Weather | ContentType::Team
        | ContentType::Item | ContentType::Liquid | ContentType::Status | ContentType::Planet | ContentType::Sector)
}

impl CanonicalRuntime<'_> {
    pub(super) fn sound_value(&self, id: crate::audio::SoundId) -> HostValue {
        object(HostObject::Sound { id, random: self.logic.world.declared_sounds.random(id).is_some() })
    }

    pub(super) fn content_receiver(&self, content: &ContentValue) -> Result<&UnlockableContent, HostError> {
        if !is_unlockable(content.key().content_type) {
            return Err(error(format!("{} is not UnlockableContent", content.key().content_type)));
        }
        if let ContentValue::Weather(reference) = content {
            return Ok(&self.logic.weather.definition(reference).unlockable);
        }
        Ok(unlockable_content_value_slices(
            &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
            self.services.planets, self.services.presets, content,
        ))
    }

    fn content_receiver_mut(&mut self, content: &ContentValue) -> Result<&mut UnlockableContent, HostError> {
        Ok(match content {
            ContentValue::Block(reference) => &mut self.logic.world.resolve_block_mut(reference).content,
            ContentValue::Unit(reference) => &mut self.logic.units.resolve_unit_type_mut(reference).unlockable,
            ContentValue::Weather(reference) => &mut self.logic.weather.definition_mut(reference).unlockable,
            ContentValue::TeamEntry(reference) => &mut self.logic.world.team_entries.resolve_mut(reference).unlockable,
            ContentValue::Item(reference) => &mut self.logic.world.items.resolve_mut(reference).unlockable,
            ContentValue::Liquid(reference) => &mut self.logic.world.liquids.resolve_mut(reference).unlockable,
            ContentValue::Status(reference) => &mut self.logic.units.status_effects.resolve_mut(reference).unlockable,
            ContentValue::Other(key) => match key.content_type {
                ContentType::Planet => &mut self.services.planets[key.id as usize].unlockable,
                ContentType::Sector => return Err(error("SectorPreset mutation requires its mutable canonical owner")),
                kind => return Err(error(format!("{kind} is not UnlockableContent"))),
            },
        })
    }

    fn loader_value(&self, kind: ContentType, id: ContentId) -> Option<ContentValue> {
        if kind == ContentType::Bullet {
            return (id >= 0 && (id as usize) < self.services.registry.count(kind))
                .then(|| self.services.registry.value(ContentKey { content_type: kind, id }));
        }
        self.services.registry.name(kind, id)?;
        Some(match kind {
            ContentType::Block => ContentValue::Block(self.services.registry.block_reference(id)),
            ContentType::Unit => ContentValue::Unit(self.services.registry.unit_reference(id)),
            ContentType::Weather => ContentValue::Weather(self.services.registry.weather_reference(id)),
            ContentType::Team => ContentValue::TeamEntry(self.services.registry.team_entry_reference(id)),
            ContentType::Item => ContentValue::Item(self.services.registry.item_reference(id)),
            ContentType::Liquid => ContentValue::Liquid(self.services.registry.liquid_reference(id)),
            ContentType::Status => ContentValue::Status(self.services.registry.status_reference(id)),
            _ => ContentValue::Other(ContentKey { content_type: kind, id }),
        })
    }

    fn content_hidden(&self, value: &ContentValue) -> Result<bool, HostError> {
        Ok(match value {
            ContentValue::Block(reference) => {
                let (context, unlocked) = self.block_visibility();
                self.logic.world.resolve_block(reference).is_hidden(
                    &self.logic.state.rules.borrow(), Some(&context), unlocked,
                )
            }
            ContentValue::Unit(reference) => self.logic.units.resolve_unit_type(reference).is_hidden(),
            ContentValue::Item(reference) => self.logic.world.items.resolve(reference).is_hidden(),
            ContentValue::Liquid(reference) => self.logic.world.liquids.resolve(reference).is_hidden(),
            ContentValue::Status(reference) => self.logic.units.status_effects.resolve(reference).is_hidden(),
            ContentValue::Other(key) => match key.content_type {
                ContentType::Planet => self.services.planets[key.id as usize].is_hidden(),
                ContentType::Sector => self.services.presets[key.id as usize].is_hidden(),
                kind => return Err(error(format!("{kind} is not UnlockableContent"))),
            },
            ContentValue::Weather(reference) => self.logic.weather.definition(reference).is_hidden(),
            ContentValue::TeamEntry(_) => false,
        })
    }

    pub(super) fn content_get(&mut self, receiver: &HostObject, name: &str) -> Result<HostValue, HostError> {
        use HostObject::*;
        Ok(match receiver {
            BlockMeta(meta) => meta.get(name)?,
            ContentTypeClass => object(ContentType(crate::ctype::ContentType::ALL.into_iter()
                .find(|kind| kind.name() == name).ok_or_else(|| missing(receiver, name))?)),
            ContentConstants(kind) => {
                if *kind == crate::ctype::ContentType::Unit && name == "missile" { return Ok(HostValue::Null); }
                if *kind == crate::ctype::ContentType::Block && name == "shieldBreaker" { return Ok(HostValue::Null); }
                let id = builtin_id(*kind, name).ok_or_else(|| missing(receiver, name))?;
                let value = match kind {
                    crate::ctype::ContentType::Block => self.services.registry.try_block_builtin_reference(id).map(ContentValue::Block),
                    crate::ctype::ContentType::Unit => self.services.registry.try_unit_builtin_reference(id).map(ContentValue::Unit),
                    crate::ctype::ContentType::Item => Some(ContentValue::Item(self.services.registry.item_builtin_reference(id))),
                    crate::ctype::ContentType::Liquid => Some(ContentValue::Liquid(self.services.registry.liquid_builtin_reference(id))),
                    crate::ctype::ContentType::Status => Some(ContentValue::Status(self.services.registry.status_builtin_reference(id))),
                    _ => self.loader_value(*kind, id),
                };
                nullable(value, Content)
            }
            Content(value) => {
                if name == "id" {
                    let id = match value {
                        ContentValue::Other(key) if key.content_type == crate::ctype::ContentType::UnitCommand => self.logic.world.unit_commands[key.id as usize].id(),
                        ContentValue::Other(key) if key.content_type == crate::ctype::ContentType::UnitStance => self.logic.world.unit_stances.all[key.id as usize].id(),
                        _ if is_unlockable(value.key().content_type) => self.content_receiver(value)?.id(),
                        _ => value.key().id,
                    };
                    return Ok(HostValue::Number(id as f64));
                }
                if name == "name" {
                    let name = match value {
                        ContentValue::Block(r) | ContentValue::Unit(r) | ContentValue::Weather(r) | ContentValue::TeamEntry(r)
                            | ContentValue::Item(r) | ContentValue::Liquid(r) | ContentValue::Status(r) => r.declared_name(),
                        ContentValue::Other(key) => self.services.registry.name(key.content_type, key.id)
                            .ok_or_else(|| error("Content name is not registered"))?,
                    };
                    return Ok(text(name));
                }
                match (value, name) {
                    (ContentValue::Weather(r), "hidden") => return Ok(HostValue::Bool(self.logic.weather.definition(r).hidden)),
                    (ContentValue::Other(key), "requireUnlock" | "showHidden") if key.content_type == crate::ctype::ContentType::Sector => {
                        let preset = &self.services.presets[key.id as usize];
                        return Ok(HostValue::Bool(if name == "requireUnlock" { preset.require_unlock } else { preset.show_hidden }));
                    }
                    (ContentValue::Unit(r), name @ ("health" | "speed" | "hitSize" | "targetPriority" | "itemCapacity" | "hidden" | "buildSpeed" | "buildRange" | "researchCostMultiplier")) => {
                        let unit = self.logic.units.resolve_unit_type(r);
                        return Ok(match name {
                            "researchCostMultiplier" => HostValue::Number(unit.research_cost_multiplier as f64),
                            "buildSpeed" => HostValue::Number(unit.build_speed as f64),
                            "buildRange" => HostValue::Number(unit.build_range as f64),
                            "health" => HostValue::Number(unit.health as f64), "speed" => HostValue::Number(unit.speed as f64),
                            "hitSize" => HostValue::Number(unit.hit_size as f64), "targetPriority" => HostValue::Number(unit.target_priority as f64),
                            "itemCapacity" => HostValue::Number(unit.item_capacity as f64), "hidden" => HostValue::Bool(unit.hidden), _ => unreachable!(),
                        });
                    }
                    _ => {}
                }
                let content = self.content_receiver(value)?;
                match name {
                    "localizedName" => text(&content.localized_name), "description" => optional_text(&content.description),
                    "details" => optional_text(&content.details), "alwaysUnlocked" => HostValue::Bool(content.always_unlocked),
                    "techNode" => nullable(content.tech_node.clone(), TechNode),
                    "techNodes" => object(ContentTechNodes(value.clone())),
                    "shownPlanets" | "databaseTabs" => object(ContentSet { owner: value.clone(), planets: name == "shownPlanets" }),
                    _ => return self.resource_field(value, content, name),
                }
            }
            TechTree => match name {
                "all" => object(TechNodes { owner: None, roots: false }),
                "roots" => object(TechNodes { owner: None, roots: true }),
                _ => return Err(missing(receiver, name)),
            },
            TechNode(node) => {
                let value = node.borrow();
                match name {
                    "depth" => HostValue::Number(value.depth as f64), "name" => optional_text(&value.name),
                    "planet" => value.planet.map_or(HostValue::Null, |id| self.planet_value(id)),
                    "requiresUnlock" => HostValue::Bool(value.requires_unlock),
                    "content" => object(Content(value.content.clone())),
                    "parent" => nullable(value.parent.map(|id| self.tech_tree.reference(id)), TechNode),
                    "rootNode" => nullable(value.root_node.map(|id| self.tech_tree.reference(id)), TechNode),
                    "children" => object(TechNodes { owner: Some(node.clone()), roots: false }),
                    "requirements" => array_value(value.requirements.clone()),
                    "finishedRequirements" => array_value(value.finished_requirements.clone()),
                    _ => return Err(missing(receiver, name)),
                }
            }
            ContentSequence(kind) => match name {
                "size" => HostValue::Number(self.services.registry.count(*kind) as f64),
                _ => return Err(missing(receiver, name)),
            },
            ItemStackClass => match name { "empty" => array_value(ItemStackArrayRef::empty()), _ => return Err(missing(receiver, name)) },
            ItemStack(reference) | BlockRequirement(reference) => {
                let stack = reference.borrow();
                match name {
                    "item" => nullable(stack.item.clone(), |item| Content(ContentValue::Item(item))),
                    "amount" => HostValue::Number(stack.amount as f64),
                    _ => return Err(missing(receiver, name)),
                }
            }
            ItemStackArray(array) | BlockRequirements(array) => match name {
                "length" => {
                    if array.is_null() { return Err(error("NullPointerException: ItemStack[]")); }
                    HostValue::Number(array.len() as f64)
                }
                _ => return Err(missing(receiver, name)),
            },
            ItemStackList(list) => match name { "size" => HostValue::Number(list.borrow().len() as f64), _ => return Err(missing(receiver, name)) },
            ContentTechNodes(owner) if name == "size" => HostValue::Number(self.content_receiver(owner)?.tech_nodes.len() as f64),
            ContentSet { owner, planets } if name == "size" => {
                let content = self.content_receiver(owner)?;
                let len = if *planets { content.shown_planets.len() } else { content.database_tabs.len() };
                HostValue::Number(len as f64)
            }
            TechNodes { owner, roots } => match name {
                "size" => HostValue::Number(match owner {
                    Some(node) => node.borrow().children.len(),
                    None if *roots => self.tech_tree.roots.len(),
                    None => self.tech_tree.all.len(),
                } as f64),
                _ => return Err(missing(receiver, name)),
            },
            _ => return Err(missing(receiver, name)),
        })
    }

    pub(super) fn content_set(&mut self, receiver: &HostObject, name: &str, value: HostValue) -> Result<(), HostError> {
        match receiver {
            HostObject::Content(content) => {
                if name == "id" {
                    let id = number(&value)? as ContentId;
                    match content {
                        ContentValue::Other(key) if key.content_type == ContentType::UnitCommand => self.logic.world.unit_commands[key.id as usize].set_id(id),
                        ContentValue::Other(key) if key.content_type == ContentType::UnitStance => self.logic.world.unit_stances.all[key.id as usize].set_id(id),
                        _ => self.content_receiver(content)?.set_id(id),
                    }
                    return Ok(());
                }
                match (content, name) {
                    (ContentValue::Block(r), "configureSound") => {
                        let binding = match value {
                            HostValue::Null => None,
                            HostValue::Object(HostObject::Sound { id, .. }) =>
                                Some(self.logic.world.declared_sounds.binding_for_reference(id)),
                            _ => return Err(error("Expected Sound or null")),
                        };
                        self.logic.world.resolve_block_mut(r).configure_sound = binding;
                        return Ok(());
                    },
                    (ContentValue::Block(r), "health") => { self.logic.world.resolve_block_mut(r).health = number(&value)? as i32; return Ok(()); }
                    (ContentValue::Block(r), "itemCapacity") => { self.logic.world.resolve_block_mut(r).item_capacity = number(&value)? as i32; return Ok(()); }
                    (ContentValue::Block(r), "size") => { self.logic.world.resolve_block_mut(r).size = number(&value)? as i32; return Ok(()); }
                    (ContentValue::Unit(r), name @ ("health" | "speed" | "hitSize" | "targetPriority" | "itemCapacity" | "hidden")) => {
                        let unit = self.logic.units.resolve_unit_type_mut(r);
                        match name {
                            "health" => unit.health = number(&value)? as f32, "speed" => unit.speed = number(&value)? as f32,
                            "hitSize" => unit.hit_size = number(&value)? as f32, "targetPriority" => unit.target_priority = number(&value)? as f32,
                            "itemCapacity" => unit.item_capacity = number(&value)? as i32, "hidden" => unit.hidden = boolean(&value)?, _ => unreachable!(),
                        }
                        return Ok(());
                    }
                    (ContentValue::Item(r), "hidden") => { self.logic.world.items.resolve_mut(r).hidden = boolean(&value)?; return Ok(()); }
                    (ContentValue::Liquid(r), "hidden") => { self.logic.world.liquids.resolve_mut(r).hidden = boolean(&value)?; return Ok(()); }
                    _ => {}
                }
                let target = self.content_receiver_mut(content)?;
                match name {
                    "localizedName" => target.localized_name = string(&value)?.into(),
                    "description" => target.description = match value { HostValue::Null => None, value => Some(string(&value)?.into()) },
                    "details" => target.details = match value { HostValue::Null => None, value => Some(string(&value)?.into()) },
                    "alwaysUnlocked" => target.always_unlocked = boolean(&value)?,
                    "techNode" => target.tech_node = match value {
                        HostValue::Null => None, HostValue::Object(HostObject::TechNode(node)) => Some(node), _ => return Err(error("Expected TechNode or null")),
                    },
                    _ => return Err(missing(receiver, name)),
                }
            }
            HostObject::TechNode(node) => {
                let mut target = node.borrow_mut();
                match name {
                    "depth" => target.depth = number(&value)? as i32,
                    "name" => target.name = match value { HostValue::Null => None, value => Some(string(&value)?.into()) },
                    "requiresUnlock" => target.requires_unlock = boolean(&value)?,
                    "content" => target.content = content_value(&value)?,
                    "parent" => target.parent = node_id(&value)?, "rootNode" => target.root_node = node_id(&value)?,
                    "requirements" => target.requirements = stack_array(&value)?,
                    "finishedRequirements" => target.finished_requirements = stack_array(&value)?,
                    _ => return Err(missing(receiver, name)),
                }
            }
            HostObject::ItemStack(reference) => {
                let mut stack = reference.borrow_mut();
                match name { "item" => stack.item = item_reference(&value)?, "amount" => stack.amount = number(&value)? as i32, _ => return Err(missing(receiver, name)) }
            }
            _ => return Err(missing(receiver, name)),
        }
        Ok(())
    }

    pub(super) fn content_call(&mut self, receiver: &HostObject, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        use HostObject::*;
        Ok(match receiver {
            BlockMeta(meta) => meta.call(self, name, args)?,
            ContentLoader => {
                match name {
                    "byName" => {
                        let value = argument(args, 0)?;
                        if matches!(value, HostValue::Null) { return Ok(HostValue::Null); }
                        return Ok(nullable(self.services.registry.by_name_value(string(value)?), Content));
                    }
                    "getBy" => return Ok(object(ContentSequence(content_type(argument(args, 0)?)?))),
                    "getByName" => {
                        let kind = content_type(argument(args, 0)?)?;
                        let name = argument(args, 1)?;
                        if matches!(name, HostValue::Null) { return Ok(HostValue::Null); }
                        let name = string(name)?;
                        let name = if kind == crate::ctype::ContentType::Block { crate::io::save_file_reader::map_fallback(name) } else { name };
                        return Ok(nullable(self.services.registry.id(kind, name).and_then(|id| self.loader_value(kind, id)), Content));
                    }
                    "getByID" => {
                        let kind = content_type(argument(args, 0)?)?;
                        let id = number(argument(args, 1)?)? as i32;
                        return Ok(nullable(if id < 0 || id as usize >= self.services.registry.count(kind) { None } else { self.loader_value(kind, id as ContentId) }, Content));
                    }
                    _ => {}
                }
                let kind = match name {
                    "items" | "item" => crate::ctype::ContentType::Item, "blocks" | "block" => crate::ctype::ContentType::Block,
                    "units" | "unit" => crate::ctype::ContentType::Unit, "liquids" | "liquid" => crate::ctype::ContentType::Liquid,
                    "statusEffects" | "statusEffect" => crate::ctype::ContentType::Status,
                    "weathers" | "weather" => crate::ctype::ContentType::Weather, "sectors" | "sector" => crate::ctype::ContentType::Sector,
                    "planets" | "planet" => crate::ctype::ContentType::Planet, "bullets" | "bullet" => crate::ctype::ContentType::Bullet,
                    "unitCommands" | "unitCommand" => crate::ctype::ContentType::UnitCommand,
                    "unitStances" | "unitStance" => crate::ctype::ContentType::UnitStance,
                    _ => return Err(missing(receiver, name)),
                };
                if matches!(name, "item" | "block" | "unit" | "liquid" | "statusEffect" | "weather" | "sector" | "planet" | "bullet" | "unitCommand" | "unitStance") {
                    let value = argument(args, 0)?;
                    let value = match value {
                        HostValue::Null => None,
                        HostValue::String(name) => {
                            let name = if kind == crate::ctype::ContentType::Block { crate::io::save_file_reader::map_fallback(name) } else { name };
                            self.services.registry.id(kind, name).and_then(|id| self.loader_value(kind, id))
                        }
                        HostValue::Number(id) if !matches!(name, "statusEffect" | "weather" | "sector" | "planet") => {
                            let id = *id as i32;
                            if id < 0 || id as usize >= self.services.registry.count(kind) { None } else { self.loader_value(kind, id as ContentId) }
                        }
                        _ => return Err(error("Content lookup requires its name or declared numeric overload")),
                    };
                    return Ok(nullable(value, Content));
                }
                object(ContentSequence(kind))
            }
            Content(value) => match name {
                "toString" => HostValue::String(self.content_string(value)?),
                "getContentType" => object(ContentType(value.key().content_type)),
                "unlocked" | "locked" | "unlockedNow" | "unlockedHost" | "unlockedNowHost" if args.is_empty() => {
                    let content = self.content_receiver(value)?;
                    let state = &self.logic.state;
                    let client = self.services.net.client();
                    let rules = state.rules.borrow();
                    let unlocked = match name {
                        "unlockedNow" => content.unlocked_now_rules(state.is_campaign(), client, &rules.researched),
                        "unlockedNowHost" => content.unlocked_now_host_rules(state.is_campaign(), client, &rules.researched),
                        "unlockedHost" if client => content.always_unlocked || rules.researched.contains(value),
                        _ => content.unlocked_rules(client, &rules.researched),
                    };
                    HostValue::Bool(if name == "locked" { !unlocked } else { unlocked })
                }
                "isHidden" if args.is_empty() => HostValue::Bool(self.content_hidden(value)?),
                "logicVisible" if args.is_empty() => HostValue::Bool(match value {
                    ContentValue::Block(r) => self.logic.world.resolve_block(r).logic_visible(),
                    _ => !self.content_hidden(value)?,
                }),
                "showUnlock" if args.is_empty() => HostValue::Bool(match value {
                    ContentValue::Status(r) => self.logic.units.status_effects.resolve(r).show_unlock(),
                    _ => true,
                }),
                "isBanned" if args.is_empty() => HostValue::Bool(match value {
                    ContentValue::Block(r) => self.logic.world.resolve_block(r).is_banned(&self.logic.state.rules.borrow()),
                    ContentValue::Unit(r) => self.logic.state.rules.borrow().is_unit_banned(r),
                    _ => false,
                }),
                "researchRequirements" | "getRequirements" | "getFirstRequirements" | "getTotalRequirements" | "getBuildTime" =>
                    match (value, name, args) {
                        (ContentValue::Unit(r), _, _) => {
                            let source = RuntimeUnitRequirements { world: self.logic.world, units: self.logic.units };
                            let unit = source.units.resolve_unit_type(r);
                            match (name, args) {
                                ("researchRequirements", []) => block_requirements(&unit.research_requirements(&source)),
                                ("getRequirements", [HostValue::Null, HostValue::Null]) =>
                                    unit.get_requirements(&source).map_or(HostValue::Null, |recipe| block_requirements(&recipe.items)),
                                ("getFirstRequirements", []) => block_requirements(&unit.get_first_requirements(&source)),
                                ("getTotalRequirements", []) => block_requirements(&unit.get_total_requirements(&source)),
                                ("getBuildTime", []) => HostValue::Number(unit.get_build_time(&source) as f64),
                                _ => return Err(missing(receiver, name)),
                            }
                        }
                        (ContentValue::Block(r), "researchRequirements", []) =>
                            block_requirements(&self.logic.world.resolve_block(r).research_requirements()),
                        (_, "researchRequirements", []) if is_unlockable(value.key().content_type) =>
                            array_value(ItemStackArrayRef::empty()),
                        _ => return Err(missing(receiver, name)),
                    },
                _ if is_unlockable(value.key().content_type) => {
                    return self.resource_call(value, name, args);
                }
                _ => return Err(missing(receiver, name)),
            },
            ContentType(kind) => match name { "ordinal" => HostValue::Number(*kind as u8 as f64), "name" => text(kind.name()), _ => return Err(missing(receiver, name)) },
            ContentSequence(kind) => match name {
                "toString" => {
                    let mut values = Vec::with_capacity(self.services.registry.count(*kind));
                    for index in 0..self.services.registry.count(*kind) {
                        values.push(self.content_string(&self.loader_value(*kind, index as ContentId).unwrap())?);
                    }
                    HostValue::String(format!("[{}]", values.join(", ")))
                }
                "get" => {
                    let index = number(argument(args, 0)?)? as i32;
                    if index < 0 || index as usize >= self.services.registry.count(*kind) { return Err(error(format!("IndexOutOfBoundsException: {index}"))); }
                    object(Content(self.loader_value(*kind, index as ContentId).unwrap()))
                }
                "isEmpty" => HostValue::Bool(self.services.registry.count(*kind) == 0),
                "contains" => {
                    let value = argument(args, 0)?;
                    let contains = match value {
                        HostValue::Null => false,
                        HostValue::Object(Content(value)) if value.key().content_type == *kind => self.loader_value(*kind, value.key().id).as_ref() == Some(value),
                        _ => false,
                    };
                    HostValue::Bool(contains)
                }
                "__references" => HostValue::Array((0..self.services.registry.count(*kind))
                    .map(|id| object(Content(self.loader_value(*kind, id as ContentId).unwrap()))).collect()),
                _ => return Err(missing(receiver, name)),
            },
            TechNode(node) => {
                if name == "toString" { return Ok(HostValue::String(format!("mindustry.content.TechTree$TechNode@{:x}", node.identity_hash() as u32))); }
                match name {
                    "localizedName" if args.is_empty() => {
                        let value = node.borrow();
                        let key = format!("techtree.{}", value.name.as_deref().unwrap_or("null"));
                        return Ok(self.services.bundle.get(&key).or(value.name.as_deref()).map_or(HostValue::Null, text));
                    }
                    "save" | "reset" => {
                        if name == "reset" {
                            let requirements = node.borrow().finished_requirements.clone();
                            if requirements.is_null() { return Err(error("NullPointerException: finishedRequirements")); }
                            for index in 0..requirements.len() {
                                requirements.get(index).ok_or_else(|| error("NullPointerException: ItemStack"))?.borrow_mut().amount = 0;
                            }
                        }
                        // Preserve enhanced-for's captured array and partial writes when a
                        // public nullable element throws, rather than unwinding native Rust.
                        let content = node.borrow().content.clone();
                        let content_name = self.content_receiver(&content)?.name.clone();
                        let finished = node.borrow().finished_requirements.clone();
                        if finished.is_null() { return Err(error("NullPointerException: finishedRequirements")); }
                        for index in 0..finished.len() {
                            let stack = finished.get(index).ok_or_else(|| error("NullPointerException: ItemStack"))?;
                            let stack = stack.borrow();
                            let item = stack.item.as_ref().ok_or_else(|| error("NullPointerException: Item"))?;
                            let key = format!("req-{content_name}-{}", item.declared_name());
                            let previous = match self.services.settings.get(&key) {
                                None => 0,
                                Some(crate::arc::settings::SettingValue::Int(value)) => *value,
                                Some(_) => return Err(error(format!("ClassCastException: setting {key} is not an integer"))),
                            };
                            if previous != stack.amount { self.services.settings.put(key, crate::arc::settings::SettingValue::Int(stack.amount)); }
                        }
                    }
                    "remove" => self.tech_tree.remove(node.id()),
                    _ => return Err(missing(receiver, name)),
                }
                HostValue::Undefined
            }
            ContentSet { owner, planets } => {
                let content = self.content_receiver(owner)?;
                let empty = if *planets { content.shown_planets.is_empty() } else { content.database_tabs.is_empty() };
                match (name, args) {
                    ("isEmpty", []) => HostValue::Bool(empty),
                    ("notEmpty" | "any", []) => HostValue::Bool(!empty),
                    ("contains" | "get", [key]) => {
                        let found = match key {
                            HostValue::Null => return Err(error("IllegalArgumentException: key cannot be null.")),
                            HostValue::Object(Content(value)) if *planets => {
                                let key = value.key();
                                key.content_type == crate::ctype::ContentType::Planet && content.shown_planets.contains(&key.id)
                            }
                            HostValue::Object(Content(value)) => content.database_tabs.contains(value),
                            _ => false,
                        };
                        if name == "contains" { HostValue::Bool(found) }
                        else if found { key.clone() } else { HostValue::Null }
                    }
                    ("toString", []) => {
                        let names = if *planets {
                            content.shown_planets.iter().map(|id| self.services.planets[*id as usize].unlockable.name.clone()).collect()
                        } else {
                            content.database_tabs.iter().map(|v| self.content_string(v)).collect::<Result<Vec<_>, _>>()?
                        };
                        HostValue::String(format!("{{{}}}", names.join(", ")))
                    }
                    _ => return Err(missing(receiver, name)),
                }
            }
            ContentTechNodes(_) | TechNodes { .. } => {
                // techNodes retains the actual node references, even after removal from TechTree.all.
                let nodes = match receiver {
                    ContentTechNodes(owner) => self.content_receiver(owner)?.tech_nodes.clone(),
                    TechNodes { owner, roots } => {
                        let ids = match owner { Some(node) => node.borrow().children.clone(), None if *roots => self.tech_tree.roots.clone(), None => self.tech_tree.all.clone() };
                        ids.into_iter().map(|id| self.tech_tree.reference(id)).collect()
                    }
                    _ => unreachable!(),
                };
                match name {
                    "toString" => HostValue::String(format!("[{}]", nodes.iter().map(|node| format!("mindustry.content.TechTree$TechNode@{:x}", node.identity_hash() as u32)).collect::<Vec<_>>().join(", "))),
                    "get" => {
                        let index = sequence_index(nodes.len(), argument(args, 0)?)?;
                        object(TechNode(nodes[index].clone()))
                    }
                    "isEmpty" => HostValue::Bool(nodes.is_empty()),
                    "contains" => HostValue::Bool(matches!(argument(args, 0)?, HostValue::Object(TechNode(v)) if nodes.contains(v))),
                    "__references" => HostValue::Array(nodes.into_iter().map(|node| object(TechNode(node))).collect()),
                    _ => return Err(missing(receiver, name)),
                }
            }
            ItemStackClass => {
                let copper = self.services.registry.item_builtin_reference(crate::content::Items::COPPER);
                match name {
                    "<init>" => object(ItemStack(if args.is_empty() {
                        ItemStackRef::serialization_default(&copper)
                    } else {
                        ItemStackRef::new(item_reference(argument(args, 0)?)?, number(argument(args, 1)?)? as i32, &copper)
                    })),
                    "with" | "list" => {
                        if args.len() % 2 != 0 { return Err(error(format!("ArrayIndexOutOfBoundsException: {}", args.len()))); }
                        let pairs = args.chunks_exact(2).map(|pair| Ok((item_reference(&pair[0])?, number(&pair[1])? as i32))).collect::<Result<Vec<_>, HostError>>()?;
                        if name == "with" { array_value(ItemStackRef::with(&pairs, &copper)) }
                        else { object(ItemStackList(std::rc::Rc::new(std::cell::RefCell::new(ItemStackRef::list(&pairs, &copper).into_iter().map(Some).collect())))) }
                    }
                    "copy" | "mult" => {
                        let array = match argument(args, 0)? {
                            HostValue::Object(BlockRequirements(array)) => array.clone(),
                            other => stack_array(other)?,
                        };
                        if array.is_null() { return Err(error("NullPointerException: ItemStack[]")); }
                        let multiplier = if name == "mult" { Some(number(argument(args, 1)?)? as f32) } else { None };
                        let mut result = Vec::with_capacity(array.len());
                        for index in 0..array.len() {
                            let stack = array.get(index).ok_or_else(|| error("NullPointerException: ItemStack"))?;
                            result.push(if let Some(multiplier) = multiplier {
                                let value = stack.borrow();
                                ItemStackRef::new(value.item.clone(), crate::arc::math::Mathf::round(value.amount as f32 * multiplier), &copper)
                            } else { stack.copy(&copper) });
                        }
                        array_value(ItemStackArrayRef::from_stacks(result))
                    }
                    _ => return Err(missing(receiver, name)),
                }
            }
            ItemStack(reference) | BlockRequirement(reference) => match name {
                "set" if matches!(receiver, ItemStack(_)) =>
                    object(ItemStack(reference.set(item_reference(argument(args, 0)?)?, number(argument(args, 1)?)? as i32))),
                "copy" => object(ItemStack(reference.copy(&self.services.registry.item_builtin_reference(crate::content::Items::COPPER)))),
                "equals" => HostValue::Bool(match argument(args, 0)? {
                    HostValue::Object(ItemStack(other) | BlockRequirement(other)) => reference.equals(Some(other)),
                    _ => false,
                }),
                "compareTo" => {
                    let other = match argument(args, 0)? {
                        HostValue::Object(BlockRequirement(other)) => other.clone(),
                        value => stack_reference(value)?.ok_or_else(|| error("NullPointerException: ItemStack"))?,
                    };
                    if reference.borrow().item.is_none() || other.borrow().item.is_none() { return Err(error("NullPointerException: Item")); }
                    HostValue::Number(match reference.compare_to_with(&other, |a, b| self.logic.world.items.resolve(a).id().cmp(&self.logic.world.items.resolve(b).id())) { std::cmp::Ordering::Less => -1.0, std::cmp::Ordering::Equal => 0.0, std::cmp::Ordering::Greater => 1.0 })
                }
                "toString" => HostValue::String(reference.to_java_string(|item| self.logic.world.items.resolve(item).to_string())),
                _ => return Err(missing(receiver, name)),
            },
            ItemStackArray(array) | BlockRequirements(array) => {
                let wrap: fn(ItemStackRef) -> HostObject = match receiver {
                    BlockRequirements(_) => BlockRequirement,
                    _ => ItemStack,
                };
                match name {
                    "toString" => {
                        if array.is_null() { return Err(error("NullPointerException: ItemStack[]")); }
                        HostValue::String(format!("[Lmindustry.type.ItemStack;@{:x}", array.allocation_id() as u32))
                    }
                    "get" => nullable(array.get(array_index(array, argument(args, 0)?)?), wrap),
                    "set" if matches!(receiver, ItemStackArray(_)) => {
                        array.set(array_index(array, argument(args, 0)?)?, stack_reference(argument(args, 1)?)?);
                        HostValue::Undefined
                    }
                    "__references" => {
                        if array.is_null() { return Err(error("NullPointerException: ItemStack[]")); }
                        HostValue::Array((0..array.len()).map(|index| nullable(array.get(index), wrap)).collect())
                    }
                    _ => return Err(missing(receiver, name)),
                }
            }
            ItemStackList(list) => match name {
                "toString" => HostValue::String(format!("[{}]", list.borrow().iter().map(|entry| entry.as_ref().map_or_else(|| "null".into(), |stack| stack.to_java_string(|item| self.logic.world.items.resolve(item).to_string()))).collect::<Vec<_>>().join(", "))),
                "get" => {
                    let list = list.borrow();
                    nullable(list[sequence_index(list.len(), argument(args, 0)?)?].clone(), ItemStack)
                }
                "set" => {
                    let mut list = list.borrow_mut();
                    let index = sequence_index(list.len(), argument(args, 0)?)?;
                    list[index] = stack_reference(argument(args, 1)?)?;
                    HostValue::Undefined
                }
                "add" => {
                    let stack = stack_reference(argument(args, 0)?)?;
                    list.borrow_mut().push(stack);
                    object(ItemStackList(list.clone()))
                }
                "remove" => {
                    let mut list = list.borrow_mut();
                    let value = argument(args, 0)?;
                    if matches!(value, HostValue::Number(_)) {
                        let index = sequence_index(list.len(), value)?;
                        nullable(list.remove(index), ItemStack)
                    } else {
                        let value = stack_reference(value)?;
                        let identity = if let Some(value) = args.get(1) { boolean(value)? } else { false };
                        let index = list.iter().position(|entry| match (&value, entry) {
                            (None, None) => true,
                            (Some(value), Some(entry)) => if identity { value.ptr_eq(entry) } else { value.equals(Some(entry)) },
                            _ => false,
                        });
                        if let Some(index) = index { list.remove(index); }
                        HostValue::Bool(index.is_some())
                    }
                }
                "clear" => { list.borrow_mut().clear(); HostValue::Undefined }
                "isEmpty" => HostValue::Bool(list.borrow().is_empty()),
                "__references" => HostValue::Array(list.borrow().iter().cloned().map(|entry| nullable(entry, ItemStack)).collect()),
                _ => return Err(missing(receiver, name)),
            },
            _ => return Err(missing(receiver, name)),
        })
    }

    pub(super) fn planet_field(&self, receiver: &HostObject, key: ContentKey, name: &str) -> Result<HostValue, HostError> {
        let planet = &self.services.planets[key.id as usize];
        let child = |field| object(HostObject::SectorChild(field));
        Ok(match name {
            "parent" => planet.parent.map_or(HostValue::Null, |id| self.planet_value(id)),
            "solarSystem" => self.planet_value(planet.solar_system),
            "statParent" => planet.stat_parent.map_or(HostValue::Null, |id| self.planet_value(id)),
            "children" => child(SectorChildObject::Planets(key, PlanetList::Children)),
            "launchCandidates" => child(SectorChildObject::Planets(key, PlanetList::LaunchCandidates)),
            "position" => child(SectorChildObject::PlanetPosition(key)),
            "sectors" => child(SectorChildObject::PlanetSectors(key)),
            "startSector" => HostValue::Number(planet.start_sector as f64),
            "sectorSeed" => HostValue::Number(planet.sector_seed as f64),
            "sectorApproxRadius" => HostValue::Number(planet.sector_approx_radius as f64),
            "accessible" => HostValue::Bool(planet.accessible),
            "visible" => HostValue::Bool(planet.visible),
            "icon" => text(&planet.icon),
            "defaultCore" => object(HostObject::Content(ContentValue::Block(planet.default_core.clone()))),
            "defaultEnv" => HostValue::Number(planet.default_env as f64),
            "techTree" => nullable(planet.tech_tree.map(|id| self.tech_tree.reference(id)), HostObject::TechNode),
            "radius" => HostValue::Number(planet.radius as f64),
            "camRadius" => HostValue::Number(planet.cam_radius as f64),
            "minZoom" => HostValue::Number(planet.min_zoom as f64),
            "maxZoom" => HostValue::Number(planet.max_zoom as f64),
            "orbitSpacing" => HostValue::Number(planet.orbit_spacing as f64),
            "orbitRadius" => HostValue::Number(planet.orbit_radius as f64),
            "totalRadius" => HostValue::Number(planet.total_radius as f64),
            "orbitTime" => HostValue::Number(planet.orbit_time as f64),
            "orbitOffset" => HostValue::Number(planet.orbit_offset as f64),
            "rotateTime" => HostValue::Number(planet.rotate_time as f64),
            "drawOrbit" => HostValue::Bool(planet.draw_orbit),
            "tidalLock" => HostValue::Bool(planet.tidal_lock),
            "hasAtmosphere" => HostValue::Bool(planet.has_atmosphere),
            "allowLaunchSchematics" => HostValue::Bool(planet.allow_launch_schematics),
            "allowLaunchLoadout" => HostValue::Bool(planet.allow_launch_loadout),
            "allowLaunchToNumbered" => HostValue::Bool(planet.allow_launch_to_numbered),
            "allowSectorInvasion" => HostValue::Bool(planet.allow_sector_invasion),
            "allowSelfSectorLaunch" => HostValue::Bool(planet.allow_self_sector_launch),
            _ => return Err(missing(receiver, name)),
        })
    }

    pub(super) fn planet_call(&self, key: ContentKey, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        let planet = &self.services.planets[key.id as usize];
        let seconds = || self.services.universe.secondsf(self.services.net.client());
        Ok(match (name, args) {
            ("getSector", [HostValue::Object(HostObject::SectorChild(SectorChildObject::Tile(tile)))]) => {
                let tile_id = tile.borrow().tile.id;
                let sector = planet.sectors.get(tile_id)
                    .ok_or_else(|| error(format!("IndexOutOfBoundsException: {tile_id}")))?;
                object(HostObject::EventField(super::console_event_objects::EventFieldObject::Sector(sector.clone())))
            }
            ("getSector", _) => return Err(error("Planet.getSector expects Ptile; Ray overload is not bound")),
            ("getStartSector", []) => self.sector_key_value(planet.get_start_sector().map(|s| s.key)),
            ("getLastSector", []) => self.sector_key_value(planet.get_last_sector(self.services.settings).map(|s| s.key)),
            ("hasGrid", []) => HostValue::Bool(planet.has_grid()),
            ("isLandable", []) => HostValue::Bool(planet.is_landable()),
            ("getOrbitAngle", []) => HostValue::Number(planet.get_orbit_angle(seconds()) as f64),
            ("getRotation", []) => HostValue::Number(planet.get_rotation(seconds()) as f64),
            _ => return Err(error(format!("No Planet.{name} overload for {} arguments", args.len()))),
        })
    }

    fn content_string(&self, value: &ContentValue) -> Result<String, HostError> {
        Ok(match value {
            ContentValue::Item(reference) => self.logic.world.items.resolve(reference).to_string(),
            ContentValue::Liquid(reference) => self.logic.world.liquids.resolve(reference).to_string(),
            ContentValue::Status(reference) => self.logic.units.status_effects.resolve(reference).to_string(),
            ContentValue::Block(_) | ContentValue::Unit(_) | ContentValue::Weather(_) | ContentValue::TeamEntry(_) => self.content_receiver(value)?.name.clone(),
            ContentValue::Other(key) => match key.content_type {
                ContentType::Bullet => format!("bullet#{}", key.id),
                ContentType::UnitCommand => self.logic.world.unit_commands[key.id as usize].name.clone(),
                ContentType::UnitStance => self.logic.world.unit_stances.all[key.id as usize].name.clone(),
                ContentType::Planet | ContentType::Sector => self.content_receiver(value)?.name.clone(),
                _ => return Err(error(format!("{} has no concrete native content body", key.content_type))),
            },
        })
    }
}

// This table is generated from the fixed upstream Java content field assignments.
fn builtin_id(kind: ContentType, field: &str) -> Option<ContentId> {
    match (kind, field) {
        (ContentType::Item, "beryllium") => Some(crate::content::Items::BERYLLIUM),
        (ContentType::Item, "blastCompound") => Some(crate::content::Items::BLAST_COMPOUND),
        (ContentType::Item, "carbide") => Some(crate::content::Items::CARBIDE),
        (ContentType::Item, "coal") => Some(crate::content::Items::COAL),
        (ContentType::Item, "copper") => Some(crate::content::Items::COPPER),
        (ContentType::Item, "dormantCyst") => Some(crate::content::Items::DORMANT_CYST),
        (ContentType::Item, "fissileMatter") => Some(crate::content::Items::FISSILE_MATTER),
        (ContentType::Item, "graphite") => Some(crate::content::Items::GRAPHITE),
        (ContentType::Item, "lead") => Some(crate::content::Items::LEAD),
        (ContentType::Item, "metaglass") => Some(crate::content::Items::METAGLASS),
        (ContentType::Item, "oxide") => Some(crate::content::Items::OXIDE),
        (ContentType::Item, "phaseFabric") => Some(crate::content::Items::PHASE_FABRIC),
        (ContentType::Item, "plastanium") => Some(crate::content::Items::PLASTANIUM),
        (ContentType::Item, "pyratite") => Some(crate::content::Items::PYRATITE),
        (ContentType::Item, "sand") => Some(crate::content::Items::SAND),
        (ContentType::Item, "scrap") => Some(crate::content::Items::SCRAP),
        (ContentType::Item, "silicon") => Some(crate::content::Items::SILICON),
        (ContentType::Item, "sporePod") => Some(crate::content::Items::SPORE_POD),
        (ContentType::Item, "surgeAlloy") => Some(crate::content::Items::SURGE_ALLOY),
        (ContentType::Item, "thorium") => Some(crate::content::Items::THORIUM),
        (ContentType::Item, "titanium") => Some(crate::content::Items::TITANIUM),
        (ContentType::Item, "tungsten") => Some(crate::content::Items::TUNGSTEN),
        (ContentType::Block, "additiveReconstructor") => Some(crate::content::Blocks::ADDITIVE_RECONSTRUCTOR),
        (ContentType::Block, "advancedLaunchPad") => Some(crate::content::Blocks::ADVANCED_LAUNCH_PAD),
        (ContentType::Block, "afflict") => Some(crate::content::Blocks::AFFLICT),
        (ContentType::Block, "air") => Some(crate::content::Blocks::AIR),
        (ContentType::Block, "airFactory") => Some(crate::content::Blocks::AIR_FACTORY),
        (ContentType::Block, "arc") => Some(crate::content::Blocks::ARC),
        (ContentType::Block, "arkyciteFloor") => Some(crate::content::Blocks::ARKYCITE_FLOOR),
        (ContentType::Block, "arkyicBoulder") => Some(crate::content::Blocks::ARKYIC_BOULDER),
        (ContentType::Block, "arkyicStone") => Some(crate::content::Blocks::ARKYIC_STONE),
        (ContentType::Block, "arkyicVent") => Some(crate::content::Blocks::ARKYIC_VENT),
        (ContentType::Block, "arkyicWall") => Some(crate::content::Blocks::ARKYIC_WALL),
        (ContentType::Block, "armoredConveyor") => Some(crate::content::Blocks::ARMORED_CONVEYOR),
        (ContentType::Block, "armoredDuct") => Some(crate::content::Blocks::ARMORED_DUCT),
        (ContentType::Block, "atmosphericConcentrator") => Some(crate::content::Blocks::ATMOSPHERIC_CONCENTRATOR),
        (ContentType::Block, "basalt") => Some(crate::content::Blocks::BASALT),
        (ContentType::Block, "basaltBoulder") => Some(crate::content::Blocks::BASALT_BOULDER),
        (ContentType::Block, "basaltVent") => Some(crate::content::Blocks::BASALT_VENT),
        (ContentType::Block, "basicAssemblerModule") => Some(crate::content::Blocks::BASIC_ASSEMBLER_MODULE),
        (ContentType::Block, "battery") => Some(crate::content::Blocks::BATTERY),
        (ContentType::Block, "batteryLarge") => Some(crate::content::Blocks::BATTERY_LARGE),
        (ContentType::Block, "beamLink") => Some(crate::content::Blocks::BEAM_LINK),
        (ContentType::Block, "beamNode") => Some(crate::content::Blocks::BEAM_NODE),
        (ContentType::Block, "beamTower") => Some(crate::content::Blocks::BEAM_TOWER),
        (ContentType::Block, "beryllicBoulder") => Some(crate::content::Blocks::BERYLLIC_BOULDER),
        (ContentType::Block, "beryllicStone") => Some(crate::content::Blocks::BERYLLIC_STONE),
        (ContentType::Block, "beryllicStoneWall") => Some(crate::content::Blocks::BERYLLIC_STONE_WALL),
        (ContentType::Block, "berylliumWall") => Some(crate::content::Blocks::BERYLLIUM_WALL),
        (ContentType::Block, "berylliumWallLarge") => Some(crate::content::Blocks::BERYLLIUM_WALL_LARGE),
        (ContentType::Block, "blastDoor") => Some(crate::content::Blocks::BLAST_DOOR),
        (ContentType::Block, "blastDrill") => Some(crate::content::Blocks::BLAST_DRILL),
        (ContentType::Block, "blastMixer") => Some(crate::content::Blocks::BLAST_MIXER),
        (ContentType::Block, "bluemat") => Some(crate::content::Blocks::BLUEMAT),
        (ContentType::Block, "boulder") => Some(crate::content::Blocks::BOULDER),
        (ContentType::Block, "breach") => Some(crate::content::Blocks::BREACH),
        (ContentType::Block, "bridgeConduit") => Some(crate::content::Blocks::BRIDGE_CONDUIT),
        (ContentType::Block, "buildTower") => Some(crate::content::Blocks::BUILD_TOWER),
        (ContentType::Block, "canvas") => Some(crate::content::Blocks::CANVAS),
        (ContentType::Block, "carbideCrucible") => Some(crate::content::Blocks::CARBIDE_CRUCIBLE),
        (ContentType::Block, "carbideWall") => Some(crate::content::Blocks::CARBIDE_WALL),
        (ContentType::Block, "carbideWallLarge") => Some(crate::content::Blocks::CARBIDE_WALL_LARGE),
        (ContentType::Block, "carbonBoulder") => Some(crate::content::Blocks::CARBON_BOULDER),
        (ContentType::Block, "carbonStone") => Some(crate::content::Blocks::CARBON_STONE),
        (ContentType::Block, "carbonVent") => Some(crate::content::Blocks::CARBON_VENT),
        (ContentType::Block, "carbonWall") => Some(crate::content::Blocks::CARBON_WALL),
        (ContentType::Block, "characterOverlayGray") => Some(crate::content::Blocks::CHARACTER_OVERLAY_GRAY),
        (ContentType::Block, "characterOverlayWhite") => Some(crate::content::Blocks::CHARACTER_OVERLAY_WHITE),
        (ContentType::Block, "charr") => Some(crate::content::Blocks::CHARR),
        (ContentType::Block, "chemicalCombustionChamber") => Some(crate::content::Blocks::CHEMICAL_COMBUSTION_CHAMBER),
        (ContentType::Block, "cliff") => Some(crate::content::Blocks::CLIFF),
        (ContentType::Block, "cliffCrusher") => Some(crate::content::Blocks::CLIFF_CRUSHER),
        (ContentType::Block, "coalCentrifuge") => Some(crate::content::Blocks::COAL_CENTRIFUGE),
        (ContentType::Block, "coloredFloor") => Some(crate::content::Blocks::COLORED_FLOOR),
        (ContentType::Block, "coloredWall") => Some(crate::content::Blocks::COLORED_WALL),
        (ContentType::Block, "combustionGenerator") => Some(crate::content::Blocks::COMBUSTION_GENERATOR),
        (ContentType::Block, "conduit") => Some(crate::content::Blocks::CONDUIT),
        (ContentType::Block, "constructor") => Some(crate::content::Blocks::CONSTRUCTOR),
        (ContentType::Block, "container") => Some(crate::content::Blocks::CONTAINER),
        (ContentType::Block, "conveyor") => Some(crate::content::Blocks::CONVEYOR),
        (ContentType::Block, "copperWall") => Some(crate::content::Blocks::COPPER_WALL),
        (ContentType::Block, "copperWallLarge") => Some(crate::content::Blocks::COPPER_WALL_LARGE),
        (ContentType::Block, "coreAcropolis") => Some(crate::content::Blocks::CORE_ACROPOLIS),
        (ContentType::Block, "coreBastion") => Some(crate::content::Blocks::CORE_BASTION),
        (ContentType::Block, "coreCitadel") => Some(crate::content::Blocks::CORE_CITADEL),
        (ContentType::Block, "coreFoundation") => Some(crate::content::Blocks::CORE_FOUNDATION),
        (ContentType::Block, "coreNucleus") => Some(crate::content::Blocks::CORE_NUCLEUS),
        (ContentType::Block, "coreShard") => Some(crate::content::Blocks::CORE_SHARD),
        (ContentType::Block, "coreZone") => Some(crate::content::Blocks::CORE_ZONE),
        (ContentType::Block, "craters") => Some(crate::content::Blocks::CRATERS),
        (ContentType::Block, "cruxRuneOverlay") => Some(crate::content::Blocks::CRUX_RUNE_OVERLAY),
        (ContentType::Block, "cryofluid") => Some(crate::content::Blocks::CRYOFLUID),
        (ContentType::Block, "cryofluidMixer") => Some(crate::content::Blocks::CRYOFLUID_MIXER),
        (ContentType::Block, "crystalBlocks") => Some(crate::content::Blocks::CRYSTAL_BLOCKS),
        (ContentType::Block, "crystalCluster") => Some(crate::content::Blocks::CRYSTAL_CLUSTER),
        (ContentType::Block, "crystalFloor") => Some(crate::content::Blocks::CRYSTAL_FLOOR),
        (ContentType::Block, "crystalOrbs") => Some(crate::content::Blocks::CRYSTAL_ORBS),
        (ContentType::Block, "crystallineBoulder") => Some(crate::content::Blocks::CRYSTALLINE_BOULDER),
        (ContentType::Block, "crystallineStone") => Some(crate::content::Blocks::CRYSTALLINE_STONE),
        (ContentType::Block, "crystallineStoneWall") => Some(crate::content::Blocks::CRYSTALLINE_STONE_WALL),
        (ContentType::Block, "crystallineVent") => Some(crate::content::Blocks::CRYSTALLINE_VENT),
        (ContentType::Block, "cultivator") => Some(crate::content::Blocks::CULTIVATOR),
        (ContentType::Block, "cyanogenSynthesizer") => Some(crate::content::Blocks::CYANOGEN_SYNTHESIZER),
        (ContentType::Block, "cyclone") => Some(crate::content::Blocks::CYCLONE),
        (ContentType::Block, "dacite") => Some(crate::content::Blocks::DACITE),
        (ContentType::Block, "daciteBoulder") => Some(crate::content::Blocks::DACITE_BOULDER),
        (ContentType::Block, "daciteWall") => Some(crate::content::Blocks::DACITE_WALL),
        (ContentType::Block, "darkMetal") => Some(crate::content::Blocks::DARK_METAL),
        (ContentType::Block, "darkPanel1") => Some(crate::content::Blocks::DARK_PANEL1),
        (ContentType::Block, "darkPanel2") => Some(crate::content::Blocks::DARK_PANEL2),
        (ContentType::Block, "darkPanel3") => Some(crate::content::Blocks::DARK_PANEL3),
        (ContentType::Block, "darkPanel4") => Some(crate::content::Blocks::DARK_PANEL4),
        (ContentType::Block, "darkPanel5") => Some(crate::content::Blocks::DARK_PANEL5),
        (ContentType::Block, "darkPanel6") => Some(crate::content::Blocks::DARK_PANEL6),
        (ContentType::Block, "darksand") => Some(crate::content::Blocks::DARKSAND),
        (ContentType::Block, "darksandTaintedWater") => Some(crate::content::Blocks::DARKSAND_TAINTED_WATER),
        (ContentType::Block, "darksandWater") => Some(crate::content::Blocks::DARKSAND_WATER),
        (ContentType::Block, "deconstructor") => Some(crate::content::Blocks::DECONSTRUCTOR),
        (ContentType::Block, "deepTaintedWater") => Some(crate::content::Blocks::DEEP_TAINTED_WATER),
        (ContentType::Block, "deepwater") => Some(crate::content::Blocks::DEEPWATER),
        (ContentType::Block, "denseRedStone") => Some(crate::content::Blocks::DENSE_RED_STONE),
        (ContentType::Block, "differentialGenerator") => Some(crate::content::Blocks::DIFFERENTIAL_GENERATOR),
        (ContentType::Block, "diffuse") => Some(crate::content::Blocks::DIFFUSE),
        (ContentType::Block, "diode") => Some(crate::content::Blocks::DIODE),
        (ContentType::Block, "dirt") => Some(crate::content::Blocks::DIRT),
        (ContentType::Block, "dirtWall") => Some(crate::content::Blocks::DIRT_WALL),
        (ContentType::Block, "disassembler") => Some(crate::content::Blocks::DISASSEMBLER),
        (ContentType::Block, "disperse") => Some(crate::content::Blocks::DISPERSE),
        (ContentType::Block, "distributor") => Some(crate::content::Blocks::DISTRIBUTOR),
        (ContentType::Block, "door") => Some(crate::content::Blocks::DOOR),
        (ContentType::Block, "doorLarge") => Some(crate::content::Blocks::DOOR_LARGE),
        (ContentType::Block, "duct") => Some(crate::content::Blocks::DUCT),
        (ContentType::Block, "ductBridge") => Some(crate::content::Blocks::DUCT_BRIDGE),
        (ContentType::Block, "ductRouter") => Some(crate::content::Blocks::DUCT_ROUTER),
        (ContentType::Block, "ductUnloader") => Some(crate::content::Blocks::DUCT_UNLOADER),
        (ContentType::Block, "duneWall") => Some(crate::content::Blocks::DUNE_WALL),
        (ContentType::Block, "duo") => Some(crate::content::Blocks::DUO),
        (ContentType::Block, "electricHeater") => Some(crate::content::Blocks::ELECTRIC_HEATER),
        (ContentType::Block, "electrolyzer") => Some(crate::content::Blocks::ELECTROLYZER),
        (ContentType::Block, "empty") => Some(crate::content::Blocks::EMPTY),
        (ContentType::Block, "eruptionDrill") => Some(crate::content::Blocks::ERUPTION_DRILL),
        (ContentType::Block, "exponentialReconstructor") => Some(crate::content::Blocks::EXPONENTIAL_RECONSTRUCTOR),
        (ContentType::Block, "ferricBoulder") => Some(crate::content::Blocks::FERRIC_BOULDER),
        (ContentType::Block, "ferricCraters") => Some(crate::content::Blocks::FERRIC_CRATERS),
        (ContentType::Block, "ferricStone") => Some(crate::content::Blocks::FERRIC_STONE),
        (ContentType::Block, "ferricStoneWall") => Some(crate::content::Blocks::FERRIC_STONE_WALL),
        (ContentType::Block, "fluxReactor") => Some(crate::content::Blocks::FLUX_REACTOR),
        (ContentType::Block, "forceProjector") => Some(crate::content::Blocks::FORCE_PROJECTOR),
        (ContentType::Block, "foreshadow") => Some(crate::content::Blocks::FORESHADOW),
        (ContentType::Block, "fuse") => Some(crate::content::Blocks::FUSE),
        (ContentType::Block, "graphitePress") => Some(crate::content::Blocks::GRAPHITE_PRESS),
        (ContentType::Block, "graphiticWall") => Some(crate::content::Blocks::GRAPHITIC_WALL),
        (ContentType::Block, "grass") => Some(crate::content::Blocks::GRASS),
        (ContentType::Block, "groundFactory") => Some(crate::content::Blocks::GROUND_FACTORY),
        (ContentType::Block, "hail") => Some(crate::content::Blocks::HAIL),
        (ContentType::Block, "heatReactor") => Some(crate::content::Blocks::HEAT_REACTOR),
        (ContentType::Block, "heatRedirector") => Some(crate::content::Blocks::HEAT_REDIRECTOR),
        (ContentType::Block, "heatRouter") => Some(crate::content::Blocks::HEAT_ROUTER),
        (ContentType::Block, "heatSource") => Some(crate::content::Blocks::HEAT_SOURCE),
        (ContentType::Block, "hotrock") => Some(crate::content::Blocks::HOTROCK),
        (ContentType::Block, "hyperProcessor") => Some(crate::content::Blocks::HYPER_PROCESSOR),
        (ContentType::Block, "ice") => Some(crate::content::Blocks::ICE),
        (ContentType::Block, "iceSnow") => Some(crate::content::Blocks::ICE_SNOW),
        (ContentType::Block, "iceWall") => Some(crate::content::Blocks::ICE_WALL),
        (ContentType::Block, "illuminator") => Some(crate::content::Blocks::ILLUMINATOR),
        (ContentType::Block, "impactDrill") => Some(crate::content::Blocks::IMPACT_DRILL),
        (ContentType::Block, "impactReactor") => Some(crate::content::Blocks::IMPACT_REACTOR),
        (ContentType::Block, "impulsePump") => Some(crate::content::Blocks::IMPULSE_PUMP),
        (ContentType::Block, "incinerator") => Some(crate::content::Blocks::INCINERATOR),
        (ContentType::Block, "interplanetaryAccelerator") => Some(crate::content::Blocks::INTERPLANETARY_ACCELERATOR),
        (ContentType::Block, "invertedSorter") => Some(crate::content::Blocks::INVERTED_SORTER),
        (ContentType::Block, "itemBridge") => Some(crate::content::Blocks::ITEM_BRIDGE),
        (ContentType::Block, "itemSource") => Some(crate::content::Blocks::ITEM_SOURCE),
        (ContentType::Block, "itemVoid") => Some(crate::content::Blocks::ITEM_VOID),
        (ContentType::Block, "junction") => Some(crate::content::Blocks::JUNCTION),
        (ContentType::Block, "kiln") => Some(crate::content::Blocks::KILN),
        (ContentType::Block, "lancer") => Some(crate::content::Blocks::LANCER),
        (ContentType::Block, "landingPad") => Some(crate::content::Blocks::LANDING_PAD),
        (ContentType::Block, "largeCanvas") => Some(crate::content::Blocks::LARGE_CANVAS),
        (ContentType::Block, "largeCliffCrusher") => Some(crate::content::Blocks::LARGE_CLIFF_CRUSHER),
        (ContentType::Block, "largeConstructor") => Some(crate::content::Blocks::LARGE_CONSTRUCTOR),
        (ContentType::Block, "largeLogicDisplay") => Some(crate::content::Blocks::LARGE_LOGIC_DISPLAY),
        (ContentType::Block, "largePayloadMassDriver") => Some(crate::content::Blocks::LARGE_PAYLOAD_MASS_DRIVER),
        (ContentType::Block, "largePlasmaBore") => Some(crate::content::Blocks::LARGE_PLASMA_BORE),
        (ContentType::Block, "largeShieldProjector") => Some(crate::content::Blocks::LARGE_SHIELD_PROJECTOR),
        (ContentType::Block, "largeSolarPanel") => Some(crate::content::Blocks::LARGE_SOLAR_PANEL),
        (ContentType::Block, "laserDrill") => Some(crate::content::Blocks::LASER_DRILL),
        (ContentType::Block, "launchPad") => Some(crate::content::Blocks::LAUNCH_PAD),
        (ContentType::Block, "liquidContainer") => Some(crate::content::Blocks::LIQUID_CONTAINER),
        (ContentType::Block, "liquidJunction") => Some(crate::content::Blocks::LIQUID_JUNCTION),
        (ContentType::Block, "liquidRouter") => Some(crate::content::Blocks::LIQUID_ROUTER),
        (ContentType::Block, "liquidSource") => Some(crate::content::Blocks::LIQUID_SOURCE),
        (ContentType::Block, "liquidTank") => Some(crate::content::Blocks::LIQUID_TANK),
        (ContentType::Block, "liquidVoid") => Some(crate::content::Blocks::LIQUID_VOID),
        (ContentType::Block, "logicDisplay") => Some(crate::content::Blocks::LOGIC_DISPLAY),
        (ContentType::Block, "logicProcessor") => Some(crate::content::Blocks::LOGIC_PROCESSOR),
        (ContentType::Block, "lustre") => Some(crate::content::Blocks::LUSTRE),
        (ContentType::Block, "magmarock") => Some(crate::content::Blocks::MAGMAROCK),
        (ContentType::Block, "malign") => Some(crate::content::Blocks::MALIGN),
        (ContentType::Block, "massDriver") => Some(crate::content::Blocks::MASS_DRIVER),
        (ContentType::Block, "mechAssembler") => Some(crate::content::Blocks::MECH_ASSEMBLER),
        (ContentType::Block, "mechFabricator") => Some(crate::content::Blocks::MECH_FABRICATOR),
        (ContentType::Block, "mechRefabricator") => Some(crate::content::Blocks::MECH_REFABRICATOR),
        (ContentType::Block, "mechanicalDrill") => Some(crate::content::Blocks::MECHANICAL_DRILL),
        (ContentType::Block, "mechanicalPump") => Some(crate::content::Blocks::MECHANICAL_PUMP),
        (ContentType::Block, "meltdown") => Some(crate::content::Blocks::MELTDOWN),
        (ContentType::Block, "melter") => Some(crate::content::Blocks::MELTER),
        (ContentType::Block, "memoryBank") => Some(crate::content::Blocks::MEMORY_BANK),
        (ContentType::Block, "memoryCell") => Some(crate::content::Blocks::MEMORY_CELL),
        (ContentType::Block, "mendProjector") => Some(crate::content::Blocks::MEND_PROJECTOR),
        (ContentType::Block, "mender") => Some(crate::content::Blocks::MENDER),
        (ContentType::Block, "message") => Some(crate::content::Blocks::MESSAGE),
        (ContentType::Block, "metalFloor") => Some(crate::content::Blocks::METAL_FLOOR),
        (ContentType::Block, "metalFloor2") => Some(crate::content::Blocks::METAL_FLOOR2),
        (ContentType::Block, "metalFloor3") => Some(crate::content::Blocks::METAL_FLOOR3),
        (ContentType::Block, "metalFloor4") => Some(crate::content::Blocks::METAL_FLOOR4),
        (ContentType::Block, "metalFloor5") => Some(crate::content::Blocks::METAL_FLOOR5),
        (ContentType::Block, "metalFloorDamaged") => Some(crate::content::Blocks::METAL_FLOOR_DAMAGED),
        (ContentType::Block, "metalTiles1") => Some(crate::content::Blocks::METAL_TILES1),
        (ContentType::Block, "metalTiles10") => Some(crate::content::Blocks::METAL_TILES10),
        (ContentType::Block, "metalTiles11") => Some(crate::content::Blocks::METAL_TILES11),
        (ContentType::Block, "metalTiles12") => Some(crate::content::Blocks::METAL_TILES12),
        (ContentType::Block, "metalTiles13") => Some(crate::content::Blocks::METAL_TILES13),
        (ContentType::Block, "metalTiles2") => Some(crate::content::Blocks::METAL_TILES2),
        (ContentType::Block, "metalTiles3") => Some(crate::content::Blocks::METAL_TILES3),
        (ContentType::Block, "metalTiles4") => Some(crate::content::Blocks::METAL_TILES4),
        (ContentType::Block, "metalTiles5") => Some(crate::content::Blocks::METAL_TILES5),
        (ContentType::Block, "metalTiles6") => Some(crate::content::Blocks::METAL_TILES6),
        (ContentType::Block, "metalTiles7") => Some(crate::content::Blocks::METAL_TILES7),
        (ContentType::Block, "metalTiles8") => Some(crate::content::Blocks::METAL_TILES8),
        (ContentType::Block, "metalTiles9") => Some(crate::content::Blocks::METAL_TILES9),
        (ContentType::Block, "metalWall1") => Some(crate::content::Blocks::METAL_WALL1),
        (ContentType::Block, "metalWall2") => Some(crate::content::Blocks::METAL_WALL2),
        (ContentType::Block, "metalWall3") => Some(crate::content::Blocks::METAL_WALL3),
        (ContentType::Block, "microProcessor") => Some(crate::content::Blocks::MICRO_PROCESSOR),
        (ContentType::Block, "moss") => Some(crate::content::Blocks::MOSS),
        (ContentType::Block, "mud") => Some(crate::content::Blocks::MUD),
        (ContentType::Block, "multiPress") => Some(crate::content::Blocks::MULTI_PRESS),
        (ContentType::Block, "multiplicativeReconstructor") => Some(crate::content::Blocks::MULTIPLICATIVE_RECONSTRUCTOR),
        (ContentType::Block, "navalFactory") => Some(crate::content::Blocks::NAVAL_FACTORY),
        (ContentType::Block, "neoplasiaReactor") => Some(crate::content::Blocks::NEOPLASIA_REACTOR),
        (ContentType::Block, "oilExtractor") => Some(crate::content::Blocks::OIL_EXTRACTOR),
        (ContentType::Block, "oreBeryllium") => Some(crate::content::Blocks::ORE_BERYLLIUM),
        (ContentType::Block, "oreCoal") => Some(crate::content::Blocks::ORE_COAL),
        (ContentType::Block, "oreCopper") => Some(crate::content::Blocks::ORE_COPPER),
        (ContentType::Block, "oreCrystalThorium") => Some(crate::content::Blocks::ORE_CRYSTAL_THORIUM),
        (ContentType::Block, "oreLead") => Some(crate::content::Blocks::ORE_LEAD),
        (ContentType::Block, "oreScrap") => Some(crate::content::Blocks::ORE_SCRAP),
        (ContentType::Block, "oreThorium") => Some(crate::content::Blocks::ORE_THORIUM),
        (ContentType::Block, "oreTitanium") => Some(crate::content::Blocks::ORE_TITANIUM),
        (ContentType::Block, "oreTungsten") => Some(crate::content::Blocks::ORE_TUNGSTEN),
        (ContentType::Block, "overdriveDome") => Some(crate::content::Blocks::OVERDRIVE_DOME),
        (ContentType::Block, "overdriveProjector") => Some(crate::content::Blocks::OVERDRIVE_PROJECTOR),
        (ContentType::Block, "overflowDuct") => Some(crate::content::Blocks::OVERFLOW_DUCT),
        (ContentType::Block, "overflowGate") => Some(crate::content::Blocks::OVERFLOW_GATE),
        (ContentType::Block, "oxidationChamber") => Some(crate::content::Blocks::OXIDATION_CHAMBER),
        (ContentType::Block, "parallax") => Some(crate::content::Blocks::PARALLAX),
        (ContentType::Block, "payloadConveyor") => Some(crate::content::Blocks::PAYLOAD_CONVEYOR),
        (ContentType::Block, "payloadLoader") => Some(crate::content::Blocks::PAYLOAD_LOADER),
        (ContentType::Block, "payloadMassDriver") => Some(crate::content::Blocks::PAYLOAD_MASS_DRIVER),
        (ContentType::Block, "payloadRouter") => Some(crate::content::Blocks::PAYLOAD_ROUTER),
        (ContentType::Block, "payloadSource") => Some(crate::content::Blocks::PAYLOAD_SOURCE),
        (ContentType::Block, "payloadUnloader") => Some(crate::content::Blocks::PAYLOAD_UNLOADER),
        (ContentType::Block, "payloadVoid") => Some(crate::content::Blocks::PAYLOAD_VOID),
        (ContentType::Block, "pebbles") => Some(crate::content::Blocks::PEBBLES),
        (ContentType::Block, "phaseConduit") => Some(crate::content::Blocks::PHASE_CONDUIT),
        (ContentType::Block, "phaseConveyor") => Some(crate::content::Blocks::PHASE_CONVEYOR),
        (ContentType::Block, "phaseHeater") => Some(crate::content::Blocks::PHASE_HEATER),
        (ContentType::Block, "phaseSynthesizer") => Some(crate::content::Blocks::PHASE_SYNTHESIZER),
        (ContentType::Block, "phaseWall") => Some(crate::content::Blocks::PHASE_WALL),
        (ContentType::Block, "phaseWallLarge") => Some(crate::content::Blocks::PHASE_WALL_LARGE),
        (ContentType::Block, "phaseWeaver") => Some(crate::content::Blocks::PHASE_WEAVER),
        (ContentType::Block, "pine") => Some(crate::content::Blocks::PINE),
        (ContentType::Block, "plasmaBore") => Some(crate::content::Blocks::PLASMA_BORE),
        (ContentType::Block, "plastaniumCompressor") => Some(crate::content::Blocks::PLASTANIUM_COMPRESSOR),
        (ContentType::Block, "plastaniumConveyor") => Some(crate::content::Blocks::PLASTANIUM_CONVEYOR),
        (ContentType::Block, "plastaniumWall") => Some(crate::content::Blocks::PLASTANIUM_WALL),
        (ContentType::Block, "plastaniumWallLarge") => Some(crate::content::Blocks::PLASTANIUM_WALL_LARGE),
        (ContentType::Block, "platedConduit") => Some(crate::content::Blocks::PLATED_CONDUIT),
        (ContentType::Block, "pneumaticDrill") => Some(crate::content::Blocks::PNEUMATIC_DRILL),
        (ContentType::Block, "powerNode") => Some(crate::content::Blocks::POWER_NODE),
        (ContentType::Block, "powerNodeLarge") => Some(crate::content::Blocks::POWER_NODE_LARGE),
        (ContentType::Block, "powerSource") => Some(crate::content::Blocks::POWER_SOURCE),
        (ContentType::Block, "powerVoid") => Some(crate::content::Blocks::POWER_VOID),
        (ContentType::Block, "primeRefabricator") => Some(crate::content::Blocks::PRIME_REFABRICATOR),
        (ContentType::Block, "pulseConduit") => Some(crate::content::Blocks::PULSE_CONDUIT),
        (ContentType::Block, "pulverizer") => Some(crate::content::Blocks::PULVERIZER),
        (ContentType::Block, "purbush") => Some(crate::content::Blocks::PURBUSH),
        (ContentType::Block, "pyratiteMixer") => Some(crate::content::Blocks::PYRATITE_MIXER),
        (ContentType::Block, "pyrolysisGenerator") => Some(crate::content::Blocks::PYROLYSIS_GENERATOR),
        (ContentType::Block, "radar") => Some(crate::content::Blocks::RADAR),
        (ContentType::Block, "redDiamondWall") => Some(crate::content::Blocks::RED_DIAMOND_WALL),
        (ContentType::Block, "redIce") => Some(crate::content::Blocks::RED_ICE),
        (ContentType::Block, "redIceBoulder") => Some(crate::content::Blocks::RED_ICE_BOULDER),
        (ContentType::Block, "redIceWall") => Some(crate::content::Blocks::RED_ICE_WALL),
        (ContentType::Block, "redStone") => Some(crate::content::Blocks::RED_STONE),
        (ContentType::Block, "redStoneBoulder") => Some(crate::content::Blocks::RED_STONE_BOULDER),
        (ContentType::Block, "redStoneVent") => Some(crate::content::Blocks::RED_STONE_VENT),
        (ContentType::Block, "redStoneWall") => Some(crate::content::Blocks::RED_STONE_WALL),
        (ContentType::Block, "redmat") => Some(crate::content::Blocks::REDMAT),
        (ContentType::Block, "redweed") => Some(crate::content::Blocks::REDWEED),
        (ContentType::Block, "regenProjector") => Some(crate::content::Blocks::REGEN_PROJECTOR),
        (ContentType::Block, "regolith") => Some(crate::content::Blocks::REGOLITH),
        (ContentType::Block, "regolithWall") => Some(crate::content::Blocks::REGOLITH_WALL),
        (ContentType::Block, "reinforcedBridgeConduit") => Some(crate::content::Blocks::REINFORCED_BRIDGE_CONDUIT),
        (ContentType::Block, "reinforcedConduit") => Some(crate::content::Blocks::REINFORCED_CONDUIT),
        (ContentType::Block, "reinforcedContainer") => Some(crate::content::Blocks::REINFORCED_CONTAINER),
        (ContentType::Block, "reinforcedLiquidContainer") => Some(crate::content::Blocks::REINFORCED_LIQUID_CONTAINER),
        (ContentType::Block, "reinforcedLiquidJunction") => Some(crate::content::Blocks::REINFORCED_LIQUID_JUNCTION),
        (ContentType::Block, "reinforcedLiquidRouter") => Some(crate::content::Blocks::REINFORCED_LIQUID_ROUTER),
        (ContentType::Block, "reinforcedLiquidTank") => Some(crate::content::Blocks::REINFORCED_LIQUID_TANK),
        (ContentType::Block, "reinforcedMessage") => Some(crate::content::Blocks::REINFORCED_MESSAGE),
        (ContentType::Block, "reinforcedPayloadConveyor") => Some(crate::content::Blocks::REINFORCED_PAYLOAD_CONVEYOR),
        (ContentType::Block, "reinforcedPayloadRouter") => Some(crate::content::Blocks::REINFORCED_PAYLOAD_ROUTER),
        (ContentType::Block, "reinforcedPump") => Some(crate::content::Blocks::REINFORCED_PUMP),
        (ContentType::Block, "reinforcedSurgeWall") => Some(crate::content::Blocks::REINFORCED_SURGE_WALL),
        (ContentType::Block, "reinforcedSurgeWallLarge") => Some(crate::content::Blocks::REINFORCED_SURGE_WALL_LARGE),
        (ContentType::Block, "reinforcedVault") => Some(crate::content::Blocks::REINFORCED_VAULT),
        (ContentType::Block, "removeOre") => Some(crate::content::Blocks::REMOVE_ORE),
        (ContentType::Block, "removeWall") => Some(crate::content::Blocks::REMOVE_WALL),
        (ContentType::Block, "repairPoint") => Some(crate::content::Blocks::REPAIR_POINT),
        (ContentType::Block, "repairTurret") => Some(crate::content::Blocks::REPAIR_TURRET),
        (ContentType::Block, "rhyolite") => Some(crate::content::Blocks::RHYOLITE),
        (ContentType::Block, "rhyoliteBoulder") => Some(crate::content::Blocks::RHYOLITE_BOULDER),
        (ContentType::Block, "rhyoliteCrater") => Some(crate::content::Blocks::RHYOLITE_CRATER),
        (ContentType::Block, "rhyoliteVent") => Some(crate::content::Blocks::RHYOLITE_VENT),
        (ContentType::Block, "rhyoliteWall") => Some(crate::content::Blocks::RHYOLITE_WALL),
        (ContentType::Block, "ripple") => Some(crate::content::Blocks::RIPPLE),
        (ContentType::Block, "rotaryPump") => Some(crate::content::Blocks::ROTARY_PUMP),
        (ContentType::Block, "roughRhyolite") => Some(crate::content::Blocks::ROUGH_RHYOLITE),
        (ContentType::Block, "router") => Some(crate::content::Blocks::ROUTER),
        (ContentType::Block, "rtgGenerator") => Some(crate::content::Blocks::RTG_GENERATOR),
        (ContentType::Block, "runeOverlay") => Some(crate::content::Blocks::RUNE_OVERLAY),
        (ContentType::Block, "salt") => Some(crate::content::Blocks::SALT),
        (ContentType::Block, "saltWall") => Some(crate::content::Blocks::SALT_WALL),
        (ContentType::Block, "salvo") => Some(crate::content::Blocks::SALVO),
        (ContentType::Block, "sand") => Some(crate::content::Blocks::SAND),
        (ContentType::Block, "sandBoulder") => Some(crate::content::Blocks::SAND_BOULDER),
        (ContentType::Block, "sandWall") => Some(crate::content::Blocks::SAND_WALL),
        (ContentType::Block, "sandWater") => Some(crate::content::Blocks::SAND_WATER),
        (ContentType::Block, "scathe") => Some(crate::content::Blocks::SCATHE),
        (ContentType::Block, "scatter") => Some(crate::content::Blocks::SCATTER),
        (ContentType::Block, "scorch") => Some(crate::content::Blocks::SCORCH),
        (ContentType::Block, "scrapWall") => Some(crate::content::Blocks::SCRAP_WALL),
        (ContentType::Block, "scrapWallGigantic") => Some(crate::content::Blocks::SCRAP_WALL_GIGANTIC),
        (ContentType::Block, "scrapWallHuge") => Some(crate::content::Blocks::SCRAP_WALL_HUGE),
        (ContentType::Block, "scrapWallLarge") => Some(crate::content::Blocks::SCRAP_WALL_LARGE),
        (ContentType::Block, "segment") => Some(crate::content::Blocks::SEGMENT),
        (ContentType::Block, "separator") => Some(crate::content::Blocks::SEPARATOR),
        (ContentType::Block, "shale") => Some(crate::content::Blocks::SHALE),
        (ContentType::Block, "shaleBoulder") => Some(crate::content::Blocks::SHALE_BOULDER),
        (ContentType::Block, "shaleWall") => Some(crate::content::Blocks::SHALE_WALL),
        (ContentType::Block, "shieldProjector") => Some(crate::content::Blocks::SHIELD_PROJECTOR),
        (ContentType::Block, "shieldedWall") => Some(crate::content::Blocks::SHIELDED_WALL),
        (ContentType::Block, "shipAssembler") => Some(crate::content::Blocks::SHIP_ASSEMBLER),
        (ContentType::Block, "shipFabricator") => Some(crate::content::Blocks::SHIP_FABRICATOR),
        (ContentType::Block, "shipRefabricator") => Some(crate::content::Blocks::SHIP_REFABRICATOR),
        (ContentType::Block, "shockMine") => Some(crate::content::Blocks::SHOCK_MINE),
        (ContentType::Block, "shockwaveTower") => Some(crate::content::Blocks::SHOCKWAVE_TOWER),
        (ContentType::Block, "shrubs") => Some(crate::content::Blocks::SHRUBS),
        (ContentType::Block, "siliconArcFurnace") => Some(crate::content::Blocks::SILICON_ARC_FURNACE),
        (ContentType::Block, "siliconCrucible") => Some(crate::content::Blocks::SILICON_CRUCIBLE),
        (ContentType::Block, "siliconSmelter") => Some(crate::content::Blocks::SILICON_SMELTER),
        (ContentType::Block, "slag") => Some(crate::content::Blocks::SLAG),
        (ContentType::Block, "slagCentrifuge") => Some(crate::content::Blocks::SLAG_CENTRIFUGE),
        (ContentType::Block, "slagHeater") => Some(crate::content::Blocks::SLAG_HEATER),
        (ContentType::Block, "slagIncinerator") => Some(crate::content::Blocks::SLAG_INCINERATOR),
        (ContentType::Block, "smallDeconstructor") => Some(crate::content::Blocks::SMALL_DECONSTRUCTOR),
        (ContentType::Block, "smallHeatRedirector") => Some(crate::content::Blocks::SMALL_HEAT_REDIRECTOR),
        (ContentType::Block, "smite") => Some(crate::content::Blocks::SMITE),
        (ContentType::Block, "snow") => Some(crate::content::Blocks::SNOW),
        (ContentType::Block, "snowBoulder") => Some(crate::content::Blocks::SNOW_BOULDER),
        (ContentType::Block, "snowPine") => Some(crate::content::Blocks::SNOW_PINE),
        (ContentType::Block, "snowWall") => Some(crate::content::Blocks::SNOW_WALL),
        (ContentType::Block, "solarPanel") => Some(crate::content::Blocks::SOLAR_PANEL),
        (ContentType::Block, "sorter") => Some(crate::content::Blocks::SORTER),
        (ContentType::Block, "space") => Some(crate::content::Blocks::SPACE),
        (ContentType::Block, "spawn") => Some(crate::content::Blocks::SPAWN),
        (ContentType::Block, "spectre") => Some(crate::content::Blocks::SPECTRE),
        (ContentType::Block, "sporeCluster") => Some(crate::content::Blocks::SPORE_CLUSTER),
        (ContentType::Block, "sporeMoss") => Some(crate::content::Blocks::SPORE_MOSS),
        (ContentType::Block, "sporePine") => Some(crate::content::Blocks::SPORE_PINE),
        (ContentType::Block, "sporePress") => Some(crate::content::Blocks::SPORE_PRESS),
        (ContentType::Block, "sporeWall") => Some(crate::content::Blocks::SPORE_WALL),
        (ContentType::Block, "steamGenerator") => Some(crate::content::Blocks::STEAM_GENERATOR),
        (ContentType::Block, "stone") => Some(crate::content::Blocks::STONE),
        (ContentType::Block, "stoneVent") => Some(crate::content::Blocks::STONE_VENT),
        (ContentType::Block, "stoneWall") => Some(crate::content::Blocks::STONE_WALL),
        (ContentType::Block, "sublimate") => Some(crate::content::Blocks::SUBLIMATE),
        (ContentType::Block, "surgeConveyor") => Some(crate::content::Blocks::SURGE_CONVEYOR),
        (ContentType::Block, "surgeCrucible") => Some(crate::content::Blocks::SURGE_CRUCIBLE),
        (ContentType::Block, "surgeRouter") => Some(crate::content::Blocks::SURGE_ROUTER),
        (ContentType::Block, "surgeSmelter") => Some(crate::content::Blocks::SURGE_SMELTER),
        (ContentType::Block, "surgeTower") => Some(crate::content::Blocks::SURGE_TOWER),
        (ContentType::Block, "surgeWall") => Some(crate::content::Blocks::SURGE_WALL),
        (ContentType::Block, "surgeWallLarge") => Some(crate::content::Blocks::SURGE_WALL_LARGE),
        (ContentType::Block, "swarmer") => Some(crate::content::Blocks::SWARMER),
        (ContentType::Block, "switchBlock") => Some(crate::content::Blocks::SWITCH_BLOCK),
        (ContentType::Block, "taintedWater") => Some(crate::content::Blocks::TAINTED_WATER),
        (ContentType::Block, "tankAssembler") => Some(crate::content::Blocks::TANK_ASSEMBLER),
        (ContentType::Block, "tankFabricator") => Some(crate::content::Blocks::TANK_FABRICATOR),
        (ContentType::Block, "tankRefabricator") => Some(crate::content::Blocks::TANK_REFABRICATOR),
        (ContentType::Block, "tar") => Some(crate::content::Blocks::TAR),
        (ContentType::Block, "targetDummy") => Some(crate::content::Blocks::TARGET_DUMMY),
        (ContentType::Block, "tendrils") => Some(crate::content::Blocks::TENDRILS),
        (ContentType::Block, "tetrativeReconstructor") => Some(crate::content::Blocks::TETRATIVE_RECONSTRUCTOR),
        (ContentType::Block, "thermalGenerator") => Some(crate::content::Blocks::THERMAL_GENERATOR),
        (ContentType::Block, "thoriumReactor") => Some(crate::content::Blocks::THORIUM_REACTOR),
        (ContentType::Block, "thoriumWall") => Some(crate::content::Blocks::THORIUM_WALL),
        (ContentType::Block, "thoriumWallLarge") => Some(crate::content::Blocks::THORIUM_WALL_LARGE),
        (ContentType::Block, "thruster") => Some(crate::content::Blocks::THRUSTER),
        (ContentType::Block, "tileLogicDisplay") => Some(crate::content::Blocks::TILE_LOGIC_DISPLAY),
        (ContentType::Block, "titan") => Some(crate::content::Blocks::TITAN),
        (ContentType::Block, "titaniumConveyor") => Some(crate::content::Blocks::TITANIUM_CONVEYOR),
        (ContentType::Block, "titaniumWall") => Some(crate::content::Blocks::TITANIUM_WALL),
        (ContentType::Block, "titaniumWallLarge") => Some(crate::content::Blocks::TITANIUM_WALL_LARGE),
        (ContentType::Block, "tsunami") => Some(crate::content::Blocks::TSUNAMI),
        (ContentType::Block, "tungstenWall") => Some(crate::content::Blocks::TUNGSTEN_WALL),
        (ContentType::Block, "tungstenWallLarge") => Some(crate::content::Blocks::TUNGSTEN_WALL_LARGE),
        (ContentType::Block, "turbineCondenser") => Some(crate::content::Blocks::TURBINE_CONDENSER),
        (ContentType::Block, "underflowDuct") => Some(crate::content::Blocks::UNDERFLOW_DUCT),
        (ContentType::Block, "underflowGate") => Some(crate::content::Blocks::UNDERFLOW_GATE),
        (ContentType::Block, "unitCargoLoader") => Some(crate::content::Blocks::UNIT_CARGO_LOADER),
        (ContentType::Block, "unitCargoUnloadPoint") => Some(crate::content::Blocks::UNIT_CARGO_UNLOAD_POINT),
        (ContentType::Block, "unitRepairTower") => Some(crate::content::Blocks::UNIT_REPAIR_TOWER),
        (ContentType::Block, "unloader") => Some(crate::content::Blocks::UNLOADER),
        (ContentType::Block, "vault") => Some(crate::content::Blocks::VAULT),
        (ContentType::Block, "ventCondenser") => Some(crate::content::Blocks::VENT_CONDENSER),
        (ContentType::Block, "vibrantCrystalCluster") => Some(crate::content::Blocks::VIBRANT_CRYSTAL_CLUSTER),
        (ContentType::Block, "wallOreBeryllium") => Some(crate::content::Blocks::WALL_ORE_BERYLLIUM),
        (ContentType::Block, "wallOreGraphite") => Some(crate::content::Blocks::WALL_ORE_GRAPHITE),
        (ContentType::Block, "wallOreThorium") => Some(crate::content::Blocks::WALL_ORE_THORIUM),
        (ContentType::Block, "wallOreTungsten") => Some(crate::content::Blocks::WALL_ORE_TUNGSTEN),
        (ContentType::Block, "water") => Some(crate::content::Blocks::WATER),
        (ContentType::Block, "waterExtractor") => Some(crate::content::Blocks::WATER_EXTRACTOR),
        (ContentType::Block, "wave") => Some(crate::content::Blocks::WAVE),
        (ContentType::Block, "whiteTree") => Some(crate::content::Blocks::WHITE_TREE),
        (ContentType::Block, "whiteTreeDead") => Some(crate::content::Blocks::WHITE_TREE_DEAD),
        (ContentType::Block, "worldCell") => Some(crate::content::Blocks::WORLD_CELL),
        (ContentType::Block, "worldMessage") => Some(crate::content::Blocks::WORLD_MESSAGE),
        (ContentType::Block, "worldProcessor") => Some(crate::content::Blocks::WORLD_PROCESSOR),
        (ContentType::Block, "worldSwitch") => Some(crate::content::Blocks::WORLD_SWITCH),
        (ContentType::Block, "yellowCoral") => Some(crate::content::Blocks::YELLOW_CORAL),
        (ContentType::Block, "yellowStone") => Some(crate::content::Blocks::YELLOW_STONE),
        (ContentType::Block, "yellowStoneBoulder") => Some(crate::content::Blocks::YELLOW_STONE_BOULDER),
        (ContentType::Block, "yellowStonePlates") => Some(crate::content::Blocks::YELLOW_STONE_PLATES),
        (ContentType::Block, "yellowStoneVent") => Some(crate::content::Blocks::YELLOW_STONE_VENT),
        (ContentType::Block, "yellowStoneWall") => Some(crate::content::Blocks::YELLOW_STONE_WALL),
        (ContentType::Unit, "aegires") => Some(crate::content::UnitTypes::AEGIRES),
        (ContentType::Unit, "alpha") => Some(crate::content::UnitTypes::ALPHA),
        (ContentType::Unit, "anthicus") => Some(crate::content::UnitTypes::ANTHICUS),
        (ContentType::Unit, "antumbra") => Some(crate::content::UnitTypes::ANTUMBRA),
        (ContentType::Unit, "arkyid") => Some(crate::content::UnitTypes::ARKYID),
        (ContentType::Unit, "assemblyDrone") => Some(crate::content::UnitTypes::ASSEMBLY_DRONE),
        (ContentType::Unit, "atrax") => Some(crate::content::UnitTypes::ATRAX),
        (ContentType::Unit, "avert") => Some(crate::content::UnitTypes::AVERT),
        (ContentType::Unit, "beta") => Some(crate::content::UnitTypes::BETA),
        (ContentType::Unit, "block") => Some(crate::content::UnitTypes::BLOCK),
        (ContentType::Unit, "bryde") => Some(crate::content::UnitTypes::BRYDE),
        (ContentType::Unit, "cleroi") => Some(crate::content::UnitTypes::CLEROI),
        (ContentType::Unit, "collaris") => Some(crate::content::UnitTypes::COLLARIS),
        (ContentType::Unit, "conquer") => Some(crate::content::UnitTypes::CONQUER),
        (ContentType::Unit, "corvus") => Some(crate::content::UnitTypes::CORVUS),
        (ContentType::Unit, "crawler") => Some(crate::content::UnitTypes::CRAWLER),
        (ContentType::Unit, "cyerce") => Some(crate::content::UnitTypes::CYERCE),
        (ContentType::Unit, "dagger") => Some(crate::content::UnitTypes::DAGGER),
        (ContentType::Unit, "disrupt") => Some(crate::content::UnitTypes::DISRUPT),
        (ContentType::Unit, "dummy") => Some(crate::content::UnitTypes::DUMMY),
        (ContentType::Unit, "eclipse") => Some(crate::content::UnitTypes::ECLIPSE),
        (ContentType::Unit, "elude") => Some(crate::content::UnitTypes::ELUDE),
        (ContentType::Unit, "emanate") => Some(crate::content::UnitTypes::EMANATE),
        (ContentType::Unit, "evoke") => Some(crate::content::UnitTypes::EVOKE),
        (ContentType::Unit, "flare") => Some(crate::content::UnitTypes::FLARE),
        (ContentType::Unit, "fortress") => Some(crate::content::UnitTypes::FORTRESS),
        (ContentType::Unit, "gamma") => Some(crate::content::UnitTypes::GAMMA),
        (ContentType::Unit, "horizon") => Some(crate::content::UnitTypes::HORIZON),
        (ContentType::Unit, "incite") => Some(crate::content::UnitTypes::INCITE),
        (ContentType::Unit, "latum") => Some(crate::content::UnitTypes::LATUM),
        (ContentType::Unit, "locus") => Some(crate::content::UnitTypes::LOCUS),
        (ContentType::Unit, "mace") => Some(crate::content::UnitTypes::MACE),
        (ContentType::Unit, "manifold") => Some(crate::content::UnitTypes::MANIFOLD),
        (ContentType::Unit, "mega") => Some(crate::content::UnitTypes::MEGA),
        (ContentType::Unit, "merui") => Some(crate::content::UnitTypes::MERUI),
        (ContentType::Unit, "minke") => Some(crate::content::UnitTypes::MINKE),
        (ContentType::Unit, "mono") => Some(crate::content::UnitTypes::MONO),
        (ContentType::Unit, "navanax") => Some(crate::content::UnitTypes::NAVANAX),
        (ContentType::Unit, "nova") => Some(crate::content::UnitTypes::NOVA),
        (ContentType::Unit, "obviate") => Some(crate::content::UnitTypes::OBVIATE),
        (ContentType::Unit, "oct") => Some(crate::content::UnitTypes::OCT),
        (ContentType::Unit, "omura") => Some(crate::content::UnitTypes::OMURA),
        (ContentType::Unit, "oxynoe") => Some(crate::content::UnitTypes::OXYNOE),
        (ContentType::Unit, "poly") => Some(crate::content::UnitTypes::POLY),
        (ContentType::Unit, "precept") => Some(crate::content::UnitTypes::PRECEPT),
        (ContentType::Unit, "pulsar") => Some(crate::content::UnitTypes::PULSAR),
        (ContentType::Unit, "quad") => Some(crate::content::UnitTypes::QUAD),
        (ContentType::Unit, "quasar") => Some(crate::content::UnitTypes::QUASAR),
        (ContentType::Unit, "quell") => Some(crate::content::UnitTypes::QUELL),
        (ContentType::Unit, "reign") => Some(crate::content::UnitTypes::REIGN),
        (ContentType::Unit, "renale") => Some(crate::content::UnitTypes::RENALE),
        (ContentType::Unit, "retusa") => Some(crate::content::UnitTypes::RETUSA),
        (ContentType::Unit, "risso") => Some(crate::content::UnitTypes::RISSO),
        (ContentType::Unit, "scepter") => Some(crate::content::UnitTypes::SCEPTER),
        (ContentType::Unit, "sei") => Some(crate::content::UnitTypes::SEI),
        (ContentType::Unit, "spiroct") => Some(crate::content::UnitTypes::SPIROCT),
        (ContentType::Unit, "stell") => Some(crate::content::UnitTypes::STELL),
        (ContentType::Unit, "tecta") => Some(crate::content::UnitTypes::TECTA),
        (ContentType::Unit, "toxopid") => Some(crate::content::UnitTypes::TOXOPID),
        (ContentType::Unit, "vanquish") => Some(crate::content::UnitTypes::VANQUISH),
        (ContentType::Unit, "vela") => Some(crate::content::UnitTypes::VELA),
        (ContentType::Unit, "zenith") => Some(crate::content::UnitTypes::ZENITH),
        (ContentType::Liquid, "arkycite") => Some(crate::content::Liquids::ARKYCITE),
        (ContentType::Liquid, "cryofluid") => Some(crate::content::Liquids::CRYOFLUID),
        (ContentType::Liquid, "cyanogen") => Some(crate::content::Liquids::CYANOGEN),
        (ContentType::Liquid, "gallium") => Some(crate::content::Liquids::GALLIUM),
        (ContentType::Liquid, "hydrogen") => Some(crate::content::Liquids::HYDROGEN),
        (ContentType::Liquid, "neoplasm") => Some(crate::content::Liquids::NEOPLASM),
        (ContentType::Liquid, "nitrogen") => Some(crate::content::Liquids::NITROGEN),
        (ContentType::Liquid, "oil") => Some(crate::content::Liquids::OIL),
        (ContentType::Liquid, "ozone") => Some(crate::content::Liquids::OZONE),
        (ContentType::Liquid, "slag") => Some(crate::content::Liquids::SLAG),
        (ContentType::Liquid, "water") => Some(crate::content::Liquids::WATER),
        (ContentType::Status, "blasted") => Some(crate::content::StatusEffects::BLASTED),
        (ContentType::Status, "boss") => Some(crate::content::StatusEffects::BOSS),
        (ContentType::Status, "burning") => Some(crate::content::StatusEffects::BURNING),
        (ContentType::Status, "corroded") => Some(crate::content::StatusEffects::CORRODED),
        (ContentType::Status, "disarmed") => Some(crate::content::StatusEffects::DISARMED),
        (ContentType::Status, "dynamic") => Some(crate::content::StatusEffects::DYNAMIC),
        (ContentType::Status, "electrified") => Some(crate::content::StatusEffects::ELECTRIFIED),
        (ContentType::Status, "fast") => Some(crate::content::StatusEffects::FAST),
        (ContentType::Status, "freezing") => Some(crate::content::StatusEffects::FREEZING),
        (ContentType::Status, "invincible") => Some(crate::content::StatusEffects::INVINCIBLE),
        (ContentType::Status, "melting") => Some(crate::content::StatusEffects::MELTING),
        (ContentType::Status, "muddy") => Some(crate::content::StatusEffects::MUDDY),
        (ContentType::Status, "none") => Some(crate::content::StatusEffects::NONE),
        (ContentType::Status, "overclock") => Some(crate::content::StatusEffects::OVERCLOCK),
        (ContentType::Status, "overdrive") => Some(crate::content::StatusEffects::OVERDRIVE),
        (ContentType::Status, "sapped") => Some(crate::content::StatusEffects::SAPPED),
        (ContentType::Status, "shielded") => Some(crate::content::StatusEffects::SHIELDED),
        (ContentType::Status, "shocked") => Some(crate::content::StatusEffects::SHOCKED),
        (ContentType::Status, "slow") => Some(crate::content::StatusEffects::SLOW),
        (ContentType::Status, "sporeSlowed") => Some(crate::content::StatusEffects::SPORE_SLOWED),
        (ContentType::Status, "tarred") => Some(crate::content::StatusEffects::TARRED),
        (ContentType::Status, "unmoving") => Some(crate::content::StatusEffects::UNMOVING),
        (ContentType::Status, "wet") => Some(crate::content::StatusEffects::WET),
        _ => None,
    }
}
