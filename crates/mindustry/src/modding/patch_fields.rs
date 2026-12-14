// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/mod/ContentParser.java
//! Checked, typed field references replace Java reflection. Unknown and protected
//! fields are errors, and every successful assignment mutates the live object.
use crate::{
    ContentId,
    arc::graphics::Color,
    arc::math::geom::Rect,
    content::ContentRegistry,
    ctype::{ContentKey, ContentRef, ContentType, UnlockableContent},
    entities::part::{DrawPart, PartArray, PartMove, PartProgress, PartRef},
    graphics::draw::{BlendMode, TextureRegion},
    io::json_reader::Jval,
    type_::{
        Category, ControllerFactory, ControllerSelection, ItemStack, ItemStackRef, ItemStackArrayRef, LiquidStack, UnitEngine, UnitEntityKind,
        Weapon, weapon_array::WeaponArray, weapon_ref::{WeaponRef, WeaponColorRef},
    },
    world::{
        blocks::{Attributes, payloads::PayloadContent, defense::turrets::TurretCoolant},
        consumers::{RequirementArray, RequirementRef},
        meta::{BlockFlag, BlockGroup, BuildVisibility},
    },
};
use std::{collections::{BTreeMap, HashMap, HashSet}, sync::atomic::{AtomicU64, Ordering}, sync::{Mutex, OnceLock}};
use crate::entities::pattern::{PatternRef, PatternArray, BarrelArray};
use super::patch_weapons::{SharedField, SharedFieldIdentity};

pub(crate) trait PatchObject {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String>;
}

pub(crate) enum Field<'a> {
    F32(&'a mut f32),
    Interp(&'a mut fn(f32) -> f32),
    InterpValue(&'a mut crate::arc::math::Interp),
    F32Cell(&'a std::cell::Cell<f32>),
    F64(&'a mut f64),
    I32(&'a mut i32),
    CacheLayer(&'a mut i32),
    BuildingCacheLayer(&'a mut crate::graphics::building_cache_layer::BuildingCacheLayer),
    Category(&'a mut Category),
    BlockGroup(&'a mut BlockGroup),
    BuildVisibility(&'a mut BuildVisibility),
    Team(&'a mut crate::TeamId),
    OptionalTeam(&'a mut Option<crate::TeamId>),
    BlockFlags(&'a mut Vec<BlockFlag>),
    BlockFlagArray(&'a mut Vec<Option<BlockFlag>>),
    OptionalBlockFlag(&'a mut Option<BlockFlag>),
    Usize(&'a mut usize),
    AttributeId(&'a mut usize),
    OptionalAttributeId(&'a mut Option<usize>),
    Bool(&'a mut bool),
    UnitKind(&'a mut UnitEntityKind),
    Controller(&'a mut ControllerSelection),
    AiController(&'a mut Option<ControllerFactory>),
    Text(&'a mut String),
    Music(&'a mut Option<crate::world::blocks::storage::core_block::LandingMusic>),
    SoundName(&'a mut String),
    NullableSoundName(&'a mut Option<String>),
    SoundChoice(&'a mut crate::audio::SoundChoice),
    BlockDestroySound(&'a mut String, &'a mut std::rc::Rc<[String]>),
    EffectName(&'a mut String),
    OptionalEffectName(&'a mut Option<String>),
    OptionalText(&'a mut Option<String>),
    TextureRegion(&'a mut Option<String>, &'a mut Option<TextureRegion>),
    Color(&'a mut Color),
    Colors(&'a mut Vec<Color>),
    OptionalColor(&'a mut Option<Color>),
    Block(&'a mut ContentRef),
    OptionalBlock(&'a mut Option<ContentRef>),
    FloorBase(&'a mut Option<ContentRef>),
    Unit(&'a mut ContentRef),
    OptionalUnit(&'a mut Option<ContentRef>),
    RequiredContentRef(&'a mut ContentRef, ContentType),
    OptionalContentRef(&'a mut Option<ContentRef>, ContentType),
    RequiredOptionalContentRef(&'a mut Option<ContentRef>, ContentType),
    RequiredOptionalUnit(&'a mut Option<ContentRef>),
    ContentRefSet(&'a mut HashSet<ContentRef>, ContentType),
    ContentRefVec(&'a mut Vec<ContentRef>, ContentType),
    Content(&'a mut ContentId, ContentType),
    MassDriverBoltRef(&'a mut ContentId),
    OptionalContent(&'a mut Option<ContentId>, ContentType),
    ContentSet(&'a mut HashSet<ContentId>, ContentType),
    ContentVec(&'a mut Vec<ContentId>, ContentType),
    OptionalContentVec(&'a mut Option<Vec<ContentId>>, ContentType),
    ResourceBulletMap(&'a mut Vec<(ContentRef, ContentId)>, ContentType),
    ResourceBulletEntry(&'a mut Vec<(ContentRef, ContentId)>, ContentRef),
    ContentMap(
        &'a mut Vec<(ContentId, ContentId)>,
        ContentType,
        ContentType,
    ),
    ContentMapEntry(&'a mut Vec<(ContentId, ContentId)>, ContentId, ContentType),
    UnlockableBulletMap(&'a mut Vec<(PayloadContent, ContentId)>),
    UnlockableBulletEntry(&'a mut Vec<(PayloadContent, ContentId)>, PayloadContent),
    ItemMultiplierMap(&'a mut crate::type_::item::ItemMultiplierMap),
    ItemMultiplierEntry(crate::type_::item::ItemMultiplierMap, ContentRef),
    ItemFloatMap(&'a mut HashMap<ContentRef, f32>),
    ItemFloatEntry(&'a mut HashMap<ContentRef, f32>, ContentRef),
    ContentFloatMap(&'a mut BTreeMap<ContentId, f32>, ContentType),
    ContentFloatEntry(&'a mut BTreeMap<ContentId, f32>, ContentId),
    F32Vec(&'a mut Vec<f32>),
    I32Vec(&'a mut Vec<i32>),
    CanvasPalette(&'a mut Vec<u32>),
    CanvasColor(&'a mut u32),
    BoolVec(&'a mut Vec<bool>),
    RectArray(&'a mut Vec<Rect>),
    ItemStackArray(&'a mut ItemStackArrayRef),
    ItemStackObject(&'a mut Option<ItemStackRef>),
    StackItem(&'a mut Option<ContentRef>),
    ItemStacks(&'a mut Vec<ItemStack>),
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
    Abilities(&'a mut Vec<crate::entities::abilities::Ability>),
    Ability(&'a mut crate::entities::abilities::Ability),
    Parts(&'a mut Vec<DrawPart>),
    Part(&'a mut DrawPart),
    PartArray(&'a mut PartArray),
    PartRef(&'a mut PartRef),
    PartMoves(&'a mut Vec<PartMove>),
    PartMove(&'a mut PartMove),
    PartProgress(&'a mut PartProgress),
    OptionalPartProgress(&'a mut Option<PartProgress>),
    Blending(&'a mut BlendMode),
    Regions(&'a mut Vec<String>),
    Patterns(&'a mut Vec<crate::entities::pattern::Pattern>),
    Pattern(&'a mut crate::entities::pattern::Pattern),
    Weapons(&'a mut WeaponArray),
    WeaponRef(&'a mut WeaponRef),
    PatternRef(&'a mut PatternRef),
    OptionalPatternRef(&'a mut Option<PatternRef>),
    PatternArray(&'a mut PatternArray),
    BarrelArray(&'a mut BarrelArray),
    WeaponColor(&'a mut WeaponColorRef),
    Shared(SharedField),
    Engines(&'a mut Vec<UnitEngine>),
    Attributes(&'a mut Attributes),
    Attribute(&'a mut Attributes, usize),
    TurretCoolant(&'a mut Option<TurretCoolant>),
    Object(&'a mut dyn PatchObject),
    Consumers(&'a mut crate::core::World, ContentRef),
}

#[derive(Clone)]
pub(crate) enum Stored {
    F32(f32),
    Interp(fn(f32) -> f32),
    InterpValue(crate::arc::math::Interp),
    F64(f64),
    I32(i32),
    BuildingCacheLayer(crate::graphics::building_cache_layer::BuildingCacheLayer),
    Category(Category),
    BlockGroup(BlockGroup),
    BuildVisibility(BuildVisibility),
    Team(crate::TeamId),
    OptionalTeam(Option<crate::TeamId>),
    BlockFlags(Vec<BlockFlag>),
    BlockFlagArray(Vec<Option<BlockFlag>>),
    OptionalBlockFlag(Option<BlockFlag>),
    Usize(usize),
    OptionalUsize(Option<usize>),
    Bool(bool),
    UnitKind(UnitEntityKind),
    Controller(ControllerSelection),
    AiController(Option<ControllerFactory>),
    Text(String),
    Music(Option<crate::world::blocks::storage::core_block::LandingMusic>),
    SoundChoice(crate::audio::SoundChoice),
    BlockDestroySound(String, std::rc::Rc<[String]>),
    OptionalText(Option<String>),
    TextureRegion(Option<String>, Option<TextureRegion>),
    Color(Color),
    Colors(Vec<Color>),
    OptionalColor(Option<Color>),
    Block(ContentRef),
    OptionalBlock(Option<ContentRef>),
    Unit(ContentRef),
    OptionalUnit(Option<ContentRef>),
    ContentRef(ContentRef),
    OptionalContentRef(Option<ContentRef>),
    RequiredOptionalContentRef(Option<ContentRef>),
    RequiredOptionalUnit(Option<ContentRef>),
    ContentRefSet(HashSet<ContentRef>),
    ContentRefVec(Vec<ContentRef>),
    Content(ContentId),
    OptionalContent(Option<ContentId>),
    ContentSet(HashSet<ContentId>),
    ContentVec(Vec<ContentId>),
    OptionalContentVec(Option<Vec<ContentId>>),
    ResourceBulletMap(Vec<(ContentRef, ContentId)>),
    ContentMap(Vec<(ContentId, ContentId)>),
    UnlockableBulletMap(Vec<(PayloadContent, ContentId)>),
    ItemMultiplierMap(crate::type_::item::ItemMultiplierMap),
    ItemMultiplierEntry(crate::type_::item::ItemMultiplierMap, ContentRef, Option<f32>),
    ItemFloatMap(HashMap<ContentRef, f32>),
    ItemFloatEntry(Option<f32>),
    ContentFloatMap(BTreeMap<ContentId, f32>),
    ContentFloatEntry(Option<f32>),
    F32Vec(Vec<f32>),
    I32Vec(Vec<i32>),
    CanvasPalette(Vec<u32>),
    BoolVec(Vec<bool>),
    RectArray(Vec<Rect>),
    ItemStackArray(ItemStackArrayRef),
    ItemStackObject(Option<ItemStackRef>),
    StackItem(Option<ContentRef>),
    ItemStacks(Vec<ItemStack>),
    OptionalItemStacks(Option<Vec<ItemStack>>),
    OptionalLiquidStack(Option<LiquidStack>),
    OptionalLiquidStacks(Option<Vec<LiquidStack>>),
    LiquidStacks(Vec<LiquidStack>),
    RequiredItems(RequirementArray<ItemStack>),
    RequiredLiquids(RequirementArray<LiquidStack>),
    RequiredItemEntry(RequirementArray<ItemStack>, usize, RequirementRef<ItemStack>),
    RequiredLiquidEntry(RequirementArray<LiquidStack>, usize, RequirementRef<LiquidStack>),
    RequiredItemContent(RequirementRef<ItemStack>, ContentId),
    RequiredItemAmount(RequirementRef<ItemStack>, i32),
    RequiredLiquidContent(RequirementRef<LiquidStack>, ContentRef),
    RequiredLiquidAmount(RequirementRef<LiquidStack>, f32),
    Abilities(Vec<crate::entities::abilities::Ability>, Vec<i32>),
    Ability(crate::entities::abilities::Ability, i32),
    Parts(Vec<DrawPart>),
    Part(DrawPart),
    PartArray(PartArray),
    PartRef(PartRef),
    PartMoves(Vec<PartMove>),
    PartMove(PartMove),
    PartProgress(PartProgress),
    OptionalPartProgress(Option<PartProgress>),
    Blending(BlendMode),
    Regions(Vec<String>),
    Patterns(Vec<crate::entities::pattern::Pattern>),
    Pattern(crate::entities::pattern::Pattern),
    Weapons(WeaponArray),
    WeaponRef(WeaponRef),
    PatternRef(PatternRef),
    OptionalPatternRef(Option<PatternRef>),
    PatternArray(PatternArray),
    BarrelArray(BarrelArray),
    WeaponColor(WeaponColorRef),
    Shared(SharedField, Box<Stored>),
    Engines(Vec<UnitEngine>),
    Attributes(Attributes),
    TurretCoolant(Option<TurretCoolant>),
    Consumers(super::patch_consumers::Snapshot),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum RequirementMember { Content, Amount }

/// Original object plus reflected field, not the path used to reach it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct RequirementFieldIdentity {
    allocation: usize,
    liquid: bool,
    member: RequirementMember,
}

impl Stored {
    pub(crate) fn restore_shared_receiver(&self, registry: &ContentRegistry) -> Result<bool, String> {
        if let Self::ItemMultiplierEntry(receiver, key, previous) = self {
            match previous {
                Some(value) => { receiver.borrow_mut().insert(key.clone(), *value); }
                None => { receiver.borrow_mut().remove(key); }
            }
            return Ok(true);
        }
        if let Self::Shared(receiver, previous) = self {
            receiver.with_field(|field| field.restore((**previous).clone(), registry))?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Array entries and stack fields retain their original receiver. They
    /// remain resettable after a later assignment replaces the parent array.
    pub(crate) fn restore_requirement_receiver(&self) -> bool {
        match self {
            Self::RequiredItemEntry(array, index, previous) => array.borrow_mut()[*index] = previous.clone(),
            Self::RequiredLiquidEntry(array, index, previous) => array.borrow_mut()[*index] = previous.clone(),
            Self::RequiredItemContent(stack, previous) => stack.borrow_mut().item = *previous,
            Self::RequiredItemAmount(stack, previous) => stack.borrow_mut().amount = *previous,
            Self::RequiredLiquidContent(stack, previous) => stack.borrow_mut().liquid = previous.clone(),
            Self::RequiredLiquidAmount(stack, previous) => stack.borrow_mut().amount = *previous,
            _ => return false,
        }
        true
    }
}

impl<'a> Field<'a> {
    pub(crate) fn shared_field_identity(&self) -> Option<SharedFieldIdentity> {
        if let Self::Shared(field) = self { field.identity() } else { None }
    }

    pub(crate) fn requirement_field_identity(&self) -> Option<RequirementFieldIdentity> {
        match self {
            Self::RequiredItemField(stack, member) => Some(RequirementFieldIdentity { allocation: stack.allocation_id(), liquid: false, member: *member }),
            Self::RequiredLiquidField(stack, member) => Some(RequirementFieldIdentity { allocation: stack.allocation_id(), liquid: true, member: *member }),
            _ => None,
        }
    }
    pub(crate) fn requirement_entry(&self) -> bool {
        matches!(self, Self::RequiredItemEntry(..) | Self::RequiredLiquidEntry(..))
            || matches!(self, Self::Shared(field) if field.is_entry())
    }
    /// DataPatcher.modifiedField(parent, field, copyArray(array)): a new array
    /// identity containing the same stack references, never copied stack bodies.
    pub(crate) fn requirement_parent_snapshot(&self) -> Option<Stored> {
        match self {
            Self::CanvasPalette(array) => Some(Stored::CanvasPalette((**array).clone())),
            Self::Weapons(array) => Some(Stored::Weapons(array.source_copy_shallow())),
            Self::PartArray(array) => Some(Stored::PartArray(array.source_copy_shallow())),
            Self::PatternArray(array) => Some(Stored::PatternArray(array.source_copy_shallow())),
            Self::BarrelArray(array) => Some(Stored::BarrelArray(array.source_copy_shallow())),
            Self::Shared(field) => field.with_field(|member| Ok(member.requirement_parent_snapshot()
                .map(|previous| Stored::Shared(field.clone(), Box::new(previous)))))
                .expect("Resolved reflected member retains its class"),
            Self::ItemStackArray(array) => Some(Stored::ItemStackArray(array.shallow_copy())),
            Self::RequiredItems(array) => Some(Stored::RequiredItems(RequirementArray::from_refs(array.borrow().iter().cloned().collect()))),
            Self::RequiredLiquids(array) => Some(Stored::RequiredLiquids(RequirementArray::from_refs(array.borrow().iter().cloned().collect()))),
            _ => None,
        }
    }
    pub fn assign_with_assets(
        self,
        value: &Jval,
        registry: &ContentRegistry,
        sound_assets: &HashSet<String>,
        headless: bool,
    ) -> Result<Option<String>, String> {
        match self {
            Self::Shared(field) => return field.with_field(|field| field.assign_with_assets(value, registry, sound_assets, headless)),
            Self::SoundName(target) => {
                if headless {
                    *target = "none".into();
                } else {
                    let name = string(value)?;
                    if !super::patch_assets::VANILLA_SOUNDS.contains(&name.as_str())
                        && !sound_assets.contains(&name)
                    {
                        // DataPatcher disables asset loading. ContentParser then
                        // warns and writes Sounds.none for an unregistered name.
                        *target = "none".into();
                        return Ok(Some(format!("Sound not found: {name}")));
                    }
                    *target = name;
                }
            }
            Self::NullableSoundName(target) => {
                // JSON still uses the ContentParser Sound class parser. Null
                // references from direct field writes are retained separately.
                let mut binding = String::new();
                let warning = Field::SoundName(&mut binding).assign_with_assets(
                    value, registry, sound_assets, headless,
                )?;
                *target = Some(binding);
                return Ok(warning);
            }
            Self::BlockDestroySound(target, choices) => {
                let mut name = String::new();
                let warning = Field::SoundName(&mut name).assign_with_assets(
                    value, registry, sound_assets, headless,
                )?;
                *target = name;
                *choices = Vec::new().into();
                return Ok(warning);
            }
            Self::SoundChoice(target) => {
                let mut warnings = Vec::new();
                *target = read_sound_choice(value, &mut |value| {
                    if headless {
                        return Ok("none".into());
                    }
                    let name = string(value)?;
                    if !super::patch_assets::VANILLA_SOUNDS.contains(&name.as_str())
                        && !sound_assets.contains(&name)
                    {
                        warnings.push(format!("Sound not found: {name}"));
                        Ok("none".into())
                    } else {
                        Ok(name)
                    }
                })?;
                if !warnings.is_empty() {
                    return Ok(Some(warnings.join("\n")));
                }
            }
            field => return field.assign(value, registry).map(|()| None),
        }
        Ok(None)
    }
    pub fn content_target(&self) -> Option<super::data_patcher::PatchTarget> {
        use super::data_patcher::PatchTarget;
        if let Self::Shared(field) = self {
            return field.with_field(|field| Ok(field.content_target())).expect("Resolved reflected member retains its class");
        }
        if let Self::Block(reference) = self {
            return Some(PatchTarget::Block((**reference).clone()));
        }
        if let Self::OptionalBlock(Some(reference)) | Self::FloorBase(Some(reference)) = self {
            return Some(PatchTarget::Block(reference.clone()));
        }
        if let Self::Unit(reference) = self {
            return Some(PatchTarget::Unit((**reference).clone()));
        }
        if let Self::OptionalUnit(Some(reference)) = self {
            return Some(PatchTarget::Unit(reference.clone()));
        }
        if let Self::RequiredContentRef(reference, _) = self { return Some(resource_value((**reference).clone())); }
        if let Self::OptionalContentRef(Some(reference), _) = self { return Some(resource_value(reference.clone())); }
        if let Self::RequiredOptionalContentRef(Some(reference), _) = self { return Some(resource_value(reference.clone())); }
        if let Self::RequiredOptionalUnit(Some(reference)) = self { return Some(PatchTarget::Unit(reference.clone())); }
        if let Self::RequiredLiquidField(stack, RequirementMember::Content) = self { return Some(PatchTarget::Liquid(stack.borrow().liquid.clone())); }
        if let Self::StackItem(Some(reference)) = self {
            return Some(PatchTarget::Item(reference.clone()));
        }
        let key = match self {
            Self::RequiredItemField(stack, RequirementMember::Content) => Some(ContentKey { content_type: ContentType::Item, id: stack.borrow().item }),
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
            Self::ResourceBulletEntry(values, key) => values.iter().find(|entry| entry.0 == *key).map(|entry| ContentKey { content_type: ContentType::Bullet, id: entry.1 }),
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
            Self::Colors(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Color(&mut values[index]))
            }
            Self::RectArray(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::BlockFlagArray(values) => {
                let index = index(name, values.len())?;
                Ok(Self::OptionalBlockFlag(&mut values[index]))
            }
            Self::Weapons(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Shared(SharedField::WeaponEntry(values.clone(), index)))
            }
            field @ (Self::ItemStackArray(_) | Self::ItemStackObject(_) | Self::WeaponRef(_) | Self::PatternRef(_) | Self::OptionalPatternRef(_)
                | Self::PartArray(_) | Self::PartRef(_)
                | Self::PatternArray(_) | Self::BarrelArray(_) | Self::WeaponColor(_)) => {
                let member = super::patch_weapons::capture_child(field, name, None)?;
                member.with_field(|_| Ok(()))?;
                Ok(Self::Shared(member))
            }
            Self::TurretCoolant(Some(coolant)) => {
                let member = SharedField::Consumer(coolant.consumer().clone(), name.to_owned());
                member.with_field(|_| Ok(()))?;
                Ok(Self::Shared(member))
            }
            Self::TurretCoolant(None) => Err("Cannot resolve field on null turret coolant".into()),
            Self::Shared(field) => Ok(Self::Shared(field.child(name)?)),
            Self::Abilities(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Ability(&mut values[index]))
            }
            Self::Ability(value) => ability_field(value, name),
            Self::Patterns(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Pattern(&mut values[index]))
            }
            Self::Pattern(value) => value.field(name),
            Self::Engines(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::ItemStacks(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::OptionalItemStacks(values) => {
                let values = values
                    .as_mut()
                    .ok_or("Cannot resolve field on null ItemStack array")?;
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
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
                Ok(Self::Object(&mut values[index]))
            }
            Self::LiquidStacks(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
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
            Self::ContentRefVec(values, kind) => {
                let index = index(name, values.len())?;
                Ok(Self::RequiredContentRef(&mut values[index], kind))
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
            Self::ResourceBulletMap(values, kind) => {
                let key = resource_ref(&Jval::String(name.to_owned()), kind, registry)?;
                Ok(Self::ResourceBulletEntry(values, key))
            }
            Self::ContentMap(values, key_kind, value_kind) => {
                let key = content(&Jval::String(name.to_owned()), key_kind, registry)?;
                Ok(Self::ContentMapEntry(values, key, value_kind))
            }
            Self::UnlockableBulletMap(values) => Ok(Self::UnlockableBulletEntry(
                values,
                payload_content(name, registry)?,
            )),
            Self::ItemMultiplierMap(values) => {
                let key = resource_ref(&Jval::String(name.to_owned()), ContentType::Item, registry)?;
                Ok(Self::ItemMultiplierEntry(values.clone(), key))
            }
            Self::ItemFloatMap(values) => {
                let key = registry.item_reference(content(&Jval::String(name.to_owned()), ContentType::Item, registry)?);
                Ok(Self::ItemFloatEntry(values, key))
            }
            Self::ContentFloatMap(values, kind) => {
                let key = content(&Jval::String(name.to_owned()), kind, registry)?;
                Ok(Self::ContentFloatEntry(values, key))
            }
            Self::F32Vec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::F32(&mut values[index]))
            }
            Self::CanvasPalette(values) => {
                let index = index(name, values.len())?;
                Ok(Self::CanvasColor(&mut values[index]))
            }
            Self::I32Vec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::I32(&mut values[index]))
            }
            Self::BoolVec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Bool(&mut values[index]))
            }
            Self::Attributes(values) => {
                let attributes = registry.attributes.read().unwrap();
                let key = attributes.get_or_null(name)
                    .ok_or_else(|| format!("Unknown attribute: '{name}'"))?;
                Ok(Self::Attribute(values, key.id))
            }
            field => field.part_child(name),
        }
    }
    pub(crate) fn part_child(self, name: &str) -> Result<Field<'a>, String> {
        match self {
            Self::Parts(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Part(&mut values[index]))
            }
            Self::Part(value) => value.field(name),
            Self::PartMoves(values) => {
                let index = index(name, values.len())?;
                Ok(Self::PartMove(&mut values[index]))
            }
            Self::PartMove(value) => value.field(name),
            Self::Regions(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Text(&mut values[index]))
            }
            Self::Color(color) => color.field(name),
            Self::OptionalColor(color) => color
                .as_mut()
                .ok_or("Cannot resolve field on null Color")?
                .field(name),
            _ => Err(format!("Cannot resolve child '{name}' on this typed field")),
        }
    }
    pub fn nested(&self) -> bool {
        if let Self::Shared(field) = self {
            return field.with_field(|field| Ok(field.nested())).expect("Resolved reflected member retains its class");
        }
        matches!(
            self,
            Self::Object(_)
                | Self::Abilities(_)
                | Self::Ability(_)
                | Self::Parts(_)
                | Self::Part(_)
                | Self::PartArray(_)
                | Self::PartRef(_)
                | Self::PartMoves(_)
                | Self::PartMove(_)
                | Self::Regions(_)
                | Self::Color(_)
                | Self::Colors(_)
                | Self::RectArray(_)
                | Self::BlockFlagArray(_)
                | Self::OptionalColor(Some(_))
                | Self::Weapons(_)
                | Self::WeaponRef(_)
                | Self::PatternRef(_)
                | Self::OptionalPatternRef(Some(_))
                | Self::PatternArray(_)
                | Self::BarrelArray(_)
                | Self::WeaponColor(_)
                | Self::Patterns(_)
                | Self::Pattern(_)
                | Self::Engines(_)
                | Self::ItemStackArray(_)
                | Self::ItemStackObject(Some(_))
                | Self::ItemStacks(_)
                | Self::OptionalItemStacks(Some(_))
                | Self::OptionalLiquidStack(Some(_))
                | Self::OptionalLiquidStacks(Some(_))
                | Self::LiquidStacks(_)
                | Self::RequiredItems(_)
                | Self::RequiredLiquids(_)
                | Self::RequiredItemEntry(..)
                | Self::RequiredLiquidEntry(..)
                | Self::ContentRefVec(_, _)
                | Self::ContentVec(_, _)
                | Self::OptionalContentVec(Some(_), _)
                | Self::ResourceBulletMap(_, _)
                | Self::ContentMap(_, _, _)
                | Self::UnlockableBulletMap(_)
                | Self::ItemMultiplierMap(_)
                | Self::ItemFloatMap(_)
                | Self::ContentFloatMap(_, _)
                | Self::F32Vec(_)
                | Self::I32Vec(_)
                | Self::CanvasPalette(_)
                | Self::BoolVec(_)
                | Self::Attributes(_)
                | Self::TurretCoolant(Some(_))
        )
    }
    pub fn snapshot(&self) -> Result<Stored, String> {
        Ok(match self {
            Self::F32(v) => Stored::F32(**v),
            Self::Interp(v) => Stored::Interp(**v),
            Self::InterpValue(v) => Stored::InterpValue(**v),
            Self::F32Cell(v) => Stored::F32(v.get()),
            Self::F64(v) => Stored::F64(**v),
            Self::I32(v) | Self::CacheLayer(v) => Stored::I32(**v),
            Self::BuildingCacheLayer(v) => Stored::BuildingCacheLayer(**v),
            Self::Category(v) => Stored::Category(**v),
            Self::BlockGroup(v) => Stored::BlockGroup(**v),
            Self::BuildVisibility(v) => Stored::BuildVisibility(**v),
            Self::Team(v) => Stored::Team(**v),
            Self::OptionalTeam(v) => Stored::OptionalTeam(**v),
            Self::BlockFlags(v) => Stored::BlockFlags((**v).clone()),
            Self::BlockFlagArray(v) => Stored::BlockFlagArray((**v).clone()),
            Self::OptionalBlockFlag(v) => Stored::OptionalBlockFlag(**v),
            Self::Usize(v) | Self::AttributeId(v) => Stored::Usize(**v),
            Self::OptionalAttributeId(v) => Stored::OptionalUsize(**v),
            Self::Bool(v) => Stored::Bool(**v),
            Self::UnitKind(v) => Stored::UnitKind(**v),
            Self::Controller(v) => Stored::Controller(**v),
            Self::AiController(v) => Stored::AiController(**v),
            Self::Text(v) => Stored::Text((**v).clone()),
            Self::Music(v) => Stored::Music(**v),
            Self::SoundName(v) => Stored::Text((**v).clone()),
            Self::NullableSoundName(v) => Stored::OptionalText((**v).clone()),
            Self::SoundChoice(v) => Stored::SoundChoice((**v).clone()),
            Self::BlockDestroySound(name, choices) => Stored::BlockDestroySound((**name).clone(), (**choices).clone()),
            Self::EffectName(v) => Stored::Text((**v).clone()),
            Self::OptionalEffectName(v) => Stored::OptionalText((**v).clone()),
            Self::OptionalText(v) => Stored::OptionalText((**v).clone()),
            Self::TextureRegion(name, region) => Stored::TextureRegion((**name).clone(), (**region).clone()),
            Self::Color(v) => Stored::Color(**v),
            Self::Colors(v) => Stored::Colors((**v).clone()),
            Self::RectArray(v) => Stored::RectArray((**v).clone()),
            Self::OptionalColor(v) => Stored::OptionalColor(**v),
            Self::Block(v) => Stored::Block((**v).clone()),
            Self::OptionalBlock(v) | Self::FloorBase(v) => Stored::OptionalBlock((**v).clone()),
            Self::Unit(v) => Stored::Unit((**v).clone()),
            Self::OptionalUnit(v) => Stored::OptionalUnit((**v).clone()),
            Self::RequiredContentRef(v, _) => Stored::ContentRef((**v).clone()),
            Self::OptionalContentRef(v, _) => Stored::OptionalContentRef((**v).clone()),
            Self::RequiredOptionalContentRef(v, _) => Stored::RequiredOptionalContentRef((**v).clone()),
            Self::RequiredOptionalUnit(v) => Stored::RequiredOptionalUnit((**v).clone()),
            Self::ContentRefSet(v, _) => Stored::ContentRefSet((**v).clone()),
            Self::ContentRefVec(v, _) => Stored::ContentRefVec((**v).clone()),
            Self::Content(v, _) => Stored::Content(**v),
            Self::MassDriverBoltRef(v) => Stored::Content(**v),
            Self::OptionalContent(v, _) => Stored::OptionalContent(**v),
            Self::ContentSet(v, _) => Stored::ContentSet((**v).clone()),
            Self::ContentVec(v, _) => Stored::ContentVec((**v).clone()),
            Self::OptionalContentVec(v, _) => Stored::OptionalContentVec((**v).clone()),
            Self::ResourceBulletMap(v, _) | Self::ResourceBulletEntry(v, _) => Stored::ResourceBulletMap((**v).clone()),
            Self::ContentMap(v, _, _) | Self::ContentMapEntry(v, _, _) => {
                Stored::ContentMap((**v).clone())
            }
            Self::UnlockableBulletMap(v) | Self::UnlockableBulletEntry(v, _) => {
                Stored::UnlockableBulletMap((**v).clone())
            }
            Self::ItemMultiplierMap(v) => Stored::ItemMultiplierMap((**v).clone()),
            Self::ItemMultiplierEntry(v, key) => Stored::ItemMultiplierEntry(v.clone(), key.clone(), v.borrow().get(key).copied()),
            Self::ItemFloatMap(v) => Stored::ItemFloatMap((**v).clone()),
            Self::ItemFloatEntry(v, key) => Stored::ItemFloatEntry(v.get(key).copied()),
            Self::ContentFloatMap(v, _) => Stored::ContentFloatMap((**v).clone()),
            Self::ContentFloatEntry(v, key) => Stored::ContentFloatEntry(v.get(key).copied()),
            Self::F32Vec(v) => Stored::F32Vec((**v).clone()),
            Self::I32Vec(v) => Stored::I32Vec((**v).clone()),
            Self::CanvasPalette(v) => Stored::CanvasPalette((**v).clone()),
            Self::CanvasColor(v) => Stored::I32(**v as i32),
            Self::BoolVec(v) => Stored::BoolVec((**v).clone()),
            Self::ItemStackArray(v) => Stored::ItemStackArray((**v).clone()),
            Self::ItemStackObject(v) => Stored::ItemStackObject((**v).clone()),
            Self::StackItem(v) => Stored::StackItem((**v).clone()),
            Self::ItemStacks(v) => Stored::ItemStacks((**v).clone()),
            Self::OptionalItemStacks(v) => Stored::OptionalItemStacks((**v).clone()),
            Self::OptionalLiquidStack(v) => Stored::OptionalLiquidStack((**v).clone()),
            Self::OptionalLiquidStacks(v) => Stored::OptionalLiquidStacks((**v).clone()),
            Self::LiquidStacks(v) => Stored::LiquidStacks((**v).clone()),
            Self::RequiredItems(v) => Stored::RequiredItems((**v).clone()),
            Self::RequiredLiquids(v) => Stored::RequiredLiquids((**v).clone()),
            Self::RequiredItemEntry(v, index) => Stored::RequiredItemEntry((**v).clone(), *index, v.borrow()[*index].clone()),
            Self::RequiredLiquidEntry(v, index) => Stored::RequiredLiquidEntry((**v).clone(), *index, v.borrow()[*index].clone()),
            Self::RequiredItemField(stack, RequirementMember::Content) => Stored::RequiredItemContent(stack.clone(), stack.borrow().item),
            Self::RequiredItemField(stack, RequirementMember::Amount) => Stored::RequiredItemAmount(stack.clone(), stack.borrow().amount),
            Self::RequiredLiquidField(stack, RequirementMember::Content) => Stored::RequiredLiquidContent(stack.clone(), stack.borrow().liquid.clone()),
            Self::RequiredLiquidField(stack, RequirementMember::Amount) => Stored::RequiredLiquidAmount(stack.clone(), stack.borrow().amount),
            Self::Abilities(v) => Stored::Abilities(
                (**v).clone(),
                v.iter().map(|ability| ability.data().identity_hash).collect(),
            ),
            Self::Ability(v) => Stored::Ability((**v).clone(), v.data().identity_hash),
            Self::Parts(v) => Stored::Parts((**v).clone()),
            Self::Part(v) => Stored::Part((**v).clone()),
            Self::PartArray(v) => Stored::PartArray((**v).clone()),
            Self::PartRef(v) => Stored::PartRef((**v).clone()),
            Self::PartMoves(v) => Stored::PartMoves((**v).clone()),
            Self::PartMove(v) => Stored::PartMove((**v).clone()),
            Self::PartProgress(v) => Stored::PartProgress((**v).clone()),
            Self::OptionalPartProgress(v) => Stored::OptionalPartProgress((**v).clone()),
            Self::Blending(v) => Stored::Blending(**v),
            Self::Regions(v) => Stored::Regions((**v).clone()),
            Self::Weapons(v) => Stored::Weapons((**v).clone()),
            Self::WeaponRef(v) => Stored::WeaponRef((**v).clone()),
            Self::PatternRef(v) => Stored::PatternRef((**v).clone()),
            Self::OptionalPatternRef(v) => Stored::OptionalPatternRef((**v).clone()),
            Self::PatternArray(v) => Stored::PatternArray((**v).clone()),
            Self::BarrelArray(v) => Stored::BarrelArray((**v).clone()),
            Self::WeaponColor(v) => Stored::WeaponColor((**v).clone()),
            Self::Shared(field) => field.snapshot()?,
            Self::Patterns(v) => Stored::Patterns((**v).clone()),
            Self::Pattern(v) => Stored::Pattern((**v).clone()),
            Self::Engines(v) => Stored::Engines((**v).clone()),
            Self::Attributes(v) => Stored::Attributes((**v).clone()),
            Self::Attribute(v, index) => Stored::F32(v.get(*index)),
            Self::TurretCoolant(v) => Stored::TurretCoolant((**v).clone()),
            Self::Consumers(world, reference) => {
                Stored::Consumers(super::patch_consumers::snapshot(world, reference))
            }
            Self::Object(_) => {
                return Err(
                    "Whole-object assignment requires its concrete ContentParser constructor"
                        .into(),
                );
            }
        })
    }
    pub fn restore(self, previous: Stored, registry: &ContentRegistry) -> Result<(), String> {
        if previous.restore_shared_receiver(registry)? || previous.restore_requirement_receiver() { return Ok(()); }
        match (self, previous) {
            (Self::F32(v), Stored::F32(p)) => *v = p,
            (Self::Interp(v), Stored::Interp(p)) => *v = p,
            (Self::InterpValue(v), Stored::InterpValue(p)) => *v = p,
            (Self::F32Cell(v), Stored::F32(p)) => v.set(p),
            (Self::F64(v), Stored::F64(p)) => *v = p,
            (Self::I32(v) | Self::CacheLayer(v), Stored::I32(p)) => *v = p,
            (Self::BuildingCacheLayer(v), Stored::BuildingCacheLayer(p)) => *v = p,
            (Self::Category(v), Stored::Category(p)) => *v = p,
            (Self::BlockGroup(v), Stored::BlockGroup(p)) => *v = p,
            (Self::BuildVisibility(v), Stored::BuildVisibility(p)) => *v = p,
            (Self::Team(v), Stored::Team(p)) => *v = p,
            (Self::OptionalTeam(v), Stored::OptionalTeam(p)) => *v = p,
            (Self::BlockFlags(v), Stored::BlockFlags(p)) => *v = p,
            (Self::BlockFlagArray(v), Stored::BlockFlagArray(p)) => *v = p,
            (Self::OptionalBlockFlag(v), Stored::OptionalBlockFlag(p)) => *v = p,
            (Self::Usize(v) | Self::AttributeId(v), Stored::Usize(p)) => *v = p,
            (Self::OptionalAttributeId(v), Stored::OptionalUsize(p)) => *v = p,
            (Self::Bool(v), Stored::Bool(p)) => *v = p,
            (Self::UnitKind(v), Stored::UnitKind(p)) => *v = p,
            (Self::Controller(v), Stored::Controller(p)) => *v = p,
            (Self::AiController(v), Stored::AiController(p)) => *v = p,
            (Self::Text(v), Stored::Text(p)) => *v = p,
            (Self::Music(v), Stored::Music(p)) => *v = p,
            (Self::SoundName(v), Stored::Text(p)) => *v = p,
            (Self::NullableSoundName(v), Stored::OptionalText(p)) => *v = p,
            (Self::SoundChoice(v), Stored::SoundChoice(p)) => *v = p,
            (Self::BlockDestroySound(name, choices), Stored::BlockDestroySound(previous, array)) => {
                *name = previous;
                *choices = array;
            }
            (Self::EffectName(v), Stored::Text(p)) => *v = p,
            (Self::OptionalEffectName(v), Stored::OptionalText(p)) => *v = p,
            (Self::OptionalText(v), Stored::OptionalText(p)) => *v = p,
            (Self::TextureRegion(name, region), Stored::TextureRegion(old_name, old_region)) => {
                *name = old_name;
                *region = old_region;
            }
            (Self::Color(v), Stored::Color(p)) => *v = p,
            (Self::Colors(v), Stored::Colors(p)) => *v = p,
            (Self::RectArray(v), Stored::RectArray(p)) => *v = p,
            (Self::OptionalColor(v), Stored::OptionalColor(p)) => *v = p,
            (Self::Block(v), Stored::Block(p)) => *v = p,
            (Self::OptionalBlock(v) | Self::FloorBase(v), Stored::OptionalBlock(p)) => *v = p,
            (Self::Unit(v), Stored::Unit(p)) => *v = p,
            (Self::OptionalUnit(v), Stored::OptionalUnit(p)) => *v = p,
            (Self::RequiredContentRef(v, _), Stored::ContentRef(p)) => *v = p,
            (Self::OptionalContentRef(v, _), Stored::OptionalContentRef(p)) => *v = p,
            (Self::RequiredOptionalContentRef(v, _), Stored::RequiredOptionalContentRef(p)) => *v = p,
            (Self::RequiredOptionalUnit(v), Stored::RequiredOptionalUnit(p)) => *v = p,
            (Self::ContentRefSet(v, _), Stored::ContentRefSet(p)) => *v = p,
            (Self::ContentRefVec(v, _), Stored::ContentRefVec(p)) => *v = p,
            (Self::Content(v, _), Stored::Content(p)) => *v = p,
            (Self::MassDriverBoltRef(v), Stored::Content(p)) => *v = p,
            (Self::OptionalContent(v, _), Stored::OptionalContent(p)) => *v = p,
            (Self::ContentSet(v, _), Stored::ContentSet(p)) => *v = p,
            (Self::ContentVec(v, _), Stored::ContentVec(p)) => *v = p,
            (Self::OptionalContentVec(v, _), Stored::OptionalContentVec(p)) => *v = p,
            (Self::ResourceBulletMap(v, _) | Self::ResourceBulletEntry(v, _), Stored::ResourceBulletMap(p)) => *v = p,
            (Self::ContentMap(v, _, _) | Self::ContentMapEntry(v, _, _), Stored::ContentMap(p)) => {
                *v = p
            }
            (
                Self::UnlockableBulletMap(v) | Self::UnlockableBulletEntry(v, _),
                Stored::UnlockableBulletMap(p),
            ) => *v = p,
            (Self::ItemMultiplierMap(v), Stored::ItemMultiplierMap(p)) => *v = p,
            (Self::ItemMultiplierEntry(_, _), Stored::ItemMultiplierEntry(receiver, key, previous)) => {
                match previous { Some(value) => { receiver.borrow_mut().insert(key, value); }, None => { receiver.borrow_mut().remove(&key); } }
            }
            (Self::ItemFloatMap(v), Stored::ItemFloatMap(p)) => *v = p,
            (Self::ItemFloatEntry(v, key), Stored::ItemFloatEntry(p)) => {
                if let Some(p) = p { v.insert(key, p); } else { v.remove(&key); }
            }
            (Self::ContentFloatMap(v, _), Stored::ContentFloatMap(p)) => *v = p,
            (Self::ContentFloatEntry(v, key), Stored::ContentFloatEntry(p)) => {
                if let Some(value) = p {
                    v.insert(key, value);
                } else {
                    v.remove(&key);
                }
            }
            (Self::F32Vec(v), Stored::F32Vec(p)) => *v = p,
            (Self::I32Vec(v), Stored::I32Vec(p)) => *v = p,
            (Self::CanvasPalette(v), Stored::CanvasPalette(p)) => *v = p,
            (Self::CanvasColor(v), Stored::I32(p)) => *v = p as u32,
            (Self::BoolVec(v), Stored::BoolVec(p)) => *v = p,
            (Self::ItemStackArray(v), Stored::ItemStackArray(p)) => *v = p,
            (Self::ItemStackObject(v), Stored::ItemStackObject(p)) => *v = p,
            (Self::StackItem(v), Stored::StackItem(p)) => *v = p,
            (Self::ItemStacks(v), Stored::ItemStacks(p)) => *v = p,
            (Self::OptionalItemStacks(v), Stored::OptionalItemStacks(p)) => *v = p,
            (Self::OptionalLiquidStack(v), Stored::OptionalLiquidStack(p)) => *v = p,
            (Self::OptionalLiquidStacks(v), Stored::OptionalLiquidStacks(p)) => *v = p,
            (Self::LiquidStacks(v), Stored::LiquidStacks(p)) => *v = p,
            (Self::RequiredItems(v), Stored::RequiredItems(p)) => *v = p,
            (Self::RequiredLiquids(v), Stored::RequiredLiquids(p)) => *v = p,
            (Self::Abilities(v), Stored::Abilities(p, identities)) => {
                *v = p;
                for (ability, identity) in v.iter_mut().zip(identities) {
                    ability.data_mut().identity_hash = identity;
                }
            }
            (Self::Ability(v), Stored::Ability(p, identity)) => {
                *v = p;
                v.data_mut().identity_hash = identity;
            }
            (Self::Parts(v), Stored::Parts(p)) => *v = p,
            (Self::Part(v), Stored::Part(p)) => *v = p,
            (Self::PartArray(v), Stored::PartArray(p)) => *v = p,
            (Self::PartRef(v), Stored::PartRef(p)) => *v = p,
            (Self::PartMoves(v), Stored::PartMoves(p)) => *v = p,
            (Self::PartMove(v), Stored::PartMove(p)) => *v = p,
            (Self::PartProgress(v), Stored::PartProgress(p)) => *v = p,
            (Self::OptionalPartProgress(v), Stored::OptionalPartProgress(p)) => *v = p,
            (Self::Blending(v), Stored::Blending(p)) => *v = p,
            (Self::Regions(v), Stored::Regions(p)) => *v = p,
            (Self::Weapons(v), Stored::Weapons(p)) => *v = p,
            (Self::WeaponRef(v), Stored::WeaponRef(p)) => *v = p,
            (Self::PatternRef(v), Stored::PatternRef(p)) => *v = p,
            (Self::OptionalPatternRef(v), Stored::OptionalPatternRef(p)) => *v = p,
            (Self::PatternArray(v), Stored::PatternArray(p)) => *v = p,
            (Self::BarrelArray(v), Stored::BarrelArray(p)) => *v = p,
            (Self::WeaponColor(v), Stored::WeaponColor(p)) => *v = p,
            (Self::Patterns(v), Stored::Patterns(p)) => *v = p,
            (Self::Pattern(v), Stored::Pattern(p)) => *v = p,
            (Self::Engines(v), Stored::Engines(p)) => *v = p,
            (Self::Attributes(v), Stored::Attributes(p)) => *v = p,
            (Self::Attribute(v, index), Stored::F32(p)) => v.set(index, p),
            (Self::TurretCoolant(v), Stored::TurretCoolant(previous)) => *v = previous,
            (Self::Consumers(world, reference), Stored::Consumers(previous)) => {
                super::patch_consumers::restore(world, &reference, previous, registry)
            }
            _ => return Err("Patch reset record no longer matches the live typed field".into()),
        }
        Ok(())
    }
    pub fn assign(self, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
        match self {
            Self::Shared(field) => return field.with_field(|field| field.assign(value, registry)),
            Self::WeaponRef(target) => *target = weapon(value, registry)?,
            Self::PatternRef(target) => *target = super::patch_patterns::construct(value, registry)?.into(),
            Self::OptionalPatternRef(target) => *target = match value {
                Jval::Null => None,
                value => Some(super::patch_patterns::construct(value, registry)?.into()),
            },
            Self::PatternArray(target) => *target = PatternArray::from_refs(array(value)?.iter()
                .map(|value| super::patch_patterns::construct(value, registry).map(PatternRef::from))
                .collect::<Result<_, _>>()?),
            Self::BarrelArray(target) => *target = array(value)?.iter().map(|value| number(value).map(|n| n as f32))
                .collect::<Result<Vec<_>, _>>()?.into(),
            Self::WeaponColor(target) => *target = color(value)?.into(),
            Self::F32(v) => *v = number(value)? as f32,
            Self::Interp(v) => *v = interpolation(value)?,
            Self::InterpValue(v) => *v = interpolation_value(value)?,
            Self::F32Cell(v) => v.set(number(value)? as f32),
            Self::F64(v) => *v = number(value)?,
            Self::I32(v) => *v = integer(value)?,
            Self::CacheLayer(v) => *v = super::floor_content::cache_layer(&string(value)?)?,
            Self::BuildingCacheLayer(v) => *v = super::prop_content::building_cache_layer(&string(value)?)?,
            Self::Category(v) => *v = super::block_content_fields::category(&string(value)?)?,
            Self::BlockGroup(v) => *v = super::block_content_fields::group(&string(value)?)?,
            Self::BuildVisibility(v) => *v = super::block_content_fields::visibility(&string(value)?)?,
            Self::Team(v) => *v = parse_team(value)?,
            Self::OptionalTeam(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(parse_team(value)?)
                };
            }
            Self::BlockFlags(v) => {
                let Jval::Array(values) = value else {
                    return Err("Block flags require an array".into());
                };
                *v = super::block_content_fields::parse_flags(values)?;
            }
            Self::BlockFlagArray(v) => {
                *v = array(value)?.iter().map(optional_block_flag).collect::<Result<_, _>>()?;
            }
            Self::OptionalBlockFlag(v) => *v = optional_block_flag(value)?,
            Self::Usize(v) => {
                *v = usize::try_from(integer(value)?)
                    .map_err(|_| "Negative integer cannot be represented by this typed capacity")?;
            }
            Self::AttributeId(v) => *v = attribute_id(value, registry)?,
            Self::OptionalAttributeId(v) => *v = Some(attribute_id(value, registry)?),
            Self::Bool(v) => *v = boolean(value)?,
            Self::UnitKind(v) => *v = unit_kind(value)?,
            Self::Controller(v) => *v = ControllerSelection::Always(controller(value)?),
            Self::AiController(v) => *v = Some(controller(value)?),
            Self::Text(v) => *v = string(value)?,
            Self::TextureRegion(name, region) => {
                *name = Some(string(value)?);
                *region = None;
            }
            Self::EffectName(v) => *v = effect_name(value)?,
            Self::OptionalEffectName(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(effect_name(value)?)
                };
            }
            Self::BlockDestroySound(name, choices) => {
                let mut sound = String::new();
                Field::SoundName(&mut sound).assign(value, registry)?;
                *name = sound;
                *choices = Vec::new().into();
            }
            Self::SoundChoice(v) => {
                *v = read_sound_choice(value, &mut |value| {
                    let name = string(value)?;
                    if !super::patch_assets::VANILLA_SOUNDS.contains(&name.as_str()) {
                        return Err(format!("Sound asset '{name}' requires a declared or loaded audio asset"));
                    }
                    Ok(name)
                })?;
            }
            Self::NullableSoundName(v) => {
                let mut binding = String::new();
                Field::SoundName(&mut binding).assign(value, registry)?;
                *v = Some(binding);
            }
            Self::Music(_) => return Err("Music requires the ContentParser asset owner".into()),
            Self::SoundName(v) => {
                let name = string(value)?;
                if !super::patch_assets::VANILLA_SOUNDS.contains(&name.as_str()) {
                    return Err(format!(
                        "Sound asset '{name}' requires the unimplemented asset-manager patch hook"
                    ));
                }
                *v = name;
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
            Self::RectArray(v) => *v = array(value)?.iter().map(rect).collect::<Result<_, _>>()?,
            Self::Abilities(v) => *v = array(value)?.iter().map(|value| ability(value, registry)).collect::<Result<_, _>>()?,
            Self::Ability(v) => *v = ability(value, registry)?,
            Self::Parts(v) => *v = array(value)?.iter()
                .map(|value| super::patch_parts::draw_part(value, registry))
                .collect::<Result<_, _>>()?,
            Self::Part(v) => *v = super::patch_parts::draw_part(value, registry)?,
            Self::PartArray(v) => *v = PartArray::from_refs(part_refs(array(value)?, registry)?),
            Self::PartRef(v) => *v = super::patch_parts::draw_part(value, registry)?.into(),
            Self::PartMoves(v) => *v = array(value)?.iter()
                .map(|value| super::patch_parts::part_move(value, registry))
                .collect::<Result<_, _>>()?,
            Self::PartMove(v) => *v = super::patch_parts::part_move(value, registry)?,
            Self::PartProgress(v) => *v = super::part_progress::part_progress(value)?,
            Self::OptionalPartProgress(v) => *v = Some(super::part_progress::part_progress(value)?),
            Self::Blending(v) => *v = match string(value)?.as_str() {
                "normal" => BlendMode::Normal,
                "additive" => BlendMode::Additive,
                "disabled" => BlendMode::Disabled,
                name => return Err(format!("Unknown Blending field '{name}'")),
            },
            Self::Regions(v) => *v = array(value)?.iter().map(string).collect::<Result<_, _>>()?,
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
            // ContentParser.init registers Block.class, not Floor.class.
            // Existing bases are traversable by DataPatcher, but a direct
            // readValue(Floor.class, ...) fails its exact class lookup.
            Self::FloorBase(_) => return Err("No content type for class: Floor".into()),
            Self::OptionalBlock(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(registry.block_reference(content(value, ContentType::Block, registry)?))
                };
            }
            Self::Unit(v) => {
                *v = registry.unit_reference(content(value, ContentType::Unit, registry)?);
            }
            Self::OptionalUnit(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(registry.unit_reference(content(value, ContentType::Unit, registry)?))
                };
            }
            Self::RequiredContentRef(v, kind) => *v = resource_ref(value, kind, registry)?,
            Self::OptionalContentRef(v, kind) => *v = if matches!(value, Jval::Null) { None } else { Some(resource_ref(value, kind, registry)?) },
            Self::RequiredOptionalContentRef(v, kind) => {
                if !matches!(value, Jval::Null) { *v = Some(resource_ref(value, kind, registry)?); }
            }
            Self::RequiredOptionalUnit(v) => {
                if !matches!(value, Jval::Null) {
                    *v = Some(registry.unit_reference(content(value, ContentType::Unit, registry)?));
                }
            }
            Self::ContentRefSet(v, kind) => *v = array(value)?.iter().map(|value| resource_ref(value, kind, registry)).collect::<Result<_, _>>()?,
            Self::Content(v, kind) => *v = content(value, kind, registry)?,
            Self::MassDriverBoltRef(_) => unreachable!("declared assets read the MassDriverBolt class"),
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
            Self::ContentRefVec(v, kind) => {
                *v = array(value)?
                    .iter()
                    .map(|value| resource_ref(value, kind, registry))
                    .collect::<Result<_, _>>()?;
            }
            Self::ContentVec(v, kind) => {
                *v = array(value)?
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::OptionalContentVec(v,kind) => *v=if matches!(value,Jval::Null) {None} else {Some(array(value)?.iter().map(|value|content(value,kind,registry)).collect::<Result<_,_>>()?)},
            Self::ResourceBulletMap(_, _) | Self::ResourceBulletEntry(_, _) | Self::ContentMap(_, _, _) | Self::ContentMapEntry(_, _, _) => {
                return Err("Content map replacement requires the live typed content owner".into());
            }
            Self::UnlockableBulletMap(_) | Self::UnlockableBulletEntry(_, _) => {
                return Err("UnlockableContent bullet map replacement requires the live typed content owner".into());
            }
            Self::ItemMultiplierMap(v) => {
                let Jval::Object(fields) = value else { return Err("Expected map object".into()); };
                let entries = fields.iter().map(|(key, value)| Ok((resource_ref(&Jval::String(key.clone()), ContentType::Item, registry)?, number(value)? as f32))).collect::<Result<_, String>>()?;
                *v = std::rc::Rc::new(std::cell::RefCell::new(entries));
            }
            Self::ItemMultiplierEntry(v, key) => {
                if matches!(value, Jval::String(value) if value == "-") { v.borrow_mut().remove(&key); }
                else { v.borrow_mut().insert(key, number(value)? as f32); }
            }
            Self::ItemFloatMap(v) => {
                let Jval::Object(fields) = value else { return Err("Expected map object".into()); };
                *v = fields.iter().map(|(key, value)| {
                    Ok((registry.item_reference(content(&Jval::String(key.clone()), ContentType::Item, registry)?), number(value)? as f32))
                }).collect::<Result<_, String>>()?;
            }
            Self::ItemFloatEntry(v, key) => {
                if matches!(value,Jval::String(value) if value=="-") { v.remove(&key); }
                else { v.insert(key, number(value)? as f32); }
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
            Self::CanvasPalette(v) => {
                *v = array(value)?.iter().map(super::logic_content::palette_color)
                    .collect::<Result<_, _>>()?;
            }
            Self::CanvasColor(v) => *v = super::logic_content::palette_color(value)?,
            Self::I32Vec(v) => {
                *v = array(value)?
                    .iter()
                    .map(integer)
                    .collect::<Result<_, _>>()?
            }
            Self::BoolVec(v) => {
                *v = array(value)?
                    .iter()
                    .map(boolean)
                    .collect::<Result<_, _>>()?
            }
            Self::ItemStackArray(v) => {
                *v = if matches!(value, Jval::Null) { ItemStackArrayRef::null() } else {
                    ItemStackArrayRef::new(array(value)?.iter().map(|value| item_stack_object(value, registry)).collect::<Result<_, _>>()?)
                };
            }
            Self::ItemStackObject(v) => *v = item_stack_object(value, registry)?,
            Self::StackItem(v) => *v = if matches!(value, Jval::Null) { None } else {
                Some(registry.item_reference(content(value, ContentType::Item, registry)?))
            },
            Self::ItemStacks(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| item_stack(value, registry))
                    .collect::<Result<_, _>>()?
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
            Self::RequiredLiquidField(stack, RequirementMember::Content) => stack.borrow_mut().liquid = resource_ref(value, ContentType::Liquid, registry)?,
            Self::RequiredLiquidField(stack, RequirementMember::Amount) => stack.borrow_mut().amount = number(value)? as f32,
            Self::Weapons(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| weapon(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::Patterns(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| super::patch_patterns::construct(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::Pattern(v) => *v = super::patch_patterns::construct(value, registry)?,
            Self::Engines(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| engine(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::Attribute(v, index) => {
                let Jval::Number(n) = value else {
                    return Err(format!("Attribute value must be a number: '{}'", value.to_plain()));
                };
                v.set(index, n.as_f64().unwrap() as f32);
            }
            Self::TurretCoolant(_) => {
                return Err("TurretCoolant requires the original ConsumeLiquidBase parser".into());
            }
            Self::Attributes(v) => {
                let Jval::Object(values) = value else {
                    return Err("Attribute definitions must be objects, e.g. {heat: 10}".into());
                };
                let mut attributes = registry.attributes.write().unwrap();
                let mut next = Attributes::new(attributes.all.len());
                // ContentParser registers each key before child.asFloat(). On
                // error the registration survives, but the field stays intact.
                for (name, value) in values {
                    let id = attributes.get_or_add(name).id;
                    let amount = match value {
                        Jval::Bool(flag) => if *flag { 1.0 } else { 0.0 },
                        Jval::String(text) => text.trim_matches(|c: char| c <= ' ')
                            .parse::<f32>().map_err(|_| format!("Invalid float '{text}'"))?,
                        _ => number(value)? as f32,
                    };
                    next.set(id, amount);
                }
                *v = next;
            }
            Self::Object(_) => {
                return Err(
                    "New object requires a supported concrete ContentParser constructor".into(),
                );
            }
            Self::Consumers(world,reference) => super::patch_consumers::apply(world,&reference,value,registry)?,
        }
        Ok(())
    }
    pub fn append(self, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
        if let Self::Shared(field) = self { return field.with_field(|field| field.append(value, registry)); }
        let values = match value {
            Jval::Array(values) => values.as_slice(),
            value => std::slice::from_ref(value),
        };
        match self {
            Self::ContentRefSet(target, kind) => target.extend(values.iter().map(|value| resource_ref(value, kind, registry)).collect::<Result<Vec<_>, _>>()?),
            Self::Abilities(target) => target.extend(
                values.iter().map(|value| ability(value, registry)).collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Parts(target) => target.extend(values.iter()
                .map(|value| super::patch_parts::draw_part(value, registry))
                .collect::<Result<Vec<_>, _>>()?),
            Self::PartArray(target) => {
                // Seq.addAll mutates the sequence shared by mirrored weapons.
                let added = part_refs(values, registry)?;
                target.borrow_mut().extend(added);
            }
            Self::PartMoves(target) => target.extend(values.iter()
                .map(|value| super::patch_parts::part_move(value, registry))
                .collect::<Result<Vec<_>, _>>()?),
            Self::Regions(target) => target.extend(values.iter().map(string).collect::<Result<Vec<_>, _>>()?),
            Self::BlockFlags(target) => {
                let added = super::block_content_fields::parse_flags(values)?;
                target.extend(added);
                target.sort_by_key(|flag| *flag as u8);
                target.dedup();
            }
            Self::BlockFlagArray(target) => target.extend(
                values.iter().map(optional_block_flag).collect::<Result<Vec<_>, _>>()?,
            ),
            Self::ContentSet(target, kind) => target.extend(
                values
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Colors(target) => {
                target.extend(values.iter().map(color).collect::<Result<Vec<_>, _>>()?)
            }
            Self::RectArray(target) => {
                target.extend(values.iter().map(rect).collect::<Result<Vec<_>, _>>()?);
            }
            Self::ContentRefVec(target, kind) => target.extend(
                values
                    .iter()
                    .map(|value| resource_ref(value, kind, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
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
            Self::CanvasPalette(target) => {
                target.extend(values.iter().map(super::logic_content::palette_color)
                    .collect::<Result<Vec<_>, _>>()?);
            }
            Self::I32Vec(target) => {
                target.extend(values.iter().map(integer).collect::<Result<Vec<_>, _>>()?)
            }
            Self::BoolVec(target) => {
                target.extend(values.iter().map(boolean).collect::<Result<Vec<_>, _>>()?)
            }
            Self::ItemStackArray(target) => {
                let mut entries = target.borrow().to_vec();
                entries.extend(values.iter().map(|value| item_stack_object(value, registry)).collect::<Result<Vec<_>, _>>()?);
                *target = ItemStackArrayRef::new(entries);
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
                let added = values.iter().map(|value| item_stack(value, registry).map(RequirementRef::new)).collect::<Result<Vec<_>, _>>()?;
                let mut entries: Vec<_> = target.borrow().iter().cloned().collect();
                entries.extend(added);
                *target = RequirementArray::from_refs(entries);
            }
            Self::RequiredLiquids(target) => {
                let added = values.iter().map(|value| liquid_stack(value, registry).map(RequirementRef::new)).collect::<Result<Vec<_>, _>>()?;
                let mut entries: Vec<_> = target.borrow().iter().cloned().collect();
                entries.extend(added);
                *target = RequirementArray::from_refs(entries);
            }
            Self::PatternArray(target) => {
                let mut entries = target.borrow().to_vec();
                entries.extend(values.iter().map(|value| super::patch_patterns::construct(value, registry).map(PatternRef::from)).collect::<Result<Vec<_>, _>>()?);
                *target = PatternArray::from_refs(entries);
            }
            Self::BarrelArray(target) => {
                let mut entries = target.borrow().to_vec();
                entries.extend(values.iter().map(|value| number(value).map(|n| n as f32)).collect::<Result<Vec<_>, _>>()?);
                *target = entries.into();
            }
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
pub(super) fn boolean(value: &Jval) -> Result<bool, String> {
    match value {
        Jval::Bool(value) => Ok(*value),
        Jval::String(value) => Ok(value.eq_ignore_ascii_case("true")),
        _ => Err("Expected boolean".into()),
    }
}
fn optional_block_flag(value: &Jval) -> Result<Option<BlockFlag>, String> {
    if matches!(value, Jval::Null) {
        Ok(None)
    } else {
        super::block_content_fields::flag(&string(value)?).map(Some)
    }
}
fn rect(value: &Jval) -> Result<Rect, String> {
    match value {
        Jval::Array(values) if values.len() == 4 => Ok(Rect::new(
            number(&values[0])? as f32,
            number(&values[1])? as f32,
            number(&values[2])? as f32,
            number(&values[3])? as f32,
        )),
        Jval::Object(fields) => {
            let mut rect = Rect::default();
            for (name, value) in fields {
                let target = match name.as_str() {
                    "x" => &mut rect.x,
                    "y" => &mut rect.y,
                    "width" => &mut rect.width,
                    "height" => &mut rect.height,
                    _ => return Err(format!("Unknown Rect field '{name}'")),
                };
                *target = number(value)? as f32;
            }
            Ok(rect)
        }
        Jval::Array(_) => Err("Rect array requires exactly four numbers".into()),
        _ => Err("Rect constructor requires a four-number array or object".into()),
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
pub(super) fn color(value: &Jval) -> Result<Color, String> {
    Color::from_hex(&string(value)?).map_err(|error| format!("Invalid color: {error}"))
}
static NEXT_INLINE_EFFECT: AtomicU64 = AtomicU64::new(0);
static INLINE_EFFECTS: OnceLock<Mutex<BTreeMap<String, Jval>>> = OnceLock::new();

fn inline_effects() -> &'static Mutex<BTreeMap<String, Jval>> {
    INLINE_EFFECTS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

pub(crate) fn inline_effect_source(name: &str) -> Option<Jval> {
    inline_effects().lock().unwrap().get(name).cloned()
}

/// Resolve a pending constructor against the same Sound objects as the patch reader.
pub(crate) fn register_inline_effect(
    effects: &mut crate::entities::effect::EffectSystem,
    name: &str,
    sounds: &super::declared_sounds::DeclaredSounds,
    headless: bool,
) -> Result<(), String> {
    let Some(source) = inline_effect_source(name) else { return Err(format!("Unknown Effect '{name}'")); };
    // DeclaredSounds already holds the live Core.assets name-to-object bindings.
    let loaded_sounds = HashSet::new();
    let sound_context = super::declared_assets::EffectSoundContext {
        sounds,
        headless,
        allow_asset_loading: false,
        loaded_sounds: &loaded_sounds,
    };
    let mut warnings = Vec::new();
    // DataPatcher's parser disables arbitrary qualified class resolution;
    // direct typed field assignment must retain that boundary as well.
    let registered_name = super::effect_content::read(&source, effects, &sound_context, &mut warnings, false)?;
    for warning in warnings {
        eprintln!("{name}: {warning}");
    }
    let id = effects.find(&registered_name).ok_or_else(|| format!("Effect definition '{registered_name}' was not registered"))?.id;
    effects.register_alias(name, id);
    Ok(())
}

fn effect_name(value: &Jval) -> Result<String, String> {
    if let Jval::String(name) = value {
        if inline_effect_source(name).is_some() {
            return Ok(name.clone());
        }
        if !super::patch_assets::VANILLA_EFFECTS.contains(&name.as_str()) {
            return Err(format!("Unknown Fx field '{name}'"));
        }
        return Ok(name.clone());
    }
    if !matches!(value, Jval::Object(_) | Jval::Array(_)) {
        return Err("Effect constructor requires an object, array or Fx field name".into());
    }
    let name = format!("@pending-effect-{}", NEXT_INLINE_EFFECT.fetch_add(1, Ordering::Relaxed));
    inline_effects().lock().unwrap().insert(name.clone(), value.clone());
    Ok(name)
}
fn attribute_id(value: &Jval, registry: &ContentRegistry) -> Result<usize, String> {
    // Jval.plain normalizes numeric names before JsonValue.asString.
    // The class parser also runs for an explicit null on SolidPump.
    let name = match value {
        Jval::Number(_) => value.to_plain(),
        Jval::Null => return Err("key cannot be null.".into()),
        _ => string(value)?,
    };
    Ok(registry.attributes.write().unwrap().get_or_add(&name).id)
}
fn content(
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
pub(super) fn builtin_bullet(
    name: &str,
    bullets: Option<crate::content::bullets::Bullets>,
) -> Result<ContentId, String> {
    let bullets = bullets.ok_or("BulletType symbol resolution requires the live CombatWorld")?;
    Ok(match name {
        "placeholder" => bullets.placeholder,
        "damageLightning" => bullets.damage_lightning,
        "damageLightningGround" => bullets.damage_lightning_ground,
        "damageLightningAir" => bullets.damage_lightning_air,
        "fireball" => bullets.fireball,
        "spaceLiquid" => bullets.space_liquid,
        _ => return Err(format!("Unknown Bullets field '{name}'")),
    })
}
pub(super) fn payload_content(name: &str, registry: &ContentRegistry) -> Result<PayloadContent, String> {
    let key = unlockable(name, registry)?;
    match key.content_type {
        ContentType::Block => Ok(PayloadContent::Block(registry.block_reference(key.id))),
        ContentType::Unit => Ok(PayloadContent::Unit(registry.unit_reference(key.id))),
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
fn item_stack(value: &Jval, registry: &ContentRegistry) -> Result<ItemStack, String> {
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
fn liquid_stack(value: &Jval, registry: &ContentRegistry) -> Result<LiquidStack, String> {
    if let Jval::String(text) = value {
        let (name, amount) = text
            .split_once('/')
            .ok_or("LiquidStack string requires liquid/amount")?;
        return Ok(LiquidStack::new(
            resource_ref(
                &Jval::String(name.to_owned()),
                ContentType::Liquid,
                registry,
            )?,
            amount.parse().map_err(|_| "Invalid liquid amount")?,
        ));
    }
    let mut stack = LiquidStack::new(registry.liquid_builtin_reference(crate::content::Liquids::WATER), 0.0);
    assign_inline(&mut stack, value, registry)?;
    Ok(stack)
}
fn part_refs(values: &[Jval], registry: &ContentRegistry) -> Result<Vec<PartRef>, String> {
    values.iter()
        .map(|value| super::patch_parts::draw_part(value, registry).map(PartRef::from))
        .collect()
}
fn weapon(value: &Jval, registry: &ContentRegistry) -> Result<WeaponRef, String> {
    weapon_with(value, registry, &mut |field, value| field.assign(value, registry))
}
fn ability(value: &Jval, registry: &ContentRegistry) -> Result<crate::entities::abilities::Ability, String> {
    ability_with(value, registry, &mut |field, value| field.assign(value, registry))
}
pub(crate) fn ability_with_assets(
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut super::declared_assets::DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<crate::entities::abilities::Ability, String> {
    ability_with(value, registry, &mut |field, value| {
        if field.bullet_field() {
            assets.assign_bullet(field, value, registry, warnings)
        } else {
            assets.assign(field, value, registry, warnings)
        }
    })
}
fn ability_with(
    value: &Jval,
    registry: &ContentRegistry,
    assign: &mut impl for<'field> FnMut(Field<'field>, &Jval) -> Result<(), String>,
) -> Result<crate::entities::abilities::Ability, String> {
    use crate::entities::abilities::{
        Ability, ArmorPlateAbility, EmptyDataAbility, EnergyFieldAbility, ForceFieldAbility,
        LiquidExplodeAbility, LiquidRegenAbility, MoveEffectAbility, MoveLightningAbility,
        RegenAbility, RepairFieldAbility, ShieldArcAbility, ShieldRegenFieldAbility,
        SpawnDeathAbility, StatusFieldAbility, SuppressionFieldAbility, UnitSpawnAbility,
    };

    let Jval::Object(fields) = value else {
        return Err("Ability constructor requires an object".into());
    };
    let name = fields
        .iter()
        .find(|(name, _)| name == "type")
        .map(|(_, value)| string(value))
        .transpose()?
        .ok_or("Ability constructor requires a 'type' string")?;
    let mut chars = name.chars();
    let class = chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    });
    let mut ability = match class.as_str() {
        "ArmorPlateAbility" => Ability::ArmorPlate(ArmorPlateAbility::default()),
        "EmptyDataAbility" => Ability::EmptyData(EmptyDataAbility::default()),
        "EnergyFieldAbility" => Ability::EnergyField(EnergyFieldAbility::with_defaults(registry)),
        "ForceFieldAbility" => Ability::ForceField(ForceFieldAbility::default()),
        "LiquidExplodeAbility" => Ability::LiquidExplode(LiquidExplodeAbility::new(
            registry.liquid_builtin_reference(crate::content::Liquids::WATER),
        )),
        "LiquidRegenAbility" => Ability::LiquidRegen(LiquidRegenAbility::default()),
        "MoveEffectAbility" => Ability::MoveEffect(MoveEffectAbility::default()),
        "MoveLightningAbility" => Ability::MoveLightning(MoveLightningAbility::default()),
        "RegenAbility" => Ability::Regen(RegenAbility::default()),
        "RepairFieldAbility" => Ability::RepairField(RepairFieldAbility::default()),
        "ShieldArcAbility" => Ability::ShieldArc(ShieldArcAbility::default()),
        "ShieldRegenFieldAbility" => Ability::ShieldRegenField(ShieldRegenFieldAbility::default()),
        "SpawnDeathAbility" => Ability::SpawnDeath(SpawnDeathAbility::default()),
        "StatusFieldAbility" => Ability::StatusField(StatusFieldAbility::default()),
        "SuppressionFieldAbility" => Ability::SuppressionField(SuppressionFieldAbility::default()),
        "UnitSpawnAbility" => Ability::UnitSpawn(UnitSpawnAbility::default()),
        _ => return Err(format!("Unsupported Ability class '{name}': no native ContentParser constructor")),
    };
    for (name, value) in fields {
        if name != "type" {
            assign(ability_field(&mut ability, name)?, value)?;
        }
    }
    let missing = match &ability {
        Ability::LiquidExplode(value) if value.liquid.is_none() => Some("liquid"),
        Ability::LiquidRegen(value) if value.liquid.is_none() => Some("liquid"),
        Ability::SpawnDeath(value) if value.unit.is_none() => Some("unit"),
        Ability::StatusField(value) if value.effect.is_none() => Some("effect"),
        Ability::UnitSpawn(value) if value.unit.is_none() => Some("unit"),
        _ => None,
    };
    if let Some(field) = missing {
        return Err(format!("'{field}' in {class} is missing and cannot be null"));
    }
    Ok(ability)
}
fn ability_field<'a>(
    ability: &'a mut crate::entities::abilities::Ability,
    name: &str,
) -> Result<Field<'a>, String> {
    use crate::entities::abilities::Ability;

    match name {
        "display" => return Ok(Field::Bool(&mut ability.data_mut().display)),
        "data" => return Ok(Field::F32Cell(&ability.data().data)),
        _ => {}
    }
    Ok(match ability {
        Ability::ArmorPlate(value) => match name {
            "plateRegion" => Field::TextureRegion(&mut value.plate_region_name, value.plate_region.get_mut()),
            "shineRegion" => Field::TextureRegion(&mut value.shine_region_name, value.shine_region.get_mut()),
            "plateSuffix" => Field::Text(&mut value.plate_suffix),
            "shineSuffix" => Field::Text(&mut value.shine_suffix),
            "color" => Field::OptionalColor(&mut value.color),
            "shineSpeed" => Field::F32(&mut value.shine_speed),
            "z" => Field::F32(&mut value.z),
            "drawPlate" => Field::Bool(&mut value.draw_plate),
            "drawShine" => Field::Bool(&mut value.draw_shine),
            "healthMultiplier" => Field::F32(&mut value.health_multiplier),
            _ => return Err(format!("Unknown ArmorPlateAbility field '{name}'")),
        },
        Ability::EmptyData(_) => return Err(format!("Unknown EmptyDataAbility field '{name}'")),
        Ability::EnergyField(value) => match name {
            "damage" => Field::F32(&mut value.damage),
            "reload" => Field::F32(&mut value.reload),
            "range" => Field::F32(&mut value.range),
            "healEffect" => Field::EffectName(&mut value.heal_effect),
            "hitEffect" => Field::EffectName(&mut value.hit_effect),
            "damageEffect" => Field::EffectName(&mut value.damage_effect),
            "status" => Field::RequiredOptionalContentRef(&mut value.status, ContentType::Status),
            "shootSound" => Field::SoundName(&mut value.shoot_sound),
            "statusDuration" => Field::F32(&mut value.status_duration),
            "x" => Field::F32(&mut value.x),
            "y" => Field::F32(&mut value.y),
            "targetGround" => Field::Bool(&mut value.target_ground),
            "targetAir" => Field::Bool(&mut value.target_air),
            "hitBuildings" => Field::Bool(&mut value.hit_buildings),
            "hitUnits" => Field::Bool(&mut value.hit_units),
            "maxTargets" => Field::I32(&mut value.max_targets),
            "healPercent" => Field::F32(&mut value.heal_percent),
            "sameTypeHealMult" => Field::F32(&mut value.same_type_heal_mult),
            "displayHeal" => Field::Bool(&mut value.display_heal),
            "layer" => Field::F32(&mut value.layer),
            "blinkScl" => Field::F32(&mut value.blink_scl),
            "blinkSize" => Field::F32(&mut value.blink_size),
            "effectRadius" => Field::F32(&mut value.effect_radius),
            "sectorRad" => Field::F32(&mut value.sector_rad),
            "rotateSpeed" => Field::F32(&mut value.rotate_speed),
            "sectors" => Field::I32(&mut value.sectors),
            "color" => Field::Color(&mut value.color),
            "useAmmo" => Field::Bool(&mut value.use_ammo),
            _ => return Err(format!("Unknown EnergyFieldAbility field '{name}'")),
        },
        Ability::ForceField(value) => match name {
            "radius" => Field::F32(&mut value.radius),
            "regen" => Field::F32(&mut value.regen),
            "max" => Field::F32(&mut value.max),
            "cooldown" => Field::F32(&mut value.cooldown),
            "sides" => Field::I32(&mut value.sides),
            "rotation" => Field::F32(&mut value.rotation),
            "breakSound" => Field::SoundName(&mut value.break_sound),
            "hitSound" => Field::SoundName(&mut value.hit_sound),
            "hitSoundVolume" => Field::F32(&mut value.hit_sound_volume),
            _ => return Err(format!("Unknown ForceFieldAbility field '{name}'")),
        },
        Ability::LiquidExplode(value) => match name {
            "liquid" => Field::RequiredOptionalContentRef(&mut value.liquid, ContentType::Liquid),
            "amount" => Field::F32(&mut value.amount),
            "radAmountScale" => Field::F32(&mut value.rad_amount_scale),
            "radScale" => Field::F32(&mut value.rad_scale),
            "noiseMag" => Field::F32(&mut value.noise_mag),
            "noiseScl" => Field::F32(&mut value.noise_scl),
            _ => return Err(format!("Unknown LiquidExplodeAbility field '{name}'")),
        },
        Ability::LiquidRegen(value) => match name {
            "liquid" => Field::RequiredOptionalContentRef(&mut value.liquid, ContentType::Liquid),
            "slurpSpeed" => Field::F32(&mut value.slurp_speed),
            "regenPerSlurp" => Field::F32(&mut value.regen_per_slurp),
            "slurpEffectChance" => Field::F32(&mut value.slurp_effect_chance),
            "slurpEffect" => Field::EffectName(&mut value.slurp_effect),
            _ => return Err(format!("Unknown LiquidRegenAbility field '{name}'")),
        },
        Ability::MoveEffect(value) => match name {
            "minVelocity" => Field::F32(&mut value.min_velocity),
            "interval" => Field::F32(&mut value.interval),
            "chance" => Field::F32(&mut value.chance),
            "amount" => Field::I32(&mut value.amount),
            "x" => Field::F32(&mut value.x),
            "y" => Field::F32(&mut value.y),
            "rotation" => Field::F32(&mut value.rotation),
            "rangeX" => Field::F32(&mut value.range_x),
            "rangeY" => Field::F32(&mut value.range_y),
            "rangeLengthMin" => Field::F32(&mut value.range_length_min),
            "rangeLengthMax" => Field::F32(&mut value.range_length_max),
            "rotateEffect" => Field::Bool(&mut value.rotate_effect),
            "effectParam" => Field::F32(&mut value.effect_param),
            "teamColor" => Field::Bool(&mut value.team_color),
            "parentizeEffects" => Field::Bool(&mut value.parentize_effects),
            "color" => Field::Color(&mut value.color),
            "effect" => Field::EffectName(&mut value.effect),
            _ => return Err(format!("Unknown MoveEffectAbility field '{name}'")),
        },
        Ability::MoveLightning(value) => match name {
            "damage" => Field::F32(&mut value.damage),
            "chance" => Field::F32(&mut value.chance),
            "length" => Field::I32(&mut value.length),
            "minSpeed" => Field::F32(&mut value.min_speed),
            "maxSpeed" => Field::F32(&mut value.max_speed),
            "color" => Field::Color(&mut value.color),
            "y" => Field::F32(&mut value.y),
            "x" => Field::F32(&mut value.x),
            "alternate" => Field::Bool(&mut value.alternate),
            "heatRegion" => Field::Text(&mut value.heat_region),
            "bullet" => Field::OptionalContent(&mut value.bullet, ContentType::Bullet),
            "bulletAngle" => Field::F32(&mut value.bullet_angle),
            "bulletSpread" => Field::F32(&mut value.bullet_spread),
            "shootEffect" => Field::EffectName(&mut value.shoot_effect),
            "parentizeEffects" => Field::Bool(&mut value.parentize_effects),
            "shootSound" => Field::SoundName(&mut value.shoot_sound),
            _ => return Err(format!("Unknown MoveLightningAbility field '{name}'")),
        },
        Ability::Regen(value) => match name {
            "percentAmount" => Field::F32(&mut value.percent_amount),
            "amount" => Field::F32(&mut value.amount),
            _ => return Err(format!("Unknown RegenAbility field '{name}'")),
        },
        Ability::RepairField(value) => match name {
            "amount" => Field::F32(&mut value.amount),
            "reload" => Field::F32(&mut value.reload),
            "range" => Field::F32(&mut value.range),
            "healPercent" => Field::F32(&mut value.heal_percent),
            "healEffect" => Field::EffectName(&mut value.heal_effect),
            "activeEffect" => Field::EffectName(&mut value.active_effect),
            "sound" => Field::SoundName(&mut value.sound),
            "soundVolume" => Field::F32(&mut value.sound_volume),
            "parentizeEffects" => Field::Bool(&mut value.parentize_effects),
            "sameTypeHealMult" => Field::F32(&mut value.same_type_heal_mult),
            "maxTargets" => Field::I32(&mut value.max_targets),
            "smartHeal" => Field::Bool(&mut value.smart_heal),
            "smartHealPercent" => Field::F32(&mut value.smart_heal_percent),
            "smartHealStrength" => Field::F32(&mut value.smart_heal_strength),
            "smartDowntime" => Field::F32(&mut value.smart_downtime),
            "smartInterval" => Field::F32(&mut value.smart_interval),
            "randDesync" => Field::F32(&mut value.rand_desync),
            _ => return Err(format!("Unknown RepairFieldAbility field '{name}'")),
        },
        Ability::ShieldArc(value) => match name {
            "radius" => Field::F32(&mut value.radius),
            "regen" => Field::F32(&mut value.regen),
            "max" => Field::F32(&mut value.max),
            "cooldown" => Field::F32(&mut value.cooldown),
            "angle" => Field::F32(&mut value.angle),
            "angleOffset" => Field::F32(&mut value.angle_offset),
            "x" => Field::F32(&mut value.x),
            "y" => Field::F32(&mut value.y),
            "whenShooting" => Field::Bool(&mut value.when_shooting),
            "width" => Field::F32(&mut value.width),
            "chanceDeflect" => Field::F32(&mut value.chance_deflect),
            "reflectBuildingDamage" => Field::F32(&mut value.reflect_building_damage),
            "reflectVel" => Field::F32(&mut value.reflect_vel),
            "reflectTime" => Field::F32(&mut value.reflect_time),
            "deflectSound" => Field::SoundName(&mut value.deflect_sound),
            "breakSound" => Field::SoundName(&mut value.break_sound),
            "hitSound" => Field::SoundName(&mut value.hit_sound),
            "hitSoundVolume" => Field::F32(&mut value.hit_sound_volume),
            "missileUnitMultiplier" => Field::F32(&mut value.missile_unit_multiplier),
            "drawArc" => Field::Bool(&mut value.draw_arc),
            "region" => Field::OptionalText(&mut value.region),
            "color" => Field::OptionalColor(&mut value.color),
            "offsetRegion" => Field::Bool(&mut value.offset_region),
            "pushUnits" => Field::Bool(&mut value.push_units),
            "pushDiffLayer" => Field::Bool(&mut value.push_diff_layer),
            "pushEffect" => Field::EffectName(&mut value.push_effect),
            _ => return Err(format!("Unknown ShieldArcAbility field '{name}'")),
        },
        Ability::ShieldRegenField(value) => match name {
            "amount" => Field::F32(&mut value.amount),
            "max" => Field::F32(&mut value.max),
            "reload" => Field::F32(&mut value.reload),
            "range" => Field::F32(&mut value.range),
            "applyEffect" => Field::EffectName(&mut value.apply_effect),
            "activeEffect" => Field::EffectName(&mut value.active_effect),
            "sound" => Field::SoundName(&mut value.sound),
            "soundVolume" => Field::F32(&mut value.sound_volume),
            "parentizeEffects" => Field::Bool(&mut value.parentize_effects),
            _ => return Err(format!("Unknown ShieldRegenFieldAbility field '{name}'")),
        },
        Ability::SpawnDeath(value) => match name {
            "unit" => Field::RequiredOptionalUnit(&mut value.unit),
            "amount" => Field::I32(&mut value.amount),
            "randAmount" => Field::I32(&mut value.rand_amount),
            "spread" => Field::F32(&mut value.spread),
            "faceOutwards" => Field::Bool(&mut value.face_outwards),
            _ => return Err(format!("Unknown SpawnDeathAbility field '{name}'")),
        },
        Ability::StatusField(value) => match name {
            "effect" => Field::RequiredOptionalContentRef(&mut value.effect, ContentType::Status),
            "duration" => Field::F32(&mut value.duration),
            "reload" => Field::F32(&mut value.reload),
            "range" => Field::F32(&mut value.range),
            "onShoot" => Field::Bool(&mut value.on_shoot),
            "applyEffect" => Field::EffectName(&mut value.apply_effect),
            "activeEffect" => Field::EffectName(&mut value.active_effect),
            "effectX" => Field::F32(&mut value.effect_x),
            "effectY" => Field::F32(&mut value.effect_y),
            "parentizeEffects" => Field::Bool(&mut value.parentize_effects),
            "effectSizeParam" => Field::Bool(&mut value.effect_size_param),
            "color" => Field::Color(&mut value.color),
            _ => return Err(format!("Unknown StatusFieldAbility field '{name}'")),
        },
        Ability::SuppressionField(value) => match name {
            "reload" => Field::F32(&mut value.reload),
            "maxDelay" => Field::F32(&mut value.max_delay),
            "range" => Field::F32(&mut value.range),
            "orbRadius" => Field::F32(&mut value.orb_radius),
            "orbMidScl" => Field::F32(&mut value.orb_mid_scl),
            "orbSinScl" => Field::F32(&mut value.orb_sin_scl),
            "orbSinMag" => Field::F32(&mut value.orb_sin_mag),
            "color" => Field::Color(&mut value.color),
            "layer" => Field::F32(&mut value.layer),
            "x" => Field::F32(&mut value.x),
            "y" => Field::F32(&mut value.y),
            "particles" => Field::I32(&mut value.particles),
            "particleSize" => Field::F32(&mut value.particle_size),
            "particleLen" => Field::F32(&mut value.particle_len),
            "rotateScl" => Field::F32(&mut value.rotate_scl),
            "particleLife" => Field::F32(&mut value.particle_life),
            "active" => Field::Bool(&mut value.active),
            "particleInterp" => Field::Interp(&mut value.particle_interp),
            "particleColor" => Field::Color(&mut value.particle_color),
            "effectColor" => Field::Color(&mut value.effect_color),
            "applyParticleChance" => Field::F32(&mut value.apply_particle_chance),
            _ => return Err(format!("Unknown SuppressionFieldAbility field '{name}'")),
        },
        Ability::UnitSpawn(value) => match name {
            "unit" => Field::RequiredOptionalUnit(&mut value.unit),
            "spawnTime" => Field::F32(&mut value.spawn_time),
            "spawnX" => Field::F32(&mut value.spawn_x),
            "spawnY" => Field::F32(&mut value.spawn_y),
            "spawnEffect" => Field::EffectName(&mut value.spawn_effect),
            "parentizeEffects" => Field::Bool(&mut value.parentize_effects),
            _ => return Err(format!("Unknown UnitSpawnAbility field '{name}'")),
        },
    })
}

pub(crate) fn weapon_with_assets(
    value: &Jval, registry: &ContentRegistry,
    assets: &mut super::declared_assets::DeclaredReadAssets<'_>, warnings: &mut Vec<String>,
) -> Result<WeaponRef, String> {
    weapon_with(value, registry, &mut |field, value| assets.assign(field, value, registry, warnings))
}
fn weapon_with(
    value: &Jval, registry: &ContentRegistry,
    assign: &mut impl for<'field> FnMut(Field<'field>, &Jval) -> Result<(), String>,
) -> Result<WeaponRef, String> {
    use crate::type_::weapons::{RepairBeamWeapon, PointDefenseWeapon, PointDefenseBulletWeapon};
    let Jval::Object(fields) = value else {
        return Err("Weapon constructor requires an object".into());
    };
    let class = fields.iter().find(|(name, _)| name == "type")
        .map(|(_, value)| string(value)).transpose()?.unwrap_or_default();
    // ContentParser.resolve capitalizes the first character for ClassMap lookup.
    // Fully qualified names below identify the same implemented native classes.
    let class = if class.starts_with("mindustry.type.") {
        class
    } else {
        let mut chars = class.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    };
    let mut weapon = match class.as_str() {
        "" | "Weapon" | "mindustry.type.Weapon" => Weapon::with_defaults(registry),
        "RepairBeamWeapon" | "mindustry.type.weapons.RepairBeamWeapon" =>
            Weapon::repair_beam("", RepairBeamWeapon::default(), registry),
        "PointDefenseWeapon" | "mindustry.type.weapons.PointDefenseWeapon" =>
            Weapon::point_defense("", PointDefenseWeapon::default(), registry),
        "PointDefenseBulletWeapon" | "mindustry.type.weapons.PointDefenseBulletWeapon" =>
            Weapon::point_defense_bullet("", PointDefenseBulletWeapon::default(), registry),
        "BuildWeapon" | "MineWeapon" | "mindustry.type.weapons.BuildWeapon" |
        "mindustry.type.weapons.MineWeapon" => return Err(format!(
            "Weapon class {class} requires its constructor-owned BulletType registration context"
        )),
        _ => return Err(format!("Weapon class {class} has no native ContentParser constructor")),
    };
    for (name, value) in fields {
        if name == "type" { continue; }
        let mut field = Field::Object(&mut weapon);
        for segment in name.split('.') {
            field = field.child(segment, registry)?;
        }
        assign(field, value)?;
    }
    // ContentParser constructs and reads fields only. UnitType.init/load own
    // weapon initialization and region-part loading after all fields are read.
    Ok(weapon.into())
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
            "laserColor" => Field::WeaponColor(&mut value.laser_color),
            "laserTopColor" => Field::WeaponColor(&mut value.laser_top_color),
            "healColor" => Field::WeaponColor(&mut value.heal_color),
            "healEffect" => Field::EffectName(&mut value.heal_effect),
            _ => return Err(format!("Unknown or not-yet-mapped RepairBeamWeapon field '{name}'")),
        },
        WeaponBehavior::PointDefense(value) => match name {
            "color" => Field::WeaponColor(&mut value.color),
            "beamEffect" => Field::EffectName(&mut value.beam_effect),
            _ => return Err(format!("Unknown or not-yet-mapped PointDefenseWeapon field '{name}'")),
        },
        WeaponBehavior::PointDefenseBullet(value) if name == "damageTargetWeight" =>
            Field::F32(&mut value.damage_target_weight),
        _ => return Err(format!("Unknown or not-yet-mapped Weapon field '{name}'")),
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
impl PatchObject for Rect {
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
            "liquid" => Field::RequiredContentRef(&mut self.liquid, ContentType::Liquid),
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
        "databaseCategory" => Field::OptionalText(&mut content.database_category),
        "databaseTag" => Field::OptionalText(&mut content.database_tag),
        _ => return Err(format!("Unknown or not-yet-mapped typed field '{name}'")),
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

pub(super) fn interpolation_value(value: &Jval) -> Result<crate::arc::math::Interp, String> {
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

// ContentParser's array rule runs before the headless scalar rule, including
// nested arrays. The array allocation is the actual RandomSound child list.
fn read_sound_choice(
    value: &Jval,
    scalar: &mut impl FnMut(&Jval) -> Result<String, String>,
) -> Result<crate::audio::SoundChoice, String> {
    Ok(if let Jval::Array(values) = value {
        let mut children = Vec::with_capacity(values.len());
        for value in values {
            children.push(read_sound_choice(value, scalar)?);
        }
        crate::audio::SoundChoice::Random(children.into())
    } else {
        crate::audio::SoundChoice::Named(scalar(value)?)
    })
}

impl PatchObject for crate::type_::TeamEntry {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        if name == "team" { return Ok(Field::Team(&mut self.team)); }
        unlockable_field(&mut self.unlockable, name)
    }
}

// ContentParser.classParsers.get(Team.class); shared with reflected DataPatcher fields.
pub(crate) fn parse_team(value: &Jval) -> Result<crate::TeamId, String> {
    Ok(match value {
        Jval::String(name) => crate::game::Team::base_teams().iter()
            .find(|team| team.name == *name).map(|team| team.id)
            .ok_or_else(|| format!("Unknown team: {name}"))?,
        Jval::Number(value) => {
            let id = value.as_f64().unwrap() as i32;
            if !(0..256).contains(&id) { return Err(format!("Unknown team: {value}")); }
            crate::game::Team::get(id).id
        }
        value => return Err(format!("Unknown team: {}. Team must either be a string or a number.", value.to_plain())),
    })
}

pub(super) fn resource_ref(value: &Jval, kind: ContentType, registry: &ContentRegistry) -> Result<ContentRef, String> {
    let id = content(value, kind, registry)?;
    Ok(match kind {
        ContentType::Block => registry.block_reference(id),
        ContentType::Item => registry.item_reference(id),
        ContentType::Liquid => registry.liquid_reference(id),
        ContentType::Status => registry.status_reference(id),
        _ => unreachable!(),
    })
}
fn resource_value(reference: ContentRef) -> crate::ctype::ContentValue {
    match reference.key().content_type {
        ContentType::Block => crate::ctype::ContentValue::Block(reference),
        ContentType::Item => crate::ctype::ContentValue::Item(reference),
        ContentType::Liquid => crate::ctype::ContentValue::Liquid(reference),
        ContentType::Status => crate::ctype::ContentValue::Status(reference),
        _ => unreachable!(),
    }
}
fn item_stack_object(value: &Jval, registry: &ContentRegistry) -> Result<Option<ItemStackRef>, String> {
    if matches!(value, Jval::Null) { return Ok(None); }
    if let Jval::String(_) = value {
        let stack = item_stack(value, registry)?;
        return Ok(Some(ItemStackRef::from_value(stack, registry.item_reference(stack.item))));
    }
    // ContentParser uses the serialization-only constructor, then assigns fields.
    let stack = ItemStackRef::serialization_default(&registry.item_builtin_reference(crate::content::Items::COPPER));
    let Jval::Object(fields) = value else { return Err("ItemStack must be an object or item/amount string".into()); };
    for (name, value) in fields {
        SharedField::Stack(stack.clone(), name.clone()).with_field(|field| field.assign(value, registry))?;
    }
    Ok(Some(stack))
}
