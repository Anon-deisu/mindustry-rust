// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/mod/ContentParser.java
//! Checked, typed field references replace Java reflection. Unknown and protected
//! fields are errors, and every successful assignment mutates the live object.
use crate::{
    ContentId,
    arc::graphics::Color,
    content::ContentRegistry,
    ctype::{ContentKey, ContentRef, ContentType, ContentValue, UnlockableContent},
    entities::effect::{
        Effect, EffectContainer, ExplosionEffect, NoiseEffect, ParticleEffect, SeqEffect,
        TriangleEffect, WaveEffect,
    },
    entities::{abilities::Ability, unit_sorts::UnitSort},
    graphics::draw::{TextureRegion, TextureRegionArray, TextureRegionRows},
    io::json_reader::Jval,
    type_::{
        ControllerFactory, ControllerSelection, ItemStack, LiquidStack, UnitEngine, UnitEntityKind,
        Weapon,
    },
    world::{
        blocks::{Attributes, payloads::PayloadContent},
        blocks::defense::turrets::TurretCoolant,
        meta::BlockFlag,
        consumers::{ConsumerRef, RequirementArray, RequirementRef},
    },
};
use super::{
    patch_campaign::{CampaignField, CampaignSnapshot},
    patch_draw::{DrawField, DrawSnapshot},
    patch_meta::{MetaField, MetaSnapshot},
    patch_plans::{PlanField, PlanSnapshot},
};
use std::{
    collections::{BTreeMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) trait PatchObject {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String>;
}

fn sound_children(
    values: &[Jval],
    registry: &ContentRegistry,
    patch: Option<(bool, &HashSet<String>)>,
) -> Result<(Vec<String>, Option<String>), String> {
    let mut children = Vec::with_capacity(values.len());
    let mut warnings = Vec::new();
    for child in values {
        let mut name = String::new();
        warnings.extend(assign_sound(&mut name, child, registry, patch)?);
        children.push(name);
    }
    Ok((children, (!warnings.is_empty()).then(|| warnings.join("\n"))))
}

/// ContentParser.Sound: generated fields precede AssetManager keys. Ordinary
/// mods may then request a new file, whereas DataPatcher disables asset loads.
pub(super) fn assign_sound(
    target: &mut String,
    value: &Jval,
    registry: &ContentRegistry,
    patch: Option<(bool, &HashSet<String>)>,
) -> Result<Option<String>, String> {
    let tree = &registry.mod_sound_tree;
    if let Jval::Array(values) = value {
        let (children, warnings) = sound_children(values, registry, patch)?;
        *target = tree.random_sound(children);
        return Ok(warnings);
    }
    if patch.map_or(registry.mod_headless, |(headless, _)| headless) {
        *target = "none".into();
        return Ok(None);
    }
    let name = string(value)?;
    if super::patch_assets::VANILLA_SOUNDS.contains(&name.as_str())
        || patch.is_some_and(|(_, sounds)| sounds.contains(&name))
    {
        *target = name;
        return Ok(None);
    }
    if let Some(path) = tree.loaded_sound_path(&name) {
        *target = path;
        return Ok(None);
    }
    if patch.is_none() && tree.load_sound(&name).is_some() {
        *target = name;
        return Ok(None);
    }
    *target = "none".into();
    Ok(Some(if patch.is_some() {
        format!("Sound not found: {name}")
    } else {
        format!("Audio file not found: sounds/{name} (.mp3 or .ogg)")
    }))
}

/// Block has a constructor-owned default choice set as well as a sound name.
/// Replacing either with a mod Sound must supersede both. Accelerator instead
/// keeps the explicit choices for its world-RNG launch animation.
pub(super) fn assign_sound_choices(
    choices: &mut Vec<String>,
    scalar: Option<&mut String>,
    value: &Jval,
    registry: &ContentRegistry,
    patch: Option<(bool, &HashSet<String>)>,
) -> Result<Option<String>, String> {
    if let Some(target) = scalar {
        let warning = assign_sound(target, value, registry, patch)?;
        choices.clear();
        return Ok(warning);
    }
    let values = match value {
        Jval::Array(values) => values.as_slice(),
        value => std::slice::from_ref(value),
    };
    let (children, warnings) = sound_children(values, registry, patch)?;
    *choices = children;
    Ok(warnings)
}

pub(crate) enum Field<'a> {
    F32(&'a mut f32),
    Interp(&'a mut fn(f32) -> f32),
    InterpValue(&'a mut crate::arc::math::Interp),
    F32Cell(&'a std::cell::Cell<f32>),
    F64(&'a mut f64),
    I32(&'a mut i32),
    PackedInt(&'a mut u32),
    Usize(&'a mut usize),
    AttributeId(&'a mut usize),
    OptionalAttributeId(&'a mut Option<usize>),
    Bool(&'a mut bool),
    OptionalBlockFlag(&'a mut Option<BlockFlag>),
    OptionalTeam(&'a mut Option<crate::TeamId>),
    Rect(&'a mut crate::arc::math::geom::Rect),
    UnitSort(&'a mut UnitSort),
    Difficulty(&'a mut crate::game::Difficulty),
    UnitKind(&'a mut UnitEntityKind),
    Controller(&'a mut ControllerSelection),
    AiController(&'a mut Option<ControllerFactory>),
    Text(&'a mut String),
    SoundName(&'a mut String),
    SoundChoices(&'a mut Vec<String>, Option<&'a mut String>),
    EffectName(&'a mut String),
    OptionalEffectName(&'a mut Option<String>),
    OptionalText(&'a mut Option<String>),
    Color(&'a mut Color),
    Colors(&'a mut Vec<Color>),
    OptionalColor(&'a mut Option<Color>),
    TextureRegion(&'a mut Option<TextureRegion>),
    TextureRegions(&'a mut TextureRegionArray),
    TextureRegionRows(&'a mut TextureRegionRows),
    Block(&'a mut ContentRef),
    OptionalBlock(&'a mut Option<ContentRef>),
    Floor(&'a mut Option<ContentRef>),
    Blocks(&'a mut Vec<ContentRef>),
    Content(&'a mut ContentId, ContentType),
    MassDriverBoltRef(&'a mut ContentId),
    OptionalContent(&'a mut Option<ContentId>, ContentType),
    ContentSet(&'a mut HashSet<ContentId>, ContentType),
    UnlockableSet(&'a mut HashSet<ContentValue>),
    ContentVec(&'a mut Vec<ContentId>, ContentType),
    OptionalContentVec(&'a mut Option<Vec<ContentId>>, ContentType),
    ContentMap(
        &'a mut Vec<(ContentId, ContentId)>,
        ContentType,
        ContentType,
    ),
    ContentMapEntry(&'a mut Vec<(ContentId, ContentId)>, ContentId, ContentType),
    UnlockableBulletMap(&'a mut Vec<(PayloadContent, ContentId)>),
    UnlockableBulletEntry(&'a mut Vec<(PayloadContent, ContentId)>, PayloadContent),
    ContentFloatMap(&'a mut BTreeMap<ContentId, f32>, ContentType),
    /// Nullable Java ObjectFloatMap fields (for example
    /// ConsumeItemEfficiency.itemDurationMultipliers). Keeping the Option at
    /// the Field boundary preserves null through snapshots and assignments.
    OptionalContentFloatMap(&'a mut Option<BTreeMap<ContentId, f32>>, ContentType),
    ContentFloatEntry(&'a mut BTreeMap<ContentId, f32>, ContentId),
    F32Vec(&'a mut Vec<f32>),
    I32Vec(&'a mut Vec<i32>),
    /// CanvasBlock.palette stores Java signed int bit patterns as RGBA8888.
    PackedInts(&'a mut Vec<u32>),
    BoolVec(&'a mut Vec<bool>),
    BlockFlags(&'a mut Vec<Option<BlockFlag>>),
    Rects(&'a mut Vec<crate::arc::math::geom::Rect>),
    ItemStack(&'a mut ItemStack),
    LiquidStack(&'a mut LiquidStack),
    /// GenericCrafter.init can point a singular stack and array slot zero
    /// at the same object. Replacing a slot breaks that link; editing a
    /// member of the stack writes through both paths.
    OutputSlot(&'a mut bool, Box<(Field<'a>, Field<'a>)>),
    OutputMember(Box<(Field<'a>, Field<'a>)>),
    ItemStacks(&'a mut Vec<ItemStack>),
    OptionalItemStack(&'a mut Option<ItemStack>),
    OptionalItemStacks(&'a mut Option<Vec<ItemStack>>),
    OptionalLiquidStack(&'a mut Option<LiquidStack>),
    OptionalLiquidStacks(&'a mut Option<Vec<LiquidStack>>),
    LiquidStacks(&'a mut Vec<LiquidStack>),
    RequiredItems(&'a mut RequirementArray<ItemStack>),
    RequiredLiquids(&'a mut RequirementArray<LiquidStack>),
    RequiredItemEntry(&'a mut RequirementArray<ItemStack>, usize),
    RequiredLiquidEntry(&'a mut RequirementArray<LiquidStack>, usize),
    RequiredItemField(RequirementRef<ItemStack>, RequirementMember),
    RequiredLiquidField(RequirementRef<LiquidStack>, RequirementMember),
    Patterns(&'a mut Vec<crate::entities::pattern::Pattern>),
    Pattern(&'a mut crate::entities::pattern::Pattern),
    OptionalPattern(&'a mut Option<crate::entities::pattern::Pattern>),
    Abilities(&'a mut Vec<Ability>),
    Ability(&'a mut Ability),
    Weapons(&'a mut Vec<Weapon>),
    Weapon(&'a mut Weapon),
    Engines(&'a mut Vec<UnitEngine>),
    Engine(&'a mut UnitEngine),
    Attributes(&'a mut Attributes),
    Attribute(&'a mut Attributes, usize),
    Object(&'a mut dyn PatchObject),
    Campaign(CampaignField<'a>),
    Draw(DrawField<'a>),
    Meta(MetaField<'a>),
    Plans(PlanField<'a>),
    Consumers(&'a mut crate::core::World, ContentRef),
    Consumer(&'a mut Option<ConsumerRef>, &'static str),
    TurretCoolant(&'a mut Option<TurretCoolant>),
}

#[derive(Clone)]
pub(crate) enum Stored {
    F32(f32),
    Interp(fn(f32) -> f32),
    InterpValue(crate::arc::math::Interp),
    F64(f64),
    I32(i32),
    Usize(usize),
    OptionalUsize(Option<usize>),
    Bool(bool),
    OptionalBlockFlag(Option<BlockFlag>),
    OptionalTeam(Option<crate::TeamId>),
    Rect(crate::arc::math::geom::Rect),
    UnitSort(UnitSort),
    Difficulty(crate::game::Difficulty),
    UnitKind(UnitEntityKind),
    Controller(ControllerSelection),
    AiController(Option<ControllerFactory>),
    Text(String),
    SoundChoices(Vec<String>, Option<String>),
    OptionalText(Option<String>),
    Color(Color),
    Colors(Vec<Color>),
    OptionalColor(Option<Color>),
    TextureRegion(Option<TextureRegion>),
    TextureRegions(TextureRegionArray),
    TextureRegionRows(TextureRegionRows),
    Block(ContentRef),
    OptionalBlock(Option<ContentRef>),
    Blocks(Vec<ContentRef>),
    Content(ContentId),
    OptionalContent(Option<ContentId>),
    ContentSet(HashSet<ContentId>),
    UnlockableSet(HashSet<ContentValue>),
    ContentVec(Vec<ContentId>),
    OptionalContentVec(Option<Vec<ContentId>>),
    ContentMap(Vec<(ContentId, ContentId)>),
    UnlockableBulletMap(Vec<(PayloadContent, ContentId)>),
    ContentFloatMap(BTreeMap<ContentId, f32>),
    OptionalContentFloatMap(Option<BTreeMap<ContentId, f32>>),
    ContentFloatEntry(Option<f32>),
    F32Vec(Vec<f32>),
    I32Vec(Vec<i32>),
    BoolVec(Vec<bool>),
    BlockFlags(Vec<Option<BlockFlag>>),
    Rects(Vec<crate::arc::math::geom::Rect>),
    ItemStack(ItemStack),
    LiquidStack(LiquidStack),
    OutputSlot(bool, Box<Stored>),
    ItemStacks(Vec<ItemStack>),
    OptionalItemStack(Option<ItemStack>),
    OptionalItemStacks(Option<Vec<ItemStack>>),
    OptionalLiquidStack(Option<LiquidStack>),
    OptionalLiquidStacks(Option<Vec<LiquidStack>>),
    LiquidStacks(Vec<LiquidStack>),
    RequiredItems(RequirementArray<ItemStack>),
    RequiredLiquids(RequirementArray<LiquidStack>),
    RequiredItemEntry(
        RequirementArray<ItemStack>,
        usize,
        RequirementRef<ItemStack>,
    ),
    RequiredLiquidEntry(
        RequirementArray<LiquidStack>,
        usize,
        RequirementRef<LiquidStack>,
    ),
    RequiredItemContent(RequirementRef<ItemStack>, ContentId),
    RequiredItemAmount(RequirementRef<ItemStack>, i32),
    RequiredLiquidContent(RequirementRef<LiquidStack>, ContentId),
    RequiredLiquidAmount(RequirementRef<LiquidStack>, f32),
    Patterns(Vec<crate::entities::pattern::Pattern>),
    Pattern(crate::entities::pattern::Pattern),
    OptionalPattern(Option<crate::entities::pattern::Pattern>),
    Abilities(Vec<Ability>),
    Ability(Box<Ability>),
    Weapons(Vec<Weapon>),
    Weapon(Box<Weapon>),
    Engines(Vec<UnitEngine>),
    Engine(UnitEngine),
    Attributes(Attributes),
    Consumers(super::patch_consumers::Snapshot),
    Campaign(CampaignSnapshot),
    Draw(DrawSnapshot),
    Meta(MetaSnapshot),
    Plans(PlanSnapshot),
    Consumer(Option<ConsumerRef>),
    TurretCoolant(Option<TurretCoolant>),
}

pub(crate) const ATTRIBUTE_NAMES: [&str; 7] =
    ["heat", "spores", "water", "oil", "light", "sand", "steam"];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum RequirementMember {
    Content,
    Amount,
}

/// Original object plus reflected field, not the path used to reach it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct RequirementFieldIdentity {
    allocation: usize,
    member: RequirementMember,
}

impl Stored {
    /// Array entries and stack fields retain their original receiver. They
    /// remain resettable after a later assignment replaces the parent array.
    pub(crate) fn restore_requirement_receiver(&self) -> bool {
        match self {
            Self::RequiredItemEntry(array, index, previous) => {
                array.borrow_mut()[*index] = previous.clone()
            }
            Self::RequiredLiquidEntry(array, index, previous) => {
                array.borrow_mut()[*index] = previous.clone()
            }
            Self::RequiredItemContent(stack, previous) => stack.borrow_mut().item = *previous,
            Self::RequiredItemAmount(stack, previous) => stack.borrow_mut().amount = *previous,
            Self::RequiredLiquidContent(stack, previous) => stack.borrow_mut().liquid = *previous,
            Self::RequiredLiquidAmount(stack, previous) => stack.borrow_mut().amount = *previous,
            Self::Plans(previous) => return previous.restore_payload_receiver(),
            _ => return false,
        }
        true
    }
}

fn read_region_array<T>(
    value: &Jval,
    read: impl FnMut(&Jval) -> Result<T, String>,
) -> Result<Option<Vec<T>>, String> {
    match value {
        Jval::Null => Ok(None),
        _ => Ok(Some(array(value)?.iter().map(read).collect::<Result<_, _>>()?)),
    }
}

fn assign_region_array<T>(
    slots: &mut Option<Vec<T>>,
    value: &Jval,
    append: bool,
    read: impl FnMut(&Jval) -> Result<T, String>,
) -> Result<(), String> {
    if append {
        let target = slots.as_mut().ok_or("Cannot append to null array")?;
        let values = match value {
            Jval::Array(values) => values.as_slice(),
            value => std::slice::from_ref(value),
        };
        let added = values.iter().map(read).collect::<Result<Vec<_>, _>>()?;
        target.extend(added);
    } else {
        *slots = read_region_array(value, read)?;
    }
    Ok(())
}

impl<'a> Field<'a> {
    pub(super) fn read_regions(
        self,
        value: &Jval,
        registry: &ContentRegistry,
        append: bool,
        mut warn: impl FnMut(String),
    ) -> Result<(), String> {
        let mut read = |value: &Jval| -> Result<Option<TextureRegion>, String> {
            // ContentParser checks Core.atlas before calling JsonValue.asString.
            let Some((atlas, ui_scale)) = registry.region_source() else {
                return Ok(None);
            };
            Ok(Some(super::content_parser::ContentParser::texture_region_with_warn(
                &string(value)?, atlas, ui_scale, &mut warn,
            )))
        };
        match self {
            Self::TextureRegion(_) if append => {
                return Err("'+' is valid only for arrays, sequences and sets".into());
            }
            Self::TextureRegion(slot) => *slot = read(value)?,
            Self::TextureRegions(slots) => assign_region_array(slots, value, append, read)?,
            Self::TextureRegionRows(rows) => {
                assign_region_array(rows, value, append, |row| read_region_array(row, &mut read))?;
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    pub(crate) fn consumer_ref(&self) -> Option<&ConsumerRef> {
        match self {
            Self::Consumer(Some(consumer), _) => Some(consumer),
            Self::TurretCoolant(Some(coolant)) => Some(coolant.consumer()),
            _ => None,
        }
    }

    pub(crate) fn requirement_field_identity(&self) -> Option<RequirementFieldIdentity> {
        match self {
            Self::RequiredItemField(stack, member) => Some(RequirementFieldIdentity {
                allocation: stack.allocation_id(),
                member: *member,
            }),
            Self::RequiredLiquidField(stack, member) => Some(RequirementFieldIdentity {
                allocation: stack.allocation_id(),
                member: *member,
            }),
            Self::Plans(PlanField::PayloadField(stack, member)) => Some(RequirementFieldIdentity {
                allocation: stack.allocation_id(),
                member: *member,
            }),
            _ => None,
        }
    }
    pub(crate) fn requirement_entry(&self) -> bool {
        matches!(
            self,
            Self::RequiredItemEntry(..)
                | Self::RequiredLiquidEntry(..)
                | Self::Plans(PlanField::PayloadEntry(..))
        )
    }
    /// DataPatcher.modifiedField(parent, field, copyArray(array)): a new array
    /// identity containing the same stack references, never copied stack bodies.
    pub(crate) fn requirement_parent_snapshot(&self) -> Option<Stored> {
        match self {
            Self::RequiredItems(array) => Some(Stored::RequiredItems(RequirementArray::from_refs(
                array.borrow().iter().cloned().collect(),
            ))),
            Self::RequiredLiquids(array) => Some(Stored::RequiredLiquids(
                RequirementArray::from_refs(array.borrow().iter().cloned().collect()),
            )),
            Self::Plans(field) => field.requirement_parent_snapshot(),
            _ => None,
        }
    }
    /// DataPatcher.assignValue installs the parse listener for a whole Seq,
    /// a replacement at an index and each of the two '+' forms.
    pub(super) fn assign_ability_patch(
        self,
        value: &Jval,
        append: bool,
        registry: &ContentRegistry,
        combat: Option<&mut crate::entities::CombatWorld>,
        created: &mut Option<Box<super::patch_abilities::StatusPatch>>,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        use super::patch_abilities::{AbilitySource, read_ability, read_from, read_list};
        let mut source = AbilitySource::Patch { registry, created };
        match self {
            Self::Abilities(target) if append => {
                let values = match value {
                    Jval::Array(values) => values.as_slice(),
                    value => std::slice::from_ref(value),
                };
                target.extend(read_list(values, &mut source, combat, warnings)?);
            }
            Self::Abilities(target) => read_from(target, value, &mut source, combat, warnings)?,
            Self::Ability(target) if !append => {
                *target = read_ability(value, &mut source, combat, warnings)?;
            }
            Self::Ability(_) => return Err("Cannot append to an Ability".into()),
            _ => unreachable!(),
        }
        Ok(())
    }
    /// BulletType strings refer to fields of Bullets, not ContentLoader's
    /// MappableContent name table. The IDs come from the live CombatWorld.
    pub fn assign_with_assets_and_combat(
        self,
        value: &Jval,
        registry: &ContentRegistry,
        bullets: Option<crate::content::bullets::Bullets>,
        sound_assets: &HashSet<String>,
        headless: bool,
        mut combat: Option<&mut crate::entities::CombatWorld>,
    ) -> Result<Option<String>, String> {
        let mut warnings = Vec::new();
        let mut projectile = |value: &Jval| {
            resolve_bullet(value, bullets, registry, &mut combat, &mut warnings)
        };
        match self {
            Self::Draw(draw) => draw.assign(value, registry, &mut warnings)?,
            Self::SoundName(target) => {
                return assign_sound(target, value, registry, Some((headless, sound_assets)));
            }
            Self::SoundChoices(choices, scalar) => {
                return assign_sound_choices(
                    choices, scalar, value, registry, Some((headless, sound_assets)),
                );
            }
            Self::Weapons(target) => {
                *target = read_weapons(array(value)?, registry, combat, &mut warnings)?;
            }
            Self::Weapon(target) => {
                *target = read_weapon(value, registry, combat, &mut warnings)?;
            }
            Self::Content(target, ContentType::Bullet) => {
                *target = projectile(value)?;
            }
            Self::OptionalContent(target, ContentType::Bullet) => {
                *target = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(projectile(value)?)
                };
            }
            Self::ContentVec(target, ContentType::Bullet) => {
                *target = array(value)?.iter().map(projectile).collect::<Result<_, _>>()?;
            }
            Self::ContentMapEntry(target, key, ContentType::Bullet) => {
                assign_bullet_entry(target, key, value, projectile)?;
            }
            Self::ContentMap(target, key_kind, ContentType::Bullet) => {
                assign_bullet_map(target, value, projectile, |name| {
                    content(&Jval::String(name.into()), key_kind, registry)
                })?;
            }
            Self::UnlockableBulletEntry(target, key) => {
                assign_bullet_entry(target, key, value, projectile)?;
            }
            Self::UnlockableBulletMap(target) => {
                assign_bullet_map(target, value, projectile, |name| {
                    payload_content(name, registry)
                })?;
            }
            Self::MassDriverBoltRef(target) => {
                let combat = combat
                    .ok_or("MassDriverBolt replacement requires the live CombatWorld owner")?;
                // A patch records the old reference, not a copy of the old projectile.
                *target = super::patch_bullets::allocate_mass_driver(
                    value, registry, bullets, combat, &mut warnings,
                )?;
            }
            field => return field.assign(value, registry).map(|()| None),
        }
        Ok((!warnings.is_empty()).then(|| warnings.join("\n")))
    }
    pub fn append_with_bullets_and_combat(
        self,
        value: &Jval,
        registry: &ContentRegistry,
        bullets: Option<crate::content::bullets::Bullets>,
        mut combat: Option<&mut crate::entities::CombatWorld>,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        let values = match value {
            Jval::Array(values) => values.as_slice(),
            value => std::slice::from_ref(value),
        };
        match self {
            Self::Draw(draw) => draw.append(values, registry, warnings),
            Self::ContentVec(target, ContentType::Bullet) => {
                target.extend(
                    values
                        .iter()
                        .map(|value| resolve_bullet(value, bullets, registry, &mut combat, warnings))
                        .collect::<Result<Vec<_>, _>>()?,
                );
                Ok(())
            }
            field => field.append(value, registry),
        }
    }
    pub fn content_target(&self) -> Option<super::data_patcher::PatchTarget> {
        use super::data_patcher::PatchTarget;
        if let Self::Campaign(field) = self {
            return field.content_target();
        }
        if let Self::OutputMember(fields) = self {
            return fields.0.content_target();
        }
        if let Self::Block(reference) = self {
            return Some(PatchTarget::Block((**reference).clone()));
        }
        if let Self::OptionalBlock(Some(reference)) | Self::Floor(Some(reference)) = self {
            return Some(PatchTarget::Block(reference.clone()));
        }
        if let Self::Plans(field) = self {
            return field.content_target();
        }
        let key = match self {
            Self::RequiredItemField(stack, RequirementMember::Content) => Some(ContentKey {
                content_type: ContentType::Item,
                id: stack.borrow().item,
            }),
            Self::RequiredLiquidField(stack, RequirementMember::Content) => Some(ContentKey {
                content_type: ContentType::Liquid,
                id: stack.borrow().liquid,
            }),
            Self::Content(id, kind) => Some(crate::ctype::ContentKey {
                content_type: *kind,
                id: **id,
            }),
            Self::MassDriverBoltRef(id) => Some(ContentKey {
                content_type: ContentType::Bullet,
                id: **id,
            }),
            Self::OptionalContent(Some(id), kind) => Some(crate::ctype::ContentKey {
                content_type: *kind,
                id: *id,
            }),
            Self::ContentMapEntry(values, key, kind) => values
                .iter()
                .find(|entry| entry.0 == *key)
                .map(|entry| crate::ctype::ContentKey {
                    content_type: *kind,
                    id: entry.1,
                }),
            Self::UnlockableBulletEntry(values, key) => values
                .iter()
                .find(|entry| entry.0 == *key)
                .map(|entry| ContentKey {
                    content_type: ContentType::Bullet,
                    id: entry.1,
                }),
            _ => None,
        };
        key.map(PatchTarget::Other)
    }
    pub fn child(self, name: &str, registry: &ContentRegistry) -> Result<Field<'a>, String> {
        match self {
            Self::Object(object) => object.field(name),
            Self::Campaign(field) => field.child(name, registry),
            Self::Draw(draw) => draw.child(name, registry),
            Self::Meta(field) => field.child(name),
            Self::Plans(field) => field.child(name, registry),
            Self::ItemStack(stack) => stack.field(name),
            Self::LiquidStack(stack) => stack.field(name),
            Self::OutputSlot(linked, fields) => {
                let (field, other) = *fields;
                let array = matches!(
                    field,
                    Self::OptionalItemStacks(_) | Self::OptionalLiquidStacks(_)
                );
                let singular = matches!(
                    field,
                    Self::OptionalItemStack(_) | Self::OptionalLiquidStack(_)
                );
                let child = field.child(name, registry)?;
                if array {
                    return if name.parse::<i32>() == Ok(0) {
                        Ok(Self::OutputSlot(linked, Box::new((child, other))))
                    } else {
                        Ok(child)
                    };
                }
                if !*linked {
                    return Ok(child);
                }
                let other = if singular {
                    other.child("0", registry)?
                } else {
                    other
                };
                Ok(Self::OutputMember(Box::new((
                    child,
                    other.child(name, registry)?,
                ))))
            }
            Self::Color(color) => color.field(name),
            Self::Colors(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Color(&mut values[index]))
            }
            Self::TextureRegions(slots) => {
                let slots = slots.as_mut().ok_or("Cannot index a null TextureRegion array")?;
                let index = index(name, slots.len())?;
                Ok(Self::TextureRegion(&mut slots[index]))
            }
            Self::TextureRegionRows(rows) => {
                let rows = rows.as_mut().ok_or("Cannot index a null TextureRegion array")?;
                let index = index(name, rows.len())?;
                Ok(Self::TextureRegions(&mut rows[index]))
            }
            Self::TextureRegion(_) => Err("'arc.graphics.g2d.TextureRegion' cannot be edited.".into()),
            Self::OptionalColor(color) => color
                .as_mut()
                .ok_or("Cannot resolve field on null Color")?
                .field(name),
            Self::Abilities(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Ability(&mut values[index]))
            }
            Self::Ability(value) => value.field(name),
            Self::Weapons(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Weapon(&mut values[index]))
            }
            Self::Weapon(value) => value.field(name),
            Self::Patterns(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Pattern(&mut values[index]))
            }
            Self::Pattern(value) => value.field(name),
            Self::Engines(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Engine(&mut values[index]))
            }
            Self::Engine(value) => value.field(name),
            Self::ItemStacks(values) => {
                let index = index(name, values.len())?;
                Ok(Self::ItemStack(&mut values[index]))
            }
            Self::OptionalItemStack(value) => value
                .as_mut()
                .ok_or("Cannot resolve field on null ItemStack")?
                .field(name),
            Self::OptionalItemStacks(values) => {
                let values = values
                    .as_mut()
                    .ok_or("Cannot resolve field on null ItemStack array")?;
                let index = index(name, values.len())?;
                Ok(Self::ItemStack(&mut values[index]))
            }
            Self::OptionalLiquidStack(value) => value
                .as_mut()
                .ok_or("Cannot resolve field on null LiquidStack")?
                .field(name),
            Self::OptionalLiquidStacks(values) => {
                let values = values
                    .as_mut()
                    .ok_or("Cannot resolve field on null LiquidStack array")?;
                let index = index(name, values.len())?;
                Ok(Self::LiquidStack(&mut values[index]))
            }
            Self::LiquidStacks(values) => {
                let index = index(name, values.len())?;
                Ok(Self::LiquidStack(&mut values[index]))
            }
            Self::RequiredItems(values) => {
                let index = index(name, values.len())?;
                Ok(Self::RequiredItemEntry(values, index))
            }
            Self::RequiredLiquids(values) => {
                let index = index(name, values.len())?;
                Ok(Self::RequiredLiquidEntry(values, index))
            }
            Self::RequiredItemEntry(values, index) => {
                let stack = values.borrow()[index].clone();
                let field = match name {
                    "item" => RequirementMember::Content,
                    "amount" => RequirementMember::Amount,
                    _ => return Err(format!("Unknown ItemStack field '{name}'")),
                };
                Ok(Self::RequiredItemField(stack, field))
            }
            Self::RequiredLiquidEntry(values, index) => {
                let stack = values.borrow()[index].clone();
                let field = match name {
                    "liquid" => RequirementMember::Content,
                    "amount" => RequirementMember::Amount,
                    _ => return Err(format!("Unknown LiquidStack field '{name}'")),
                };
                Ok(Self::RequiredLiquidField(stack, field))
            }
            Self::Blocks(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Block(&mut values[index]))
            }
            Self::ContentVec(values, kind) => {
                let index = index(name, values.len())?;
                Ok(Self::Content(&mut values[index], kind))
            }
            Self::OptionalContentVec(values, kind) => {
                let values = values
                    .as_mut()
                    .ok_or("Cannot resolve index on null content sequence")?;
                let index = index(name, values.len())?;
                Ok(Self::Content(&mut values[index], kind))
            }
            Self::ContentMap(values, key_kind, value_kind) => {
                let key = content(&Jval::String(name.to_owned()), key_kind, registry)?;
                Ok(Self::ContentMapEntry(values, key, value_kind))
            }
            Self::UnlockableBulletMap(values) => Ok(Self::UnlockableBulletEntry(
                values,
                payload_content(name, registry)?,
            )),
            Self::ContentFloatMap(values, kind) => {
                let key = content(&Jval::String(name.to_owned()), kind, registry)?;
                Ok(Self::ContentFloatEntry(values, key))
            }
            Self::OptionalContentFloatMap(values, kind) => {
                let values = values
                    .as_mut()
                    .ok_or("Cannot resolve field on null content float map")?;
                let key = content(&Jval::String(name.to_owned()), kind, registry)?;
                Ok(Self::ContentFloatEntry(values, key))
            }
            Self::F32Vec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::F32(&mut values[index]))
            }
            Self::I32Vec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::I32(&mut values[index]))
            }
            Self::PackedInts(values) => {
                let index = index(name, values.len())?;
                Ok(Self::PackedInt(&mut values[index]))
            }
            Self::BoolVec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Bool(&mut values[index]))
            }
            Self::BlockFlags(values) => {
                let index = index(name, values.len())?;
                Ok(Self::OptionalBlockFlag(&mut values[index]))
            }
            Self::Rects(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Rect(&mut values[index]))
            }
            Self::Attributes(values) => {
                let index = registry
                    .attribute_id_if_present(name)
                    .ok_or_else(|| format!("Unknown attribute: '{name}'"))?;
                values.resize(registry.attribute_count());
                Ok(Self::Attribute(values, index))
            }
            _ => Err(format!("Cannot resolve child '{name}' on this typed field")),
        }
    }
    pub fn nested(&self) -> bool {
        if let Self::Campaign(field) = self {
            return field.nested();
        }
        if let Self::Draw(draw) = self {
            return draw.nested();
        }
        if let Self::Meta(field) = self {
            return field.nested();
        }
        if let Self::Plans(field) = self {
            return field.nested();
        }
        if let Self::OutputSlot(_, fields) = self {
            return fields.0.nested();
        }
        matches!(
            self,
            Self::Object(_)
                | Self::Color(_)
                | Self::Colors(_)
                | Self::OptionalColor(Some(_))
                | Self::TextureRegions(Some(_))
                | Self::TextureRegionRows(Some(_))
                | Self::TextureRegion(Some(_))
                | Self::OptionalPattern(Some(_))
                | Self::Consumer(Some(_), _)
                | Self::TurretCoolant(Some(_))
                | Self::Abilities(_)
                | Self::Ability(_)
                | Self::Weapons(_)
                | Self::Weapon(_)
                | Self::Patterns(_)
                | Self::Pattern(_)
                | Self::Engines(_)
                | Self::Engine(_)
                | Self::ItemStacks(_)
                | Self::ItemStack(_)
                | Self::LiquidStack(_)
                | Self::OptionalItemStack(Some(_))
                | Self::OptionalItemStacks(Some(_))
                | Self::OptionalLiquidStack(Some(_))
                | Self::OptionalLiquidStacks(Some(_))
                | Self::LiquidStacks(_)
                | Self::RequiredItems(_)
                | Self::RequiredLiquids(_)
                | Self::RequiredItemEntry(..)
                | Self::RequiredLiquidEntry(..)
                | Self::Blocks(_)
                | Self::ContentSet(..)
                | Self::UnlockableSet(_)
                | Self::ContentVec(_, _)
                | Self::OptionalContentVec(Some(_), _)
                | Self::ContentMap(_, _, _)
                | Self::UnlockableBulletMap(_)
                | Self::ContentFloatMap(_, _)
                | Self::OptionalContentFloatMap(Some(_), _)
                | Self::F32Vec(_)
                | Self::I32Vec(_)
                | Self::PackedInts(_)
                | Self::BoolVec(_)
                | Self::BlockFlags(_)
                | Self::Rects(_)
                | Self::Attributes(_)
        )
    }
    pub fn snapshot(&self) -> Result<Stored, String> {
        Ok(match self {
            Self::Campaign(field) => Stored::Campaign(field.snapshot()),
            Self::Draw(draw) => Stored::Draw(draw.snapshot()),
            Self::Meta(field) => Stored::Meta(field.snapshot()),
            Self::Plans(field) => field.snapshot(),
            Self::F32(v) => Stored::F32(**v),
            Self::Interp(v) => Stored::Interp(**v),
            Self::InterpValue(v) => Stored::InterpValue(**v),
            Self::F32Cell(v) => Stored::F32(v.get()),
            Self::F64(v) => Stored::F64(**v),
            Self::I32(v) => Stored::I32(**v),
            Self::PackedInt(v) => Stored::I32(**v as i32),
            Self::Usize(v) | Self::AttributeId(v) => Stored::Usize(**v),
            Self::OptionalAttributeId(v) => Stored::OptionalUsize(**v),
            Self::Bool(v) => Stored::Bool(**v),
            Self::OptionalBlockFlag(v) => Stored::OptionalBlockFlag(**v),
            Self::OptionalTeam(v) => Stored::OptionalTeam(**v),
            Self::Rect(v) => Stored::Rect(**v),
            Self::UnitSort(v) => Stored::UnitSort(**v),
            Self::Difficulty(v) => Stored::Difficulty(**v),
            Self::UnitKind(v) => Stored::UnitKind(**v),
            Self::Controller(v) => Stored::Controller(**v),
            Self::AiController(v) => Stored::AiController(**v),
            Self::Text(v) => Stored::Text((**v).clone()),
            Self::SoundName(v) => Stored::Text((**v).clone()),
            Self::SoundChoices(choices, scalar) => {
                Stored::SoundChoices((**choices).clone(), scalar.as_deref().cloned())
            }
            Self::EffectName(v) => Stored::Text((**v).clone()),
            Self::OptionalEffectName(v) => Stored::OptionalText((**v).clone()),
            Self::OptionalText(v) => Stored::OptionalText((**v).clone()),
            Self::Color(v) => Stored::Color(**v),
            Self::Colors(v) => Stored::Colors((**v).clone()),
            Self::OptionalColor(v) => Stored::OptionalColor(**v),
            Self::TextureRegion(v) => Stored::TextureRegion((**v).clone()),
            Self::TextureRegions(v) => Stored::TextureRegions((**v).clone()),
            Self::TextureRegionRows(v) => Stored::TextureRegionRows((**v).clone()),
            Self::Block(v) => Stored::Block((**v).clone()),
            Self::OptionalBlock(v) | Self::Floor(v) => Stored::OptionalBlock((**v).clone()),
            Self::Blocks(v) => Stored::Blocks((**v).clone()),
            Self::Content(v, _) => Stored::Content(**v),
            Self::MassDriverBoltRef(v) => Stored::Content(**v),
            Self::OptionalContent(v, _) => Stored::OptionalContent(**v),
            Self::ContentSet(v, _) => Stored::ContentSet((**v).clone()),
            Self::UnlockableSet(v) => Stored::UnlockableSet((**v).clone()),
            Self::ContentVec(v, _) => Stored::ContentVec((**v).clone()),
            Self::OptionalContentVec(v, _) => Stored::OptionalContentVec((**v).clone()),
            Self::ContentMap(v, _, _) | Self::ContentMapEntry(v, _, _) => {
                Stored::ContentMap((**v).clone())
            }
            Self::UnlockableBulletMap(v) | Self::UnlockableBulletEntry(v, _) => {
                Stored::UnlockableBulletMap((**v).clone())
            }
            Self::ContentFloatMap(v, _) => Stored::ContentFloatMap((**v).clone()),
            Self::OptionalContentFloatMap(v, _) => {
                Stored::OptionalContentFloatMap((**v).clone())
            }
            Self::ContentFloatEntry(v, key) => Stored::ContentFloatEntry(v.get(key).copied()),
            Self::F32Vec(v) => Stored::F32Vec((**v).clone()),
            Self::I32Vec(v) => Stored::I32Vec((**v).clone()),
            Self::PackedInts(v) => Stored::I32Vec(v.iter().map(|&pixel| pixel as i32).collect()),
            Self::BoolVec(v) => Stored::BoolVec((**v).clone()),
            Self::BlockFlags(v) => Stored::BlockFlags((**v).clone()),
            Self::Rects(v) => Stored::Rects((**v).clone()),
            Self::ItemStacks(v) => Stored::ItemStacks((**v).clone()),
            Self::ItemStack(value) => Stored::ItemStack(**value),
            Self::LiquidStack(value) => Stored::LiquidStack(**value),
            Self::OutputSlot(linked, fields) => {
                Stored::OutputSlot(**linked, Box::new(fields.0.snapshot()?))
            }
            Self::OutputMember(fields) => fields.0.snapshot()?,
            Self::OptionalItemStack(v) => Stored::OptionalItemStack(**v),
            Self::OptionalItemStacks(v) => Stored::OptionalItemStacks((**v).clone()),
            Self::OptionalLiquidStack(v) => Stored::OptionalLiquidStack(**v),
            Self::OptionalLiquidStacks(v) => Stored::OptionalLiquidStacks((**v).clone()),
            Self::LiquidStacks(v) => Stored::LiquidStacks((**v).clone()),
            Self::RequiredItems(v) => Stored::RequiredItems((**v).clone()),
            Self::RequiredLiquids(v) => Stored::RequiredLiquids((**v).clone()),
            Self::RequiredItemEntry(v, index) => {
                Stored::RequiredItemEntry((**v).clone(), *index, v.borrow()[*index].clone())
            }
            Self::RequiredLiquidEntry(v, index) => {
                Stored::RequiredLiquidEntry((**v).clone(), *index, v.borrow()[*index].clone())
            }
            Self::RequiredItemField(stack, RequirementMember::Content) => {
                Stored::RequiredItemContent(stack.clone(), stack.borrow().item)
            }
            Self::RequiredItemField(stack, RequirementMember::Amount) => {
                Stored::RequiredItemAmount(stack.clone(), stack.borrow().amount)
            }
            Self::RequiredLiquidField(stack, RequirementMember::Content) => {
                Stored::RequiredLiquidContent(stack.clone(), stack.borrow().liquid)
            }
            Self::RequiredLiquidField(stack, RequirementMember::Amount) => {
                Stored::RequiredLiquidAmount(stack.clone(), stack.borrow().amount)
            }
            Self::Abilities(v) => Stored::Abilities((**v).clone()),
            Self::Ability(v) => Stored::Ability(Box::new((**v).clone())),
            Self::Weapons(v) => Stored::Weapons((**v).clone()),
            Self::Weapon(v) => Stored::Weapon(Box::new((**v).clone())),
            Self::Patterns(v) => Stored::Patterns((**v).clone()),
            Self::Pattern(v) => Stored::Pattern((**v).clone()),
            Self::OptionalPattern(v) => Stored::OptionalPattern((**v).clone()),
            Self::Engines(v) => Stored::Engines((**v).clone()),
            Self::Engine(v) => Stored::Engine(**v),
            Self::Attributes(v) => Stored::Attributes((**v).clone()),
            Self::Attribute(v, index) => Stored::F32(v.get(*index)),
            Self::Consumers(world, reference) => {
                Stored::Consumers(super::patch_consumers::snapshot(world, reference))
            }
            Self::Consumer(value, _) => Stored::Consumer((**value).clone()),
            Self::TurretCoolant(value) => Stored::TurretCoolant((**value).clone()),
            Self::Object(_) => {
                return Err(
                    "Whole-object assignment requires its concrete ContentParser constructor"
                        .into(),
                );
            }
        })
    }
    pub fn restore(self, previous: Stored, registry: &ContentRegistry) -> Result<(), String> {
        if previous.restore_requirement_receiver() {
            return Ok(());
        }
        match (self, previous) {
            (Self::Campaign(field), Stored::Campaign(previous)) => field.restore(previous)?,
            (Self::Draw(draw), Stored::Draw(previous)) => draw.restore(previous)?,
            (Self::Meta(field), Stored::Meta(previous)) => field.restore(previous)?,
            (Self::Plans(field), previous) => field.restore(previous)?,
            (Self::F32(v), Stored::F32(p)) => *v = p,
            (Self::Interp(v), Stored::Interp(p)) => *v = p,
            (Self::InterpValue(v), Stored::InterpValue(p)) => *v = p,
            (Self::F32Cell(v), Stored::F32(p)) => v.set(p),
            (Self::F64(v), Stored::F64(p)) => *v = p,
            (Self::I32(v), Stored::I32(p)) => *v = p,
            (Self::PackedInt(v), Stored::I32(p)) => *v = p as u32,
            (Self::Usize(v) | Self::AttributeId(v), Stored::Usize(p)) => *v = p,
            (Self::OptionalAttributeId(v), Stored::OptionalUsize(p)) => *v = p,
            (Self::Bool(v), Stored::Bool(p)) => *v = p,
            (Self::OptionalBlockFlag(v), Stored::OptionalBlockFlag(p)) => *v = p,
            (Self::OptionalTeam(v), Stored::OptionalTeam(p)) => *v = p,
            (Self::Rect(v), Stored::Rect(p)) => *v = p,
            (Self::UnitSort(v), Stored::UnitSort(p)) => *v = p,
            (Self::Difficulty(v), Stored::Difficulty(p)) => *v = p,
            (Self::UnitKind(v), Stored::UnitKind(p)) => *v = p,
            (Self::Controller(v), Stored::Controller(p)) => *v = p,
            (Self::AiController(v), Stored::AiController(p)) => *v = p,
            (Self::Text(v), Stored::Text(p)) => *v = p,
            (Self::SoundName(v), Stored::Text(p)) => *v = p,
            (Self::SoundChoices(choices, scalar), Stored::SoundChoices(previous, name)) => {
                *choices = previous;
                if let (Some(target), Some(name)) = (scalar, name) {
                    *target = name;
                }
            }
            (Self::EffectName(v), Stored::Text(p)) => *v = p,
            (Self::OptionalEffectName(v), Stored::OptionalText(p)) => *v = p,
            (Self::OptionalText(v), Stored::OptionalText(p)) => *v = p,
            (Self::Color(v), Stored::Color(p)) => *v = p,
            (Self::Colors(v), Stored::Colors(p)) => *v = p,
            (Self::OptionalColor(v), Stored::OptionalColor(p)) => *v = p,
            (Self::TextureRegion(v), Stored::TextureRegion(p)) => *v = p,
            (Self::TextureRegions(v), Stored::TextureRegions(p)) => *v = p,
            (Self::TextureRegionRows(v), Stored::TextureRegionRows(p)) => *v = p,
            (Self::Block(v), Stored::Block(p)) => *v = p,
            (Self::OptionalBlock(v) | Self::Floor(v), Stored::OptionalBlock(p)) => *v = p,
            (Self::Blocks(v), Stored::Blocks(p)) => *v = p,
            (Self::Content(v, _), Stored::Content(p)) => *v = p,
            (Self::MassDriverBoltRef(v), Stored::Content(p)) => *v = p,
            (Self::OptionalContent(v, _), Stored::OptionalContent(p)) => *v = p,
            (Self::ContentSet(v, _), Stored::ContentSet(p)) => *v = p,
            (Self::UnlockableSet(v), Stored::UnlockableSet(p)) => *v = p,
            (Self::ContentVec(v, _), Stored::ContentVec(p)) => *v = p,
            (Self::OptionalContentVec(v, _), Stored::OptionalContentVec(p)) => *v = p,
            (Self::ContentMap(v, _, _) | Self::ContentMapEntry(v, _, _), Stored::ContentMap(p)) => {
                *v = p
            }
            (
                Self::UnlockableBulletMap(v) | Self::UnlockableBulletEntry(v, _),
                Stored::UnlockableBulletMap(p),
            ) => *v = p,
            (Self::ContentFloatMap(v, _), Stored::ContentFloatMap(p)) => *v = p,
            (Self::OptionalContentFloatMap(v, _), Stored::OptionalContentFloatMap(p)) => *v = p,
            (Self::ContentFloatEntry(v, key), Stored::ContentFloatEntry(p)) => {
                if let Some(value) = p {
                    v.insert(key, value);
                } else {
                    v.remove(&key);
                }
            }
            (Self::F32Vec(v), Stored::F32Vec(p)) => *v = p,
            (Self::I32Vec(v), Stored::I32Vec(p)) => *v = p,
            (Self::PackedInts(v), Stored::I32Vec(p)) => {
                *v = p.into_iter().map(|pixel| pixel as u32).collect()
            }
            (Self::BoolVec(v), Stored::BoolVec(p)) => *v = p,
            (Self::BlockFlags(v), Stored::BlockFlags(p)) => *v = p,
            (Self::Rects(v), Stored::Rects(p)) => *v = p,
            (Self::ItemStacks(v), Stored::ItemStacks(p)) => *v = p,
            (Self::ItemStack(value), Stored::ItemStack(previous)) => *value = previous,
            (Self::LiquidStack(value), Stored::LiquidStack(previous)) => *value = previous,
            (Self::OutputSlot(linked, fields), Stored::OutputSlot(was_linked, previous)) => {
                fields.0.restore(*previous, registry)?;
                *linked = was_linked;
            }
            (Self::OutputMember(fields), previous) => {
                fields.0.restore(previous.clone(), registry)?;
                fields.1.restore(previous, registry)?;
            }
            (Self::OptionalItemStack(v), Stored::OptionalItemStack(p)) => *v = p,
            (Self::OptionalItemStacks(v), Stored::OptionalItemStacks(p)) => *v = p,
            (Self::OptionalLiquidStack(v), Stored::OptionalLiquidStack(p)) => *v = p,
            (Self::OptionalLiquidStacks(v), Stored::OptionalLiquidStacks(p)) => *v = p,
            (Self::LiquidStacks(v), Stored::LiquidStacks(p)) => *v = p,
            (Self::RequiredItems(v), Stored::RequiredItems(p)) => *v = p,
            (Self::RequiredLiquids(v), Stored::RequiredLiquids(p)) => *v = p,
            (Self::Abilities(v), Stored::Abilities(p)) => *v = p,
            (Self::Ability(v), Stored::Ability(p)) => *v = *p,
            (Self::Weapons(v), Stored::Weapons(p)) => *v = p,
            (Self::Weapon(v), Stored::Weapon(p)) => *v = *p,
            (Self::Patterns(v), Stored::Patterns(p)) => *v = p,
            (Self::Pattern(v), Stored::Pattern(p)) => *v = p,
            (Self::OptionalPattern(v), Stored::OptionalPattern(p)) => *v = p,
            (Self::Engines(v), Stored::Engines(p)) => *v = p,
            (Self::Engine(v), Stored::Engine(p)) => *v = p,
            (Self::Attributes(v), Stored::Attributes(p)) => *v = p,
            (Self::Attribute(v, index), Stored::F32(p)) => v.set(index, p),
            (Self::Consumers(world, reference), Stored::Consumers(previous)) => {
                super::patch_consumers::restore(world, &reference, previous, registry)
            }
            (Self::Consumer(value, _), Stored::Consumer(previous)) => *value = previous,
            (Self::TurretCoolant(value), Stored::TurretCoolant(previous)) => *value = previous,
            _ => return Err("Patch reset record no longer matches the live typed field".into()),
        }
        Ok(())
    }
    pub fn assign(self, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
        match self {
            Self::Campaign(field) => field.assign(value, registry)?,
            Self::Draw(draw) => draw.assign(value, registry, &mut Vec::new())?,
            Self::Meta(field) => field.assign(value, registry)?,
            Self::Plans(field) => field.assign(value, registry)?,
            Self::F32(v) => *v = super::block_content_fields::declared_float(value)?,
            Self::Interp(v) => *v = interpolation(value)?,
            Self::InterpValue(v) => *v = interpolation_value(value)?,
            Self::F32Cell(v) => v.set(super::block_content_fields::declared_float(value)?),
            Self::F64(v) => *v = number(value)?,
            Self::I32(v) => *v = integer(value)?,
            Self::PackedInt(v) => *v = integer(value)? as u32,
            Self::Usize(v) => {
                *v = usize::try_from(integer(value)?)
                    .map_err(|_| "Negative integer cannot be represented by this typed capacity")?;
            }
            Self::AttributeId(v) => *v = attribute_id(value, registry)?,
            Self::OptionalAttributeId(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(attribute_id(value, registry)?)
                };
            }
            Self::Bool(v) => *v = boolean(value)?,
            Self::OptionalBlockFlag(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(block_flag(value)?)
                };
            }
            Self::OptionalTeam(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    let team = match value {
                        Jval::Number(number) => {
                            let id = number.as_i64().ok_or("Team ID must be an integer")?;
                            u8::try_from(id).map_err(|_| "Team ID is outside 0..=255")?
                        }
                        Jval::String(name) => {
                            if let Some(team) = crate::game::Team::all()
                                .iter()
                                .find(|team| team.name == *name)
                            {
                                team.id
                            } else {
                                let id = name.parse::<u16>().map_err(|_| {
                                    format!("Unknown team '{name}'")
                                })?;
                                u8::try_from(id).map_err(|_| "Team ID is outside 0..=255")?
                            }
                        }
                        _ => return Err("Team must be a name, numeric ID, or null".into()),
                    };
                    Some(team)
                };
            }
            Self::Rect(v) => *v = rect(value)?,
            Self::UnitSort(v) => *v = unit_sort(value)?,
            Self::Difficulty(target) => {
                *target = match string(value)?.as_str() {
                    "casual" => crate::game::Difficulty::Casual,
                    "easy" => crate::game::Difficulty::Easy,
                    "normal" => crate::game::Difficulty::Normal,
                    "hard" => crate::game::Difficulty::Hard,
                    "eradication" => crate::game::Difficulty::Eradication,
                    name => return Err(format!("Unknown Difficulty '{name}'")),
                }
            }
            Self::UnitKind(v) => *v = unit_kind(value)?,
            Self::Controller(v) => *v = ControllerSelection::Always(controller(value)?),
            Self::AiController(v) => *v = Some(controller(value)?),
            Self::Text(v) => *v = string(value)?,
            Self::EffectName(v) => *v = read_effect(value, registry)?,
            Self::OptionalEffectName(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(read_effect(value, registry)?)
                };
            }
            Self::SoundName(v) => {
                if let Some(warning) = assign_sound(v, value, registry, registry.patch_audio())? {
                    crate::arc::util::log::warn!("{warning}");
                }
            }
            Self::SoundChoices(choices, scalar) => {
                if let Some(warning) =
                    assign_sound_choices(choices, scalar, value, registry, registry.patch_audio())?
                {
                    crate::arc::util::log::warn!("{warning}");
                }
            }
            Self::OptionalText(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(string(value)?)
                }
            }
            Self::Color(v) => *v = color(value)?,
            Self::Colors(v) => *v = array(value)?.iter().map(color).collect::<Result<_, _>>()?,
            field @ (Self::TextureRegion(_) | Self::TextureRegions(_) | Self::TextureRegionRows(_)) => {
                field.read_regions(value, registry, false, |warning| {
                    crate::arc::util::log::warn!("{warning}");
                })?;
            }
            Self::OptionalColor(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(color(value)?)
                }
            }
            Self::Block(v) => {
                *v = registry.block_reference(content(value, ContentType::Block, registry)?);
            }
            // ContentParser maps Block.class, but not its Floor subclasses.
            // An existing floor can still be the receiver of a nested patch.
            Self::Floor(_) => return Err("No content type for class: Floor".into()),
            Self::Blocks(v) => *v = block_sequence(array(value)?, registry)?,
            Self::OptionalBlock(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(registry.block_reference(content(value, ContentType::Block, registry)?))
                };
            }
            Self::Content(v, kind) => *v = content(value, kind, registry)?,
            Self::MassDriverBoltRef(_) => return Err("MassDriverBolt replacement requires the live CombatWorld owner".into()),
            Self::OptionalContent(v, kind) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(content(value, kind, registry)?)
                }
            }
            Self::ContentSet(v, kind) => {
                *v = array(value)?
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::UnlockableSet(v) => *v = unlockable_set(array(value)?, registry)?,
            Self::ContentVec(v, kind) => {
                *v = array(value)?
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::OptionalContentVec(v,kind) => *v=if matches!(value,Jval::Null) {None} else {Some(array(value)?.iter().map(|value|content(value,kind,registry)).collect::<Result<_,_>>()?)},
            Self::ContentMap(target, key_kind, value_kind) => {
                let Jval::Object(values) = value else {
                    return Err("Expected map object".into());
                };
                *target = values
                    .iter()
                    .map(|(key, value)| {
                        Ok((
                            content(&Jval::String(key.clone()), key_kind, registry)?,
                            content(value, value_kind, registry)?,
                        ))
                    })
                    .collect::<Result<_, String>>()?;
            }
            Self::ContentMapEntry(_, _, _) => {
                return Err("Content map entry assignment requires a scalar value".into());
            }
            Self::UnlockableBulletMap(_) | Self::UnlockableBulletEntry(_, _) => {
                return Err("UnlockableContent bullet map replacement requires the live typed content owner".into());
            }
            Self::ContentFloatMap(v, kind) => {
                let Jval::Object(fields) = value else {
                    return Err("Expected map object".into());
                };
                *v = fields
                    .iter()
                    .map(|(key, value)| {
                        Ok((
                            content(&Jval::String(key.clone()), kind, registry)?,
                            number(value)? as f32,
                        ))
                    })
                    .collect::<Result<_, String>>()?;
            }
            Self::OptionalContentFloatMap(v, kind) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    let Jval::Object(fields) = value else {
                        return Err("Expected map object or null".into());
                    };
                    Some(
                        fields
                            .iter()
                            .map(|(key, value)| {
                                Ok((
                                    content(&Jval::String(key.clone()), kind, registry)?,
                                    number(value)? as f32,
                                ))
                            })
                            .collect::<Result<_, String>>()?,
                    )
                };
            }
            Self::ContentFloatEntry(v, key) => {
                if matches!(value,Jval::String(value) if value=="-") {
                    v.remove(&key);
                } else {
                    v.insert(key, number(value)? as f32);
                }
            }
            Self::F32Vec(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| number(value).map(|value| value as f32))
                    .collect::<Result<_, _>>()?
            }
            Self::I32Vec(v) => {
                *v = array(value)?
                    .iter()
                    .map(integer)
                    .collect::<Result<_, _>>()?
            }
            Self::PackedInts(v) => {
                *v = array(value)?
                    .iter()
                    .map(|pixel| integer(pixel).map(|v| v as u32))
                    .collect::<Result<_, _>>()?
            }
            Self::BoolVec(v) => {
                *v = array(value)?
                    .iter()
                    .map(boolean)
                    .collect::<Result<_, _>>()?
            }
            Self::BlockFlags(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| {
                        if matches!(value, Jval::Null) {
                            Ok(None)
                        } else {
                            block_flag(value).map(Some)
                        }
                    })
                    .collect::<Result<_, String>>()?
            }
            Self::Rects(v) => {
                *v = array(value)?
                    .iter()
                    .map(rect)
                    .collect::<Result<_, String>>()?
            }
            Self::ItemStacks(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| item_stack(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::ItemStack(stack) => *stack = item_stack(value, registry)?,
            Self::LiquidStack(stack) => *stack = liquid_stack(value, registry)?,
            Self::OutputSlot(linked, fields) => {
                fields.0.assign(value, registry)?;
                *linked = false;
            }
            Self::OutputMember(fields) => {
                fields.0.assign(value, registry)?;
                fields.1.assign(value, registry)?;
            }
            Self::OptionalItemStack(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(item_stack(value, registry)?)
                };
            }
            Self::OptionalItemStacks(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(
                        array(value)?
                            .iter()
                            .map(|value| item_stack(value, registry))
                            .collect::<Result<_, _>>()?,
                    )
                }
            }
            Self::OptionalLiquidStack(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(liquid_stack(value, registry)?)
                };
            }
            Self::OptionalLiquidStacks(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(
                        array(value)?
                            .iter()
                            .map(|value| liquid_stack(value, registry))
                            .collect::<Result<_, _>>()?,
                    )
                };
            }
            Self::LiquidStacks(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| liquid_stack(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::RequiredItems(v) => *v = RequirementArray::new(array(value)?.iter().map(|value| item_stack(value, registry)).collect::<Result<_, _>>()?),
            Self::RequiredLiquids(v) => *v = RequirementArray::new(array(value)?.iter().map(|value| liquid_stack(value, registry)).collect::<Result<_, _>>()?),
            Self::RequiredItemEntry(v, index) => v.borrow_mut()[index] = RequirementRef::new(item_stack(value, registry)?),
            Self::RequiredLiquidEntry(v, index) => v.borrow_mut()[index] = RequirementRef::new(liquid_stack(value, registry)?),
            Self::RequiredItemField(stack, RequirementMember::Content) => stack.borrow_mut().item = content(value, ContentType::Item, registry)?,
            Self::RequiredItemField(stack, RequirementMember::Amount) => stack.borrow_mut().amount = integer(value)?,
            Self::RequiredLiquidField(stack, RequirementMember::Content) => stack.borrow_mut().liquid = content(value, ContentType::Liquid, registry)?,
            Self::RequiredLiquidField(stack, RequirementMember::Amount) => stack.borrow_mut().amount = number(value)? as f32,
            Self::Abilities(v) => {
                super::patch_abilities::read_abilities(v, value, registry, None, &mut Vec::new())?;
            }
            Self::Ability(v) => {
                *v = super::patch_abilities::construct(value, registry, None, &mut Vec::new())?;
            }
            Self::Weapons(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| weapon(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::Weapon(v) => *v = weapon(value, registry)?,
            Self::Patterns(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| super::patch_patterns::construct(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::Pattern(v) => *v = super::patch_patterns::construct(value, registry)?,
            Self::OptionalPattern(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(super::patch_patterns::construct(value, registry)?)
                }
            }
            Self::Engines(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| engine(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::Engine(v) => *v = engine(value, registry)?,
            Self::Attribute(v, index) => {
                if !matches!(value, Jval::Number(_)) {
                    return Err(format!("Attribute value must be a number: '{}'", value.to_plain()));
                }
                v.set(index, number(value)? as f32);
            }
            Self::Attributes(v) => {
                let Jval::Object(values) = value else {
                    return Err("Attributes must be an object".into());
                };
                let mut next = v.clone();
                next.resize(registry.attribute_count());
                next.clear();
                for (name, value) in values {
                    let index = registry.attribute_id(name);
                    next.resize(registry.attribute_count());
                    next.set(index, number(value)? as f32);
                }
                *v = next;
            }
            Self::Object(_) => {
                return Err(
                    "New object requires a supported concrete ContentParser constructor".into(),
                );
            }
            Self::Consumers(world,reference) => super::patch_consumers::apply(world,&reference,value,registry)?,
            Self::Consumer(target, class) => {
                *target = match value {
                    Jval::Null => None,
                    _ => Some(ConsumerRef::new(super::block_content::consumers::read_concrete(
                        class, value, registry,
                    )?)),
                };
            }
            Self::TurretCoolant(target) => {
                *target = match value {
                    Jval::Null => None,
                    _ => Some(super::block_content::consumers::read_coolant(value, registry)?),
                };
            }
        }
        Ok(())
    }
    pub fn append(self, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
        if let Self::OutputSlot(_, fields) = self {
            // Appending copies the array but retains all existing stack objects.
            return fields.0.append(value, registry);
        }
        let values = match value {
            Jval::Array(values) => values.as_slice(),
            value => std::slice::from_ref(value),
        };
        match self {
            Self::Campaign(field) => field.append(values, registry)?,
            Self::Draw(draw) => draw.append(values, registry, &mut Vec::new())?,
            Self::Meta(field) => field.append(values)?,
            Self::Plans(field) => field.append(value, values, registry)?,
            Self::Blocks(target) => target.extend(block_sequence(values, registry)?),
            Self::UnlockableSet(target) => target.extend(unlockable_set(values, registry)?),
            Self::ContentSet(target, kind) => target.extend(
                values
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Colors(target) => {
                target.extend(values.iter().map(color).collect::<Result<Vec<_>, _>>()?)
            }
            field @ (Self::TextureRegions(_) | Self::TextureRegionRows(_)) => {
                field.read_regions(value, registry, true, |warning| {
                    crate::arc::util::log::warn!("{warning}");
                })?;
            }
            Self::ContentVec(target, kind) => target.extend(
                values
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::OptionalContentVec(target, kind) => target
                .as_mut()
                .ok_or("Cannot append to null content sequence")?
                .extend(
                    values
                        .iter()
                        .map(|value| content(value, kind, registry))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            Self::F32Vec(target) => target.extend(
                values
                    .iter()
                    .map(|value| number(value).map(|v| v as f32))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::I32Vec(target) => {
                target.extend(values.iter().map(integer).collect::<Result<Vec<_>, _>>()?)
            }
            Self::PackedInts(target) => target.extend(
                values
                    .iter()
                    .map(|pixel| integer(pixel).map(|v| v as u32))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::BoolVec(target) => {
                target.extend(values.iter().map(boolean).collect::<Result<Vec<_>, _>>()?)
            }
            Self::BlockFlags(target) => {
                target.extend(values.iter().map(|value| {
                    if matches!(value, Jval::Null) {
                        Ok(None)
                    } else {
                        block_flag(value).map(Some)
                    }
                }).collect::<Result<Vec<_>, String>>()?)
            }
            Self::Rects(target) => {
                target.extend(values.iter().map(rect).collect::<Result<Vec<_>, String>>()?)
            }
            Self::ItemStacks(target) => target.extend(
                values
                    .iter()
                    .map(|value| item_stack(value, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::OptionalItemStacks(target) => target
                .as_mut()
                .ok_or("Cannot append to null array")?
                .extend(
                    values
                        .iter()
                        .map(|value| item_stack(value, registry))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            Self::OptionalLiquidStacks(target) => target
                .as_mut()
                .ok_or("Cannot append to null array")?
                .extend(
                    values
                        .iter()
                        .map(|value| liquid_stack(value, registry))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            Self::LiquidStacks(target) => target.extend(
                values
                    .iter()
                    .map(|value| liquid_stack(value, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::RequiredItems(target) => {
                let added = values
                    .iter()
                    .map(|value| item_stack(value, registry).map(RequirementRef::new))
                    .collect::<Result<Vec<_>, _>>()?;
                let mut entries: Vec<_> = target.borrow().iter().cloned().collect();
                entries.extend(added);
                *target = RequirementArray::from_refs(entries);
            }
            Self::RequiredLiquids(target) => {
                let added = values
                    .iter()
                    .map(|value| liquid_stack(value, registry).map(RequirementRef::new))
                    .collect::<Result<Vec<_>, _>>()?;
                let mut entries: Vec<_> = target.borrow().iter().cloned().collect();
                entries.extend(added);
                *target = RequirementArray::from_refs(entries);
            }
            Self::Abilities(target) => super::patch_abilities::append(target, value, registry, None)?,
            Self::Weapons(target) => target.extend(
                values
                    .iter()
                    .map(|value| weapon(value, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Engines(target) => target.extend(
                values
                    .iter()
                    .map(|value| engine(value, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Patterns(target) => target.extend(
                values
                    .iter()
                    .map(|value| super::patch_patterns::construct(value, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            _ => return Err("'+' is valid only for arrays, sequences and sets".into()),
        }
        Ok(())
    }
}

// Seq<Block> retains each concrete block, including duplicates and retired
// patch objects whose ordinal has since been reused.
fn block_sequence(values: &[Jval], registry: &ContentRegistry) -> Result<Vec<ContentRef>, String> {
    values
        .iter()
        .map(|value| Ok(registry.block_reference(content(value, ContentType::Block, registry)?)))
        .collect()
}

pub(super) fn unlockable_value(name: &str, registry: &ContentRegistry) -> Result<ContentValue, String> {
    let key = unlockable(name, registry)?;
    Ok(if key.content_type == ContentType::Block {
        ContentValue::Block(registry.block_reference(key.id))
    } else {
        ContentValue::Other(key)
    })
}

fn unlockable_set(values: &[Jval], registry: &ContentRegistry) -> Result<HashSet<ContentValue>, String> {
    values.iter().map(|v| unlockable_value(&string(v)?, registry)).collect()
}

pub(super) fn index(name: &str, length: usize) -> Result<usize, String> {
    let index = name
        .parse::<i32>()
        .map_err(|_| format!("Invalid number for array access: '{name}'"))?;
    if index < 0 || index as usize >= length {
        return Err(format!(
            "Number outside of array bounds: '{name}' (length is {length})"
        ));
    }
    Ok(index as usize)
}
pub(crate) fn number(value: &Jval) -> Result<f64, String> {
    match value {
        Jval::Number(value) => value.as_f64().ok_or("Invalid JSON number".into()),
        Jval::String(value) => value
            .parse()
            .map_err(|_| format!("Invalid number '{value}'")),
        _ => Err("Expected number".into()),
    }
}
pub(super) fn integer(value: &Jval) -> Result<i32, String> {
    match value {
        // ContentParser.internalRead interprets any int array literal as
        // the bitwise union of the named public fields of Env.
        Jval::Array(values) => values.iter().try_fold(0, |mask, value| {
            let Jval::String(name) = value else {
                return Err("Integer bitfield values must all be strings".into());
            };
            Ok(mask | super::block_content_fields::env_bits(name)?)
        }),
        Jval::Number(value) => Ok(value.as_i64().map_or_else(
            || number(&Jval::Number(value.clone())).map(|n| n as i32),
            |n| Ok(n as i32),
        )?),
        Jval::String(value) => value
            .parse()
            .map_err(|_| format!("Invalid integer '{value}'")),
        _ => Err("Expected integer".into()),
    }
}
fn boolean(value: &Jval) -> Result<bool, String> {
    match value {
        Jval::Bool(value) => Ok(*value),
        Jval::String(value) => Ok(value.eq_ignore_ascii_case("true")),
        _ => Err("Expected boolean".into()),
    }
}
fn unit_kind(value: &Jval) -> Result<UnitEntityKind, String> {
    if matches!(value, Jval::Null) {
        return Ok(UnitEntityKind::Unit);
    }
    Ok(match string(value)?.as_str() {
        "flying" => UnitEntityKind::Unit,
        "mech" => UnitEntityKind::Mech,
        "legs" => UnitEntityKind::Legs,
        "naval" => UnitEntityKind::WaterMove,
        "payload" => UnitEntityKind::Payload,
        "missile" => UnitEntityKind::TimedKill,
        "tank" => UnitEntityKind::Tank,
        "hover" => UnitEntityKind::ElevationMove,
        "tether" => UnitEntityKind::BuildingTetherPayload,
        "crawl" => UnitEntityKind::Crawl,
        value => return Err(format!("Invalid unit type: '{value}'")),
    })
}

fn unit_sort(value: &Jval) -> Result<UnitSort, String> {
    let name = string(value)?;
    Ok(match name.as_str() {
        "closest" => UnitSort::Closest,
        "farthest" => UnitSort::Farthest,
        "strongest" => UnitSort::Strongest,
        "weakest" => UnitSort::Weakest,
        "mostArmor" => UnitSort::MostArmor,
        "leastArmor" => UnitSort::LeastArmor,
        "mostShield" => UnitSort::MostShield,
        "leastShield" => UnitSort::LeastShield,
        "grouped" => UnitSort::GROUPED,
        name => return Err(format!("Unknown UnitSort field '{name}'")),
    })
}
fn controller(value: &Jval) -> Result<ControllerFactory, String> {
    let name = string(value)?;
    let mut name = name.chars();
    let first = name.next();
    let name = first.map_or_else(String::new, |first| {
        first.to_uppercase().chain(name).collect()
    });
    Ok(match name.as_str() {
        "" | "FlyingAI" => ControllerFactory::Flying,
        "GroundAI" => ControllerFactory::Ground,
        "CommandAI" => ControllerFactory::Command,
        "MissileAI" => ControllerFactory::Missile,
        "SuicideAI" => ControllerFactory::Suicide,
        "BoostAI" => ControllerFactory::Boost,
        "DefenderAI" => ControllerFactory::Defender,
        "FlyingFollowAI" => ControllerFactory::FlyingFollow,
        "HugAI" => ControllerFactory::Hug,
        "CargoAI" => ControllerFactory::Cargo,
        "AssemblerAI" => ControllerFactory::Assembler,
        "RepairAI" => ControllerFactory::Repair,
        "MinerAI" => ControllerFactory::Miner,
        "BuilderAI" => ControllerFactory::Builder {
            always_flee: false,
            flee_range: 370.0,
            only_assist: false,
        },
        name => return Err(format!("Controller class '{name}' has no typed factory")),
    })
}
pub(crate) fn string(value: &Jval) -> Result<String, String> {
    match value {
        Jval::String(value) => Ok(value.clone()),
        Jval::Bool(value) => Ok(value.to_string()),
        Jval::Number(value) => Ok(value.to_string()),
        _ => Err("Expected scalar string".into()),
    }
}
fn color(value: &Jval) -> Result<Color, String> {
    Color::from_hex(&string(value)?).map_err(|error| format!("Invalid color: {error}"))
}
static NEXT_INLINE_EFFECT: AtomicU64 = AtomicU64::new(0);
static INLINE_EFFECTS: std::sync::OnceLock<std::sync::Mutex<BTreeMap<String, Jval>>> =
    std::sync::OnceLock::new();

fn inline_effects() -> &'static std::sync::Mutex<BTreeMap<String, Jval>> {
    INLINE_EFFECTS.get_or_init(|| std::sync::Mutex::new(BTreeMap::new()))
}

/// A parsed constructor keeps the Java Effect class-parser branches that have a
/// corresponding renderer/runtime representation. A JSON object constructs
/// its parent first, while the array form constructs children first.
pub(crate) enum InlineEffect {
    Basic(Effect),
    Particle(ParticleEffect),
    Wave(WaveEffect),
    Triangle(TriangleEffect),
    Explosion(ExplosionEffect),
    Noise { effect: NoiseEffect, base: Effect },
    Seq { children: Vec<String>, base: Effect },
    Multi { children: Vec<String>, base: Effect },
    Wrap {
        base: Effect,
        effect: String,
        color: Color,
        rotation: f32,
    },
    Radial {
        base: Effect,
        effect: String,
        amount: i32,
        spacing: f32,
        rotation_offset: f32,
        length_offset: f32,
        effect_rotation_offset: f32,
    },
    Sound {
        sounds: Vec<String>,
        random_sound: bool,
        min_pitch: f32,
        max_pitch: f32,
        min_volume: f32,
        max_volume: f32,
        effect: String,
        base: Effect,
    },
}

pub(crate) fn inline_effect_source(name: &str) -> Option<Jval> {
    inline_effects().lock().unwrap().get(name).cloned()
}

pub(crate) fn parse_inline_effect(value: &Jval) -> Result<InlineEffect, String> {
    use crate::entities::effect::EffectRenderer;

    if let Jval::Array(children) = value {
        return Ok(InlineEffect::Multi {
            base: Effect::new("", 50.0, 0.0, inline_empty_renderer),
            children: children.iter().map(effect_reference).collect::<Result<_, _>>()?,
        });
    }
    let Jval::Object(fields) = value else {
        return Err("Effect constructor requires an object or array".into());
    };
    let raw_type = fields
        .iter()
        .find(|(name, _)| name == "type")
        .map(|(_, value)| string(value))
        .transpose()?
        .unwrap_or_default();
    let mut class = raw_type.clone();
    if let Some(first) = class.chars().next() {
        if first.is_ascii_lowercase() {
            class.replace_range(..first.len_utf8(), &first.to_ascii_uppercase().to_string());
        }
    }
    let class = class.rsplit('.').next().unwrap_or(class.as_str());
    if raw_type.contains('.') && raw_type != format!("mindustry.entities.effect.{class}") {
        return Err(format!(
            "Qualified Effect class '{raw_type}' has no typed constructor"
        ));
    }
    let mut object_fields: Vec<_> = fields.iter().filter(|(name, _)| name != "type").collect();

    if class == "MultiEffect" {
        let children = object_fields
            .iter()
            .find(|(name, _)| *name == "effects")
            .map(|(_, value)| array(value))
            .transpose()?
            .unwrap_or(&[]);
        let mut base = Effect::new("", 50.0, 0.0, inline_empty_renderer);
        for (name, value) in object_fields.drain(..) {
            assign_effect_base(&mut base, name, value)?;
        }
        return Ok(InlineEffect::Multi {
            base,
            children: children.iter().map(effect_reference).collect::<Result<_, _>>()?,
        });
    }

    // ContentParser.resolve falls back to ParticleEffect for an unknown simple
    // class; an explicitly qualified class must exist in the typed map.
    let mapped_effect = matches!(
        class,
        "ExplosionEffect"
            | "MultiEffect"
            | "NoiseEffect"
            | "ParticleEffect"
            | "RadialEffect"
            | "SeqEffect"
            | "SoundEffect"
            | "TriangleEffect"
            | "WaveEffect"
            | "WrapEffect"
    );
    let default_particle = class.is_empty()
        || class == "ParticleEffect"
        || (!mapped_effect && !raw_type.contains('.'));
    if class == "SoundEffect" {
        let mut base = Effect::new("", 50.0, 0.0, inline_empty_renderer as EffectRenderer);
        base.start_delay = -1.0;
        let mut sounds = vec!["none".to_owned()];
        let mut random_sound = false;
        let mut min_pitch = 0.8;
        let mut max_pitch = 1.2;
        let mut min_volume = 1.0;
        let mut max_volume = 1.0;
        let mut effect = None;
        for (name, value) in object_fields.drain(..) {
            if assign_effect_base(&mut base, name, value)? {
                continue;
            }
            match name.as_str() {
                "sound" => match value {
                    Jval::String(sound) => {
                        sounds = vec![sound.clone()];
                        random_sound = false;
                    }
                    Jval::Array(sounds_value) => {
                        sounds = sounds_value.iter().map(string).collect::<Result<_, _>>()?;
                        random_sound = true;
                    }
                    _ => return Err("SoundEffect sound requires a sound name or array".into()),
                },
                "minPitch" => min_pitch = number(value)? as f32,
                "maxPitch" => max_pitch = number(value)? as f32,
                "minVolume" => min_volume = number(value)? as f32,
                "maxVolume" => max_volume = number(value)? as f32,
                "effect" => effect = Some(effect_reference(value)?),
                _ => {}
            }
        }
        return Ok(InlineEffect::Sound {
            sounds,
            random_sound,
            min_pitch,
            max_pitch,
            min_volume,
            max_volume,
            effect: effect.ok_or_else(|| "SoundEffect requires an effect".to_owned())?,
            base,
        });
    }
    if class == "NoiseEffect" {
        let mut effect = NoiseEffect::default();
        let mut base = NoiseEffect::base();
        for (name, value) in object_fields.drain(..) {
            if assign_effect_base(&mut base, name, value)? {
                continue;
            }
            match name.as_str() {
                "noisePath" => effect.noise_path = string(value)?,
                "color" => effect.color = optional_color(value)?,
                "noiseScl" => effect.noise_scl = number(value)? as f32,
                "opacity" => effect.opacity = number(value)? as f32,
                "baseSpeed" => effect.base_speed = number(value)? as f32,
                "intensity" => effect.intensity = number(value)? as f32,
                "windX" => effect.wind.x = number(value)? as f32,
                "windY" => effect.wind.y = number(value)? as f32,
                "layers" => effect.layers = integer(value)?,
                "layerSpeedMul" => effect.layer_speed_mul = number(value)? as f32,
                "layerAlphaMul" => effect.layer_alpha_mul = number(value)? as f32,
                "layerSclMul" => effect.layer_scl_mul = number(value)? as f32,
                "layerColorMul" => effect.layer_color_mul = number(value)? as f32,
                _ => {}
            }
        }
        // NoiseEffect keeps the inherited fields in its typed definition so
        // callers can construct it directly, while `base` is the live Effect
        // object that carries those fields through registration. Mirror the
        // parsed base values before conversion; otherwise `into_effect` would
        // restore NoiseEffect's defaults and discard mod supplied lifetime,
        // clip, delay, layer and parent settings.
        effect.lifetime = base.lifetime;
        effect.clip = base.clip;
        effect.start_delay = base.start_delay;
        effect.base_rotation = base.base_rotation;
        effect.follow_parent = base.follow_parent;
        effect.rot_with_parent = base.rot_with_parent;
        effect.layer = base.layer;
        effect.layer_duration = base.layer_duration;
        return Ok(InlineEffect::Noise { effect, base });
    }
    if class == "SeqEffect" {
        let mut base = SeqEffect::base();
        let children = object_fields
            .iter()
            .find(|(name, _)| *name == "effects")
            .map(|(_, value)| array(value))
            .transpose()?
            .unwrap_or(&[]);
        for (name, value) in object_fields.drain(..) {
            if name != "effects" {
                let _ = assign_effect_base(&mut base, name, value)?;
            }
        }
        return Ok(InlineEffect::Seq {
            children: children.iter().map(effect_reference).collect::<Result<_, _>>()?,
            base,
        });
    }
    let mut particle = default_particle.then(ParticleEffect::new);
    let mut wave = (class == "WaveEffect").then(WaveEffect::new);
    let mut triangle = (class == "TriangleEffect").then(TriangleEffect::new);
    let mut explosion = (class == "ExplosionEffect").then(ExplosionEffect::new);
    let mut base = explosion
        .as_ref()
        .map(|effect| effect.base.clone())
        .or_else(|| particle.as_ref().map(|effect| effect.base.clone()))
        .or_else(|| wave.as_ref().map(|effect| effect.base.clone()))
        .or_else(|| triangle.as_ref().map(|effect| effect.base.clone()))
        .unwrap_or_else(|| Effect::new("", 50.0, 0.0, inline_empty_renderer as EffectRenderer));
    let mut wrap = if class == "WrapEffect" {
        Some(("none".to_owned(), Color::WHITE, 0.0))
    } else {
        None
    };
    let mut radial = if class == "RadialEffect" {
        base.clip = 100.0;
        Some(("none".to_owned(), 4, 90.0, 0.0, 0.0, 0.0))
    } else {
        None
    };
    let supported = particle.is_some()
        || wave.is_some()
        || triangle.is_some()
        || explosion.is_some()
        || wrap.is_some()
        || radial.is_some();
    if !supported {
        return Err(format!(
            "Effect class '{raw_type}' has no typed constructor"
        ));
    }

    for (name, value) in object_fields.drain(..) {
        if assign_effect_base(&mut base, name, value)? {
            continue;
        }
        if let Some(effect) = particle.as_mut() {
            if assign_particle_effect(effect, name, value)? {
                continue;
            }
        }
        if let Some(effect) = wave.as_mut() {
            if assign_wave_effect(effect, name, value)? {
                continue;
            }
        }
        if let Some(effect) = triangle.as_mut() {
            if assign_triangle_effect(effect, name, value)? {
                continue;
            }
        }
        if let Some(effect) = explosion.as_mut() {
            if assign_explosion_effect(effect, name, value)? {
                continue;
            }
        }
        if let Some((effect, color, rotation)) = wrap.as_mut() {
            match name.as_str() {
                "effect" => *effect = effect_reference(value)?,
                "color" => *color = color_value(value)?,
                "rotation" => *rotation = number(value)? as f32,
                _ => {}
            }
            continue;
        }
        if let Some((
            effect,
            amount,
            spacing,
            rotation_offset,
            length_offset,
            effect_rotation_offset,
        )) = radial.as_mut()
        {
            match name.as_str() {
                "effect" => *effect = effect_reference(value)?,
                "amount" => *amount = integer(value)?,
                "rotationSpacing" => *spacing = number(value)? as f32,
                "rotationOffset" => *rotation_offset = number(value)? as f32,
                "lengthOffset" => *length_offset = number(value)? as f32,
                "effectRotationOffset" => *effect_rotation_offset = number(value)? as f32,
                _ => {}
            }
        }
    }
    if let Some(mut effect) = particle {
        effect.base = base;
        return Ok(InlineEffect::Particle(effect));
    }
    if let Some(mut effect) = wave {
        effect.base = base;
        return Ok(InlineEffect::Wave(effect));
    }
    if let Some(mut effect) = triangle {
        effect.base = base;
        return Ok(InlineEffect::Triangle(effect));
    }
    if let Some(mut effect) = explosion {
        effect.base = base;
        return Ok(InlineEffect::Explosion(effect));
    }
    if let Some((effect, color, rotation)) = wrap {
        return Ok(InlineEffect::Wrap {
            base,
            effect,
            color,
            rotation,
        });
    }
    if let Some((effect, amount, spacing, rotation_offset, length_offset, effect_rotation_offset)) =
        radial
    {
        return Ok(InlineEffect::Radial {
            base,
            effect,
            amount,
            spacing,
            rotation_offset,
            length_offset,
            effect_rotation_offset,
        });
    }
    Ok(InlineEffect::Basic(base))
}

fn inline_empty_renderer(
    _: &mut EffectContainer<'_>,
    _: &mut crate::graphics::DrawList,
    _: &mut crate::graphics::light_renderer::LightRenderer,
    _: &crate::graphics::light_renderer::Lighting,
) {
}

fn assign_effect_base(effect: &mut Effect, name: &str, value: &Jval) -> Result<bool, String> {
    match name {
        "lifetime" => effect.lifetime = number(value)? as f32,
        "clip" => effect.clip = number(value)? as f32,
        "startDelay" => effect.start_delay = number(value)? as f32,
        "baseRotation" => effect.base_rotation = number(value)? as f32,
        "followParent" => effect.follow_parent = boolean(value)?,
        "rotWithParent" => effect.rot_with_parent = boolean(value)?,
        "layer" => effect.layer = number(value)? as f32,
        "layerDuration" => effect.layer_duration = number(value)? as f32,
        _ => return Ok(false),
    }
    Ok(true)
}

fn assign_particle_effect(
    effect: &mut ParticleEffect,
    name: &str,
    value: &Jval,
) -> Result<bool, String> {
    match name {
        "colorFrom" => effect.color_from = color_value(value)?,
        "colorTo" => effect.color_to = color_value(value)?,
        "particles" => effect.particles = integer(value)?,
        "randLength" => effect.rand_length = boolean(value)?,
        "casingFlip" => effect.casing_flip = boolean(value)?,
        "cone" => effect.cone = number(value)? as f32,
        "length" => effect.length = number(value)? as f32,
        "baseLength" => effect.base_length = number(value)? as f32,
        "interp" => effect.interp = interpolation_value(value)?,
        "sizeInterp" => effect.size_interp = optional_interp(value)?,
        "colorInterp" => effect.color_interp = optional_interp(value)?,
        "offsetX" => effect.offset_x = number(value)? as f32,
        "offsetY" => effect.offset_y = number(value)? as f32,
        "lightScl" => effect.light_scl = number(value)? as f32,
        "lightOpacity" => effect.light_opacity = number(value)? as f32,
        "lightColor" => effect.light_color = optional_color(value)?,
        "spin" => effect.spin = number(value)? as f32,
        "sizeFrom" => effect.size_from = number(value)? as f32,
        "sizeTo" => effect.size_to = number(value)? as f32,
        "sizeChangeStart" => effect.size_change_start = number(value)? as f32,
        "widthChangeStart" => effect.width_change_start = number(value)? as f32,
        "heightChangeStart" => effect.height_change_start = number(value)? as f32,
        "useRotation" => effect.use_rotation = boolean(value)?,
        "offset" => effect.offset = number(value)? as f32,
        "region" => effect.region = string(value)?,
        "widthFrom" => effect.width_from = number(value)? as f32,
        "widthTo" => effect.width_to = number(value)? as f32,
        "heightFrom" => effect.height_from = number(value)? as f32,
        "heightTo" => effect.height_to = number(value)? as f32,
        "widthInterp" => effect.width_interp = optional_interp(value)?,
        "heightInterp" => effect.height_interp = optional_interp(value)?,
        "line" => effect.line = boolean(value)?,
        "strokeFrom" => effect.stroke_from = number(value)? as f32,
        "strokeTo" => effect.stroke_to = number(value)? as f32,
        "lenFrom" => effect.len_from = number(value)? as f32,
        "lenTo" => effect.len_to = number(value)? as f32,
        "cap" => effect.cap = boolean(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn assign_wave_effect(effect: &mut WaveEffect, name: &str, value: &Jval) -> Result<bool, String> {
    match name {
        "colorFrom" => effect.color_from = color_value(value)?,
        "colorTo" => effect.color_to = color_value(value)?,
        "lightColor" => effect.light_color = optional_color(value)?,
        "sizeFrom" => effect.size_from = number(value)? as f32,
        "sizeTo" => effect.size_to = number(value)? as f32,
        "lightScl" => effect.light_scl = number(value)? as f32,
        "lightOpacity" => effect.light_opacity = number(value)? as f32,
        "sides" => effect.sides = integer(value)?,
        "rotation" => effect.rotation = number(value)? as f32,
        "strokeFrom" => effect.stroke_from = number(value)? as f32,
        "strokeTo" => effect.stroke_to = number(value)? as f32,
        "interp" => effect.interp = interpolation_value(value)?,
        "lightInterp" => effect.light_interp = interpolation_value(value)?,
        "offsetX" => effect.offset_x = number(value)? as f32,
        "offsetY" => effect.offset_y = number(value)? as f32,
        _ => return Ok(false),
    }
    Ok(true)
}

fn assign_triangle_effect(
    effect: &mut TriangleEffect,
    name: &str,
    value: &Jval,
) -> Result<bool, String> {
    match name {
        "colorFrom" => effect.color_from = color_value(value)?,
        "colorTo" => effect.color_to = color_value(value)?,
        "flippable" => effect.flippable = boolean(value)?,
        "interp" => effect.interp = interpolation_value(value)?,
        "widthInterp" => effect.width_interp = optional_interp(value)?,
        "heightInterp" => effect.height_interp = optional_interp(value)?,
        "colorInterp" => effect.color_interp = optional_interp(value)?,
        "startX" => effect.start_x = number(value)? as f32,
        "startY" => effect.start_y = number(value)? as f32,
        "endX" => effect.end_x = number(value)? as f32,
        "endY" => effect.end_y = number(value)? as f32,
        "lightScl" => effect.light_scl = number(value)? as f32,
        "lightOpacityFrom" => effect.light_opacity_from = number(value)? as f32,
        "lightOpacityTo" => effect.light_opacity_to = number(value)? as f32,
        "lightColor" => effect.light_color = optional_color(value)?,
        "widthFrom" => effect.width_from = number(value)? as f32,
        "widthTo" => effect.width_to = number(value)? as f32,
        "heightFrom" => effect.height_from = number(value)? as f32,
        "heightTo" => effect.height_to = number(value)? as f32,
        "useRotation" => effect.use_rotation = boolean(value)?,
        "spin" => effect.spin = integer(value)?,
        "offset" => effect.offset = number(value)? as f32,
        _ => return Ok(false),
    }
    Ok(true)
}

fn assign_explosion_effect(
    effect: &mut ExplosionEffect,
    name: &str,
    value: &Jval,
) -> Result<bool, String> {
    match name {
        "waveColor" => effect.wave_color = color_value(value)?,
        "smokeColor" => effect.smoke_color = color_value(value)?,
        "sparkColor" => effect.spark_color = color_value(value)?,
        "waveLife" => effect.wave_life = number(value)? as f32,
        "waveStroke" => effect.wave_stroke = number(value)? as f32,
        "waveRad" => effect.wave_rad = number(value)? as f32,
        "waveRadBase" => effect.wave_rad_base = number(value)? as f32,
        "sparkStroke" => effect.spark_stroke = number(value)? as f32,
        "sparkRad" => effect.spark_rad = number(value)? as f32,
        "sparkLen" => effect.spark_len = number(value)? as f32,
        "smokeSize" => effect.smoke_size = number(value)? as f32,
        "smokeSizeBase" => effect.smoke_size_base = number(value)? as f32,
        "smokeRad" => effect.smoke_rad = number(value)? as f32,
        "smokes" => effect.smokes = integer(value)?,
        "sparks" => effect.sparks = integer(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn optional_interp(value: &Jval) -> Result<Option<crate::arc::math::Interp>, String> {
    if matches!(value, Jval::Null) {
        Ok(None)
    } else {
        interpolation_value(value).map(Some)
    }
}
fn optional_color(value: &Jval) -> Result<Option<Color>, String> {
    if matches!(value, Jval::Null) {
        Ok(None)
    } else {
        color_value(value).map(Some)
    }
}
fn color_value(value: &Jval) -> Result<Color, String> {
    Color::from_hex(&string(value)?).map_err(|error| format!("Invalid color: {error}"))
}

fn read_effect(value: &Jval, registry: &ContentRegistry) -> Result<String, String> {
    let name = effect_name(value, Some(registry))?;
    if !matches!(value, Jval::String(_)) {
        registry.inline_effects.borrow_mut().push(name.clone());
    }
    Ok(name)
}

fn effect_reference(value: &Jval) -> Result<String, String> {
    effect_name(value, None)
}

fn effect_name(value: &Jval, registry: Option<&ContentRegistry>) -> Result<String, String> {
    if let Jval::String(name) = value {
        if inline_effects().lock().unwrap().contains_key(name) {
            return Ok(name.clone());
        }
        if !super::patch_assets::VANILLA_EFFECTS.contains(&name.as_str()) {
            return Err(format!("Unknown Fx field '{name}'"));
        }
        return Ok(name.clone());
    }
    let source = match value {
        Jval::Array(values) => Jval::Array(
            values
                .iter()
                .map(|value| effect_name(value, registry))
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .map(Jval::String)
                .collect(),
        ),
        Jval::Object(values) => {
            let mut values = values.clone();
            let sound_effect = values.iter().any(|(name, value)| {
                name == "type" && matches!(value, Jval::String(class)
                    if matches!(class.as_str(), "SoundEffect" | "soundEffect"
                        | "mindustry.entities.effect.SoundEffect"))
            });
            for (name, value) in &mut values {
                if name == "effect" {
                    *value = Jval::String(effect_name(value, registry)?);
                } else if name == "effects" {
                    let children = array(value)?;
                    *value = Jval::Array(
                        children
                            .iter()
                            .map(|value| effect_name(value, registry))
                            .collect::<Result<Vec<_>, _>>()?
                            .into_iter()
                            .map(Jval::String)
                            .collect(),
                    );
                } else if name == "sound" && sound_effect && let Some(registry) = registry {
                    // Sound assets are requested during the mod field pass.
                    let mut sound = String::new();
                    Field::SoundName(&mut sound).assign(value, registry)?;
                    *value = Jval::String(sound);
                }
            }
            Jval::Object(values)
        }
        _ => return Err("Effect reference must be an Fx name, object, or array".into()),
    };
    // Parse at assignment time so unsupported classes and malformed supported
    // constructor fields are reported by the patch rather than at first render.
    let _ = parse_inline_effect(&source)?;
    let id = NEXT_INLINE_EFFECT.fetch_add(1, Ordering::Relaxed);
    let name = format!("inline-effect-{id}");
    inline_effects()
        .lock()
        .unwrap()
        .insert(name.clone(), source);
    Ok(name)
}

fn attribute_id(value: &Jval, registry: &ContentRegistry) -> Result<usize, String> {
    let name = string(value)?;
    Ok(registry.attribute_id(&name))
}
pub(crate) fn content(
    value: &Jval,
    kind: ContentType,
    registry: &ContentRegistry,
) -> Result<ContentId, String> {
    let name = string(value)?;
    // StatusEffect has a dedicated class parser using locate (vanilla first).
    // Other Content fields use internalRead, which prefers the current mod.
    let transformed = registry.transform_name(&name);
    let id = match kind {
        ContentType::UnitCommand | ContentType::UnitStance => registry.id(kind, &name),
        ContentType::Status => registry
            .id(kind, &name)
            .or_else(|| registry.id(kind, &transformed)),
        _ => registry
            .id(kind, &transformed)
            .or_else(|| registry.id(kind, &name)),
    };
    id.ok_or_else(|| format!("Unknown {} content '{name}'", kind.name()))
}
fn builtin_bullet(
    value: &Jval,
    bullets: Option<crate::content::bullets::Bullets>,
    registry: &ContentRegistry,
) -> Result<ContentId, String> {
    let Jval::String(name) = value else {
        return Err(
            "Inline BulletType constructor requires the live CombatWorld owner".into(),
        );
    };
    let symbol = name
        .strip_prefix("Bullets.")
        .or_else(|| name.strip_prefix("bullets."))
        .unwrap_or(name);
    if let Some(bullets) = bullets {
        if let Some(id) = match symbol {
            "placeholder" => Some(bullets.placeholder),
            "damageLightning" => Some(bullets.damage_lightning),
            "damageLightningGround" => Some(bullets.damage_lightning_ground),
            "damageLightningAir" => Some(bullets.damage_lightning_air),
            "fireball" => Some(bullets.fireball),
            "spaceLiquid" => Some(bullets.space_liquid),
            _ => None,
        } {
            return Ok(id);
        }
    }
    let transformed = registry.transform_name(name);
    registry
        .id(ContentType::Bullet, &transformed)
        .or_else(|| registry.id(ContentType::Bullet, name))
        .or_else(|| registry.id(ContentType::Bullet, symbol))
        .ok_or_else(|| format!("Unknown BulletType content '{name}'"))
}

// ObjectMap.put replaces an existing key in place. In particular, an
// OrderedMap's first item is the one supplied to a cheating ItemTurret.
fn put_bullet<K: PartialEq>(map: &mut Vec<(K, ContentId)>, key: K, bullet: ContentId) {
    if let Some(entry) = map.iter_mut().find(|entry| entry.0 == key) {
        entry.1 = bullet;
    } else {
        map.push((key, bullet));
    }
}

fn assign_bullet_entry<K: PartialEq>(
    map: &mut Vec<(K, ContentId)>,
    key: K,
    value: &Jval,
    projectile: impl FnOnce(&Jval) -> Result<ContentId, String>,
) -> Result<(), String> {
    if matches!(value, Jval::String(value) if value == "-") {
        if let Some(index) = map.iter().position(|entry| entry.0 == key) {
            map.remove(index);
        }
    } else {
        put_bullet(map, key, projectile(value)?);
    }
    Ok(())
}

fn assign_bullet_map<K: PartialEq>(
    map: &mut Vec<(K, ContentId)>,
    value: &Jval,
    mut projectile: impl FnMut(&Jval) -> Result<ContentId, String>,
    key: impl Fn(&str) -> Result<K, String>,
) -> Result<(), String> {
    let Jval::Object(values) = value else {
        return Err("Expected ammunition map object".into());
    };
    let merge = values
        .iter()
        .any(|(name, value)| name == "add" && matches!(value, Jval::Bool(true)));
    let mut result = Vec::with_capacity(values.len());
    for (name, value) in values {
        if merge && name == "add" {
            continue;
        }
        put_bullet(&mut result, key(name)?, projectile(value)?);
    }
    if merge {
        for (key, bullet) in result {
            put_bullet(map, key, bullet);
        }
    } else {
        *map = result;
    }
    Ok(())
}

fn resolve_bullet(
    value: &Jval,
    bullets: Option<crate::content::bullets::Bullets>,
    registry: &ContentRegistry,
    combat: &mut Option<&mut crate::entities::CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<ContentId, String> {
    if matches!(value, Jval::Object(_) | Jval::Array(_)) {
        let combat = combat
            .as_deref_mut()
            .ok_or("Inline BulletType constructor requires the live CombatWorld owner")?;
        return bullet_value(value, registry, bullets, combat, warnings);
    }
    builtin_bullet(value, bullets, registry)
}

/// Resolve a BulletType field value and allocate inline constructors in the
/// canonical CombatWorld store.  String values retain the same symbol lookup
/// as ordinary ContentParser fields; object values are concrete subclass
/// definitions and receive a normal CombatWorld allocation id.
pub(crate) fn bullet_value(
    value: &Jval,
    registry: &ContentRegistry,
    bullets: Option<crate::content::bullets::Bullets>,
    combat: &mut crate::entities::CombatWorld,
    warnings: &mut Vec<String>,
) -> Result<ContentId, String> {
    match value {
        Jval::Object(_) => super::patch_bullets::allocate(value, registry, bullets, combat, warnings),
        Jval::Array(values) => {
            // new MultiBulletType(readValue(BulletType[].class, data)): the
            // constructor arguments register before the composite projectile.
            let children = values
                .iter()
                .map(|value| bullet_value(value, registry, bullets, combat, warnings))
                .collect::<Result<_, _>>()?;
            let multi = crate::entities::bullet::MultiBulletType::new(children);
            Ok(combat.allocate_definition(multi.into()))
        }
        _ => builtin_bullet(value, bullets, registry),
    }
}
pub(super) fn payload_content(
    name: &str,
    registry: &ContentRegistry,
) -> Result<PayloadContent, String> {
    let key = unlockable(name, registry)?;
    match key.content_type {
        ContentType::Block => Ok(PayloadContent::Block(registry.block_reference(key.id))),
        ContentType::Unit => Ok(PayloadContent::Unit(key.id)),
        _ => Ok(PayloadContent::Other(key)),
    }
}
pub(super) fn unlockable(name: &str, registry: &ContentRegistry) -> Result<ContentKey, String> {
    // ContentParser's UnlockableContent class search is distinct from generic
    // Content fields: typesToSearch order, each using vanilla-first locate.
    for kind in [
        ContentType::Block,
        ContentType::Item,
        ContentType::Unit,
        ContentType::Liquid,
        ContentType::Planet,
    ] {
        if let Some(id) = registry
            .id(kind, name)
            .or_else(|| registry.id(kind, &registry.transform_name(name)))
        {
            return Ok(ContentKey {
                content_type: kind,
                id,
            });
        }
    }
    Err(format!("No UnlockableContent found with name '{name}'"))
}
pub(super) fn array(value: &Jval) -> Result<&[Jval], String> {
    match value {
        Jval::Array(values) => Ok(values),
        _ => Err("Expected array".into()),
    }
}
fn block_flag(value: &Jval) -> Result<BlockFlag, String> {
    super::block_content_fields::flag(&string(value)?)
}
fn rect(value: &Jval) -> Result<crate::arc::math::geom::Rect, String> {
    match value {
        Jval::Array(values) if values.len() == 4 => Ok(crate::arc::math::geom::Rect::new(
            number(&values[0])? as f32,
            number(&values[1])? as f32,
            number(&values[2])? as f32,
            number(&values[3])? as f32,
        )),
        Jval::Object(_) => {
            let mut value_out = crate::arc::math::geom::Rect::default();
            assign_inline(&mut value_out, value, &ContentRegistry::new())?;
            Ok(value_out)
        }
        _ => Err("Rect must be an array of four numbers or an object".into()),
    }
}
pub(crate) fn item_stack(value: &Jval, registry: &ContentRegistry) -> Result<ItemStack, String> {
    if let Jval::String(text) = value {
        let (name, amount) = text
            .split_once('/')
            .ok_or("ItemStack string requires item/amount")?;
        return Ok(ItemStack::new(
            content(&Jval::String(name.to_owned()), ContentType::Item, registry)?,
            amount.parse().map_err(|_| "Invalid item amount")?,
        ));
    }
    let mut stack = ItemStack::default();
    assign_inline(&mut stack, value, registry)?;
    Ok(stack)
}
pub(crate) fn liquid_stack(value: &Jval, registry: &ContentRegistry) -> Result<LiquidStack, String> {
    if let Jval::String(text) = value {
        let (name, amount) = text
            .split_once('/')
            .ok_or("LiquidStack string requires liquid/amount")?;
        return Ok(LiquidStack::new(
            content(
                &Jval::String(name.to_owned()),
                ContentType::Liquid,
                registry,
            )?,
            amount.parse().map_err(|_| "Invalid liquid amount")?,
        ));
    }
    let mut stack = LiquidStack::default();
    assign_inline(&mut stack, value, registry)?;
    Ok(stack)
}
fn weapon(value: &Jval, registry: &ContentRegistry) -> Result<Weapon, String> {
    read_weapon(value, registry, None, &mut Vec::new())
}

pub(super) fn read_weapons(
    values: &[Jval],
    registry: &ContentRegistry,
    mut combat: Option<&mut crate::entities::CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<Vec<Weapon>, String> {
    values.iter()
        .map(|value| read_weapon(value, registry, combat.as_deref_mut(), warnings))
        .collect()
}

pub(super) fn read_weapon(
    value: &Jval,
    registry: &ContentRegistry,
    mut combat: Option<&mut crate::entities::CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<Weapon, String> {
    use crate::type_::weapons::{
        BuildWeapon, MineWeapon, PointDefenseBulletWeapon, PointDefenseWeapon, RepairBeamWeapon,
    };
    let Jval::Object(fields) = value else {
        return Err("Weapon constructor requires an object".into());
    };
    let class = fields
        .iter()
        .find(|(name, _)| name == "type")
        .map(|(_, value)| string(value))
        .transpose()?
        .unwrap_or_default();
    let class = super::block_content::resolve_nested(&class, "Weapon", warnings, registry);
    let mut weapon = match class {
        "Weapon" => Weapon::default(),
        "RepairBeamWeapon" => Weapon::repair_beam("", RepairBeamWeapon::default()),
        "PointDefenseWeapon" => Weapon::point_defense("", PointDefenseWeapon::default()),
        "PointDefenseBulletWeapon" => {
            Weapon::point_defense_bullet("", PointDefenseBulletWeapon::default())
        }
        "BuildWeapon" => Weapon::build("", BuildWeapon),
        "MineWeapon" => Weapon::mine("", MineWeapon),
        _ => return Err(format!("Class '{class}' is not a Weapon")),
    };
    let bullets = combat.as_deref().and_then(|combat| combat.special_bullets);
    if matches!(class, "BuildWeapon" | "MineWeapon") {
        // Constructor-owned projectiles precede even an explicit bullet override.
        let combat = combat.as_deref_mut().ok_or("Visual weapon requires the bullet registry")?;
        weapon.bullet = combat.allocate_definition(crate::entities::bullet::BulletDefinition::Base(
            crate::entities::bullet::BulletType::default(),
        ));
    } else if let Some(bullets) = bullets {
        weapon.bullet = bullets.placeholder;
    }
    for (name, value) in fields {
        match name.as_str() {
            "type" => {}
            "bullet" => {
                weapon.bullet = resolve_bullet(value, bullets, registry, &mut combat, warnings)?;
            }
            "parts" => {
                weapon.parts = super::block_content::draw_part::read_parts(value, registry, warnings)?;
            }
            _ => {
                super::content_parser::read_property(&mut weapon, name, value, registry, warnings)?;
            }
        }
    }
    weapon.name = registry.transform_name(&weapon.name);
    // ContentParser constructs and reads fields only. UnitType.init/load own
    // weapon initialization and region-part loading after all fields are read.
    Ok(weapon)
}
pub(crate) fn weapon_subtype_field<'a>(
    behavior: &'a mut crate::type_::weapon::WeaponBehavior,
    name: &str,
) -> Result<Field<'a>, String> {
    use crate::type_::weapon::WeaponBehavior;
    let field = match behavior {
        WeaponBehavior::RepairBeam(value) => match name {
            "targetBuildings" => Field::Bool(&mut value.target_buildings),
            "targetUnits" => Field::Bool(&mut value.target_units),
            "repairSpeed" => Field::F32(&mut value.repair_speed),
            "fractionRepairSpeed" => Field::F32(&mut value.fraction_repair_speed),
            "beamWidth" => Field::F32(&mut value.beam_width),
            "pulseRadius" => Field::F32(&mut value.pulse_radius),
            "pulseStroke" => Field::F32(&mut value.pulse_stroke),
            "widthSinMag" => Field::F32(&mut value.width_sin_mag),
            "widthSinScl" => Field::F32(&mut value.width_sin_scl),
            "recentDamageMultiplier" => Field::F32(&mut value.recent_damage_multiplier),
            "laserColor" => Field::Color(&mut value.laser_color),
            "laserTopColor" => Field::Color(&mut value.laser_top_color),
            "healColor" => Field::Color(&mut value.heal_color),
            "healEffect" => Field::EffectName(&mut value.heal_effect),
            "laser" => Field::TextureRegion(&mut value.laser),
            "laserEnd" => Field::TextureRegion(&mut value.laser_end),
            "laserTop" => Field::TextureRegion(&mut value.laser_top),
            "laserTopEnd" => Field::TextureRegion(&mut value.laser_top_end),
            _ => {
                return Err(format!(
                    "Unknown RepairBeamWeapon field '{name}'"
                ));
            }
        },
        WeaponBehavior::PointDefense(value) => match name {
            "color" => Field::Color(&mut value.color),
            "beamEffect" => Field::EffectName(&mut value.beam_effect),
            _ => {
                return Err(format!(
                    "Unknown PointDefenseWeapon field '{name}'"
                ));
            }
        },
        WeaponBehavior::PointDefenseBullet(value) if name == "damageTargetWeight" => {
            Field::F32(&mut value.damage_target_weight)
        }
        _ => return Err(format!("Unknown Weapon field '{name}'")),
    };
    Ok(field)
}
fn engine(value: &Jval, registry: &ContentRegistry) -> Result<UnitEngine, String> {
    let mut engine = UnitEngine::new(0.0, 0.0, 0.0, 0.0);
    assign_inline(&mut engine, value, registry)?;
    Ok(engine)
}
fn assign_inline(
    object: &mut dyn PatchObject,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    let Jval::Object(fields) = value else {
        return Err("Object constructor requires an object".into());
    };
    for (name, value) in fields {
        if name == "type" {
            continue;
        }
        let mut field = Field::Object(object);
        for segment in name.split('.') {
            field = field.child(segment, registry)?;
        }
        field.assign(value, registry)?;
    }
    Ok(())
}

impl PatchObject for Color {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "r" => Field::F32(&mut self.r),
            "g" => Field::F32(&mut self.g),
            "b" => Field::F32(&mut self.b),
            "a" => Field::F32(&mut self.a),
            _ => return Err(format!("Unknown Color field '{name}'")),
        })
    }
}
impl PatchObject for crate::arc::math::geom::Rect {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "x" => Field::F32(&mut self.x),
            "y" => Field::F32(&mut self.y),
            "width" => Field::F32(&mut self.width),
            "height" => Field::F32(&mut self.height),
            _ => return Err(format!("Unknown Rect field '{name}'")),
        })
    }
}
impl PatchObject for ItemStack {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "item" => Field::Content(&mut self.item, ContentType::Item),
            "amount" => Field::I32(&mut self.amount),
            _ => return Err(format!("Unknown ItemStack field '{name}'")),
        })
    }
}
impl PatchObject for LiquidStack {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "liquid" => Field::Content(&mut self.liquid, ContentType::Liquid),
            "amount" => Field::F32(&mut self.amount),
            _ => return Err(format!("Unknown LiquidStack field '{name}'")),
        })
    }
}
pub(crate) fn unlockable_field<'a>(
    content: &'a mut UnlockableContent,
    name: &str,
) -> Result<Field<'a>, String> {
    Ok(match name {
        "id" | "name" | "minfo" | "removed" | "stats" | "techNode" | "techNodes" | "unlocked" => {
            return Err(format!("Field '{name}' cannot be edited (@NoPatch)"));
        }
        "localizedName" => Field::Text(&mut content.localized_name),
        "description" => Field::OptionalText(&mut content.description),
        "details" => Field::OptionalText(&mut content.details),
        "credit" => Field::OptionalText(&mut content.credit),
        "alwaysUnlocked" => Field::Bool(&mut content.always_unlocked),
        "inlineDescription" => Field::Bool(&mut content.inline_description),
        "hideDetails" => Field::Bool(&mut content.hide_details),
        "hideDatabase" => Field::Bool(&mut content.hide_database),
        "generateIcons" => Field::Bool(&mut content.generate_icons),
        "selectionSize" => Field::F32(&mut content.selection_size),
        "fullOverride" => Field::Text(&mut content.full_override),
        "allDatabaseTabs" => Field::Bool(&mut content.all_database_tabs),
        "shownPlanets" => Field::ContentSet(&mut content.shown_planets, ContentType::Planet),
        "databaseTabs" => Field::UnlockableSet(&mut content.database_tabs),
        "databaseCategory" => Field::OptionalText(&mut content.database_category),
        "databaseTag" => Field::OptionalText(&mut content.database_tag),
        "uiIcon" => Field::TextureRegion(&mut content.ui_icon),
        "fullIcon" => Field::TextureRegion(&mut content.full_icon),
        _ => return Err(format!("Unknown field '{name}'")),
    })
}

// ContentParser resolves named public fields on Arc Interp.
fn interpolation(value: &Jval) -> Result<fn(f32) -> f32, String> {
    use crate::arc::math::Interp;
    Ok(match string(value)?.as_str() {
        "linear" => |alpha| Interp::LINEAR.apply(alpha),
        "reverse" => |alpha| Interp::REVERSE.apply(alpha),
        "smooth" => |alpha| Interp::SMOOTH.apply(alpha),
        "smooth2" => |alpha| Interp::SMOOTH2.apply(alpha),
        "one" => |alpha| Interp::ONE.apply(alpha),
        "zero" => |alpha| Interp::ZERO.apply(alpha),
        "slope" => |alpha| Interp::SLOPE.apply(alpha),
        "smoother" => |alpha| Interp::SMOOTHER.apply(alpha),
        "fade" => |alpha| Interp::FADE.apply(alpha),
        "pow2" => |alpha| Interp::POW2.apply(alpha),
        "pow2In" => |alpha| Interp::POW2_IN.apply(alpha),
        "slowFast" => |alpha| Interp::SLOW_FAST.apply(alpha),
        "pow2Out" => |alpha| Interp::POW2_OUT.apply(alpha),
        "fastSlow" => |alpha| Interp::FAST_SLOW.apply(alpha),
        "pow2InInverse" => |alpha| Interp::POW2_IN_INVERSE.apply(alpha),
        "pow2OutInverse" => |alpha| Interp::POW2_OUT_INVERSE.apply(alpha),
        "pow3" => |alpha| Interp::POW3.apply(alpha),
        "pow3In" => |alpha| Interp::POW3_IN.apply(alpha),
        "pow3Out" => |alpha| Interp::POW3_OUT.apply(alpha),
        "pow3InInverse" => |alpha| Interp::POW3_IN_INVERSE.apply(alpha),
        "pow3OutInverse" => |alpha| Interp::POW3_OUT_INVERSE.apply(alpha),
        "pow4" => |alpha| Interp::POW4.apply(alpha),
        "pow4In" => |alpha| Interp::POW4_IN.apply(alpha),
        "pow4Out" => |alpha| Interp::POW4_OUT.apply(alpha),
        "pow5" => |alpha| Interp::POW5.apply(alpha),
        "pow5In" => |alpha| Interp::POW5_IN.apply(alpha),
        "pow10In" => |alpha| Interp::POW10_IN.apply(alpha),
        "pow10Out" => |alpha| Interp::POW10_OUT.apply(alpha),
        "pow5Out" => |alpha| Interp::POW5_OUT.apply(alpha),
        "sine" => |alpha| Interp::SINE.apply(alpha),
        "sineIn" => |alpha| Interp::SINE_IN.apply(alpha),
        "sineOut" => |alpha| Interp::SINE_OUT.apply(alpha),
        "exp10" => |alpha| Interp::EXP10.apply(alpha),
        "exp10In" => |alpha| Interp::EXP10_IN.apply(alpha),
        "exp10Out" => |alpha| Interp::EXP10_OUT.apply(alpha),
        "exp5" => |alpha| Interp::EXP5.apply(alpha),
        "exp5In" => |alpha| Interp::EXP5_IN.apply(alpha),
        "exp5Out" => |alpha| Interp::EXP5_OUT.apply(alpha),
        "circle" => |alpha| Interp::CIRCLE.apply(alpha),
        "circleIn" => |alpha| Interp::CIRCLE_IN.apply(alpha),
        "circleOut" => |alpha| Interp::CIRCLE_OUT.apply(alpha),
        "elastic" => |alpha| Interp::ELASTIC.apply(alpha),
        "elasticIn" => |alpha| Interp::ELASTIC_IN.apply(alpha),
        "elasticOut" => |alpha| Interp::ELASTIC_OUT.apply(alpha),
        "swing" => |alpha| Interp::SWING.apply(alpha),
        "swingIn" => |alpha| Interp::SWING_IN.apply(alpha),
        "swingOut" => |alpha| Interp::SWING_OUT.apply(alpha),
        "bounce" => |alpha| Interp::BOUNCE.apply(alpha),
        "bounceIn" => |alpha| Interp::BOUNCE_IN.apply(alpha),
        "bounceOut" => |alpha| Interp::BOUNCE_OUT.apply(alpha),
        name => return Err(format!("Unknown Interp field '{name}'")),
    })
}

fn interpolation_value(value: &Jval) -> Result<crate::arc::math::Interp, String> {
    use crate::arc::math::Interp;
    Ok(match string(value)?.as_str() {
        "linear" => Interp::LINEAR,
        "reverse" => Interp::REVERSE,
        "smooth" => Interp::SMOOTH,
        "smooth2" => Interp::SMOOTH2,
        "one" => Interp::ONE,
        "zero" => Interp::ZERO,
        "slope" => Interp::SLOPE,
        "smoother" => Interp::SMOOTHER,
        "fade" => Interp::FADE,
        "pow2" => Interp::POW2,
        "pow2In" => Interp::POW2_IN,
        "slowFast" => Interp::SLOW_FAST,
        "pow2Out" => Interp::POW2_OUT,
        "fastSlow" => Interp::FAST_SLOW,
        "pow2InInverse" => Interp::POW2_IN_INVERSE,
        "pow2OutInverse" => Interp::POW2_OUT_INVERSE,
        "pow3" => Interp::POW3,
        "pow3In" => Interp::POW3_IN,
        "pow3Out" => Interp::POW3_OUT,
        "pow3InInverse" => Interp::POW3_IN_INVERSE,
        "pow3OutInverse" => Interp::POW3_OUT_INVERSE,
        "pow4" => Interp::POW4,
        "pow4In" => Interp::POW4_IN,
        "pow4Out" => Interp::POW4_OUT,
        "pow5" => Interp::POW5,
        "pow5In" => Interp::POW5_IN,
        "pow10In" => Interp::POW10_IN,
        "pow10Out" => Interp::POW10_OUT,
        "pow5Out" => Interp::POW5_OUT,
        "sine" => Interp::SINE,
        "sineIn" => Interp::SINE_IN,
        "sineOut" => Interp::SINE_OUT,
        "exp10" => Interp::EXP10,
        "exp10In" => Interp::EXP10_IN,
        "exp10Out" => Interp::EXP10_OUT,
        "exp5" => Interp::EXP5,
        "exp5In" => Interp::EXP5_IN,
        "exp5Out" => Interp::EXP5_OUT,
        "circle" => Interp::CIRCLE,
        "circleIn" => Interp::CIRCLE_IN,
        "circleOut" => Interp::CIRCLE_OUT,
        "elastic" => Interp::ELASTIC,
        "elasticIn" => Interp::ELASTIC_IN,
        "elasticOut" => Interp::ELASTIC_OUT,
        "swing" => Interp::SWING,
        "swingIn" => Interp::SWING_IN,
        "swingOut" => Interp::SWING_OUT,
        "bounce" => Interp::BOUNCE,
        "bounceIn" => Interp::BOUNCE_IN,
        "bounceOut" => Interp::BOUNCE_OUT,
        name => return Err(format!("Unknown Interp field '{name}'")),
    })
}
