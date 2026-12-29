// Source: core/src/mindustry/ctype/{Content,MappableContent,UnlockableContent}.java
// Source: core/src/mindustry/type/{Item,Liquid,StatusEffect,UnitType,Weather,Weapon,ItemStack,LiquidStack}.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/entities/bullet/BulletType.java
//! The same typed fields as ContentParser, resolved anew on every access.
//! JS wrappers keep the original content reference and a path, never a borrow
//! into an engine Vec, a detached clone of a weapon, or a copied color.
use super::{
    GameHost, HostError, HostHandle, HostReference, HostValue, bool_value, number_value, renderer,
    string_value,
};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::ContentType,
    entities::effect::EffectSystem,
    modding::{
        patch_blocks,
        patch_campaign::CampaignField,
        patch_fields::{Field, PatchObject, RequirementMember},
    },
    type_::PlanetGeneratorKind,
};
use std::rc::Rc;

// Planet.generator is a replaceable reference. Cache its JS proxy by the
// actual generator, not "planet:id.generator", so aliases survive a patch.
fn planet_generator(
    generator: &PlanetGeneratorKind,
    loadout: &Option<crate::game::SchematicHandle>,
) -> Result<HostValue, String> {
    let (class, id) = match generator {
        PlanetGeneratorKind::Erekir(g) => ("ErekirPlanetGenerator", Rc::as_ptr(g) as usize),
        PlanetGeneratorKind::Serpulo(g) => ("SerpuloPlanetGenerator", Rc::as_ptr(g) as usize),
        PlanetGeneratorKind::Tantros(g) => ("TantrosPlanetGenerator", Rc::as_ptr(g) as usize),
        PlanetGeneratorKind::Asteroid { .. } => {
            return Err("No JavaScript binding for AsteroidGenerator".into());
        }
    };
    Ok(HostHandle::new(
        format!("mindustry.maps.planet.{class}"),
        format!("planet-generator:{id}"),
    )
    .retaining(HostReference::PlanetGenerator(generator.clone(), loadout.clone())))
}

fn region_array(regions: &crate::graphics::draw::TextureRegionArray) -> HostValue {
    regions.as_ref().map_or(HostValue::Null, |regions| {
        HostValue::Array(
            regions
                .iter()
                .map(|region| region.clone().map_or(HostValue::Null, renderer::region_handle))
                .collect(),
        )
    })
}

#[derive(Clone, Debug)]
pub(super) struct Member {
    owner: HostHandle,
    path: Vec<String>,
}

// PatchObject::field borrows the owner mutably. Resolve any referenced
// definition immediately after releasing that borrow, before entering JS.
enum Read {
    Value(HostValue),
    Content(ContentType, ContentId),
    Entries(Vec<Read>),
}

impl Read {
    fn resolve(self, host: &GameHost<'_>) -> HostValue {
        match self {
            Self::Value(value) => value,
            Self::Content(kind, id) => host.catalog_value(kind, id),
            Self::Entries(values) => HostValue::Array(
                values
                    .into_iter()
                    .map(|value| value.resolve(host))
                    .collect(),
            ),
        }
    }
}

impl Member {
    pub(super) fn root(owner: &HostHandle, name: &str) -> Self {
        Self {
            owner: owner.clone(),
            path: vec![name.to_owned()],
        }
    }
    fn child(&self, name: impl ToString) -> Self {
        let mut next = self.clone();
        next.path.push(name.to_string());
        next
    }
    fn object(&self, class: &str) -> HostValue {
        HostHandle::new(
            class,
            format!("member:{}:{}", self.owner.key(), self.path.join(".")),
        )
        .retaining(HostReference::Member(Rc::new(self.clone())))
    }
    fn array(&self, len: usize, class: &str) -> HostValue {
        HostValue::Array((0..len).map(|i| self.child(i).object(class)).collect())
    }

    /// The block dispatcher also exposes fields on the actual derived block,
    /// including turrets, factories, distributors and environmental floors.
    fn with<R>(
        &self,
        host: &mut GameHost<'_>,
        action: impl FnOnce(Field<'_>, &EffectSystem) -> Result<R, String>,
    ) -> Result<R, HostError> {
        let name = self.path[0].as_str();
        let registry = host.registry;
        let logic = &mut *host.logic;
        let effects = &logic.effects;
        let field = |mut value: Field<'_>| {
            for child in &self.path[1..] {
                value = value.child(child, registry)?;
            }
            action(value, effects)
        };
        if let Some(HostReference::PlanetGenerator(generator, _)) = &self.owner.reference {
            // Clone only the Rc handle. Its typed fields are projected RefMut
            // guards into the retained instance, just as for PatchAsset.
            let mut handle = generator.clone();
            return handle.field(name).and_then(field).map_err(HostError::new);
        }
        let (kind, id) = GameHost::parse_content(&self.owner)?;
        let index = id as usize;
        let world = &mut logic.world;
        if kind == ContentType::Block {
            let reference = self.owner.block()?;
            // @NoPatch is not an access modifier in JavaScript.
            let base = world.resolve_block_mut(reference);
            return match name {
                "hasItems" => field(Field::Bool(&mut base.has_items)),
                "hasLiquids" => field(Field::Bool(&mut base.has_liquids)),
                "hasPower" => field(Field::Bool(&mut base.has_power)),
                "hasConsumers" => field(Field::Bool(&mut base.has_consumers)),
                "update" => field(Field::Bool(&mut base.update)),
                "size" => field(Field::I32(&mut base.size)),
                "itemFilter" => field(Field::BoolVec(&mut base.item_filter)),
                "liquidFilter" => field(Field::BoolVec(&mut base.liquid_filter)),
                _ => patch_blocks::with_field(world, reference, name, field),
            }
            .map_err(HostError::new);
        }
        if kind == ContentType::Team {
            return registry
                .with_team_entry_mut(id, |entry| entry.field(name).and_then(field))
                .ok_or_else(|| HostError::new(format!("Unknown team entry {id}")))?
                .map_err(HostError::new);
        }
        let object: &mut dyn PatchObject = match kind {
            ContentType::Item => {
                let item = world.resolve_item_mut(self.owner.resource()?);
                if name == "removed" {
                    return field(Field::Bool(&mut item.removed)).map_err(HostError::new);
                }
                item
            }
            ContentType::Liquid => {
                let liquid = world.resolve_liquid_mut(self.owner.resource()?);
                if name == "removed" {
                    return field(Field::Bool(&mut liquid.removed)).map_err(HostError::new);
                }
                liquid
            }
            ContentType::Status => &mut logic.units.status_effects[index],
            ContentType::Planet => &mut host.planets[index],
            ContentType::Weather => {
                let weather = logic.weather.resolve_definition_mut(self.owner.resource()?);
                if name == "removed" {
                    return field(Field::Bool(&mut weather.removed)).map_err(HostError::new);
                }
                weather
            }
            ContentType::Unit => logic
                .units
                .canonical_unit_type_mut(id)
                .map_err(HostError::new)?,
            ContentType::UnitCommand => &mut world.unit_commands[index],
            ContentType::UnitStance => &mut *world.unit_stances.all[index],
            ContentType::Bullet => &mut logic.combat.bullet_types[index],
            _ => {
                return Err(HostError::new(format!(
                    "No {kind} definition in this application scope"
                )));
            }
        };
        object.field(name).and_then(field).map_err(HostError::new)
    }
    fn read(
        &self,
        field: Field<'_>,
        effects: &EffectSystem,
        audio: Option<&Rc<crate::audio::ClientAudio>>,
    ) -> Result<Read, String> {
        use HostValue::{Array, Bool, Null, Number};
        Ok(Read::Value(match field {
            Field::I32(n) => Number((*n).into()),
            Field::Campaign(CampaignField::Generator(None, _)) => Null,
            Field::Campaign(CampaignField::Generator(Some(generator), loadout)) => {
                planet_generator(generator, loadout)?
            }
            Field::Campaign(CampaignField::GeneratorSeed(n)) => Number((*n).into()),
            Field::Campaign(CampaignField::GeneratorHeight(n)) => Number((*n).into()),
            Field::F32(n) => Number((*n).into()),
            Field::F32Cell(n) => Number(n.get().into()),
            Field::F64(n) => Number(*n),
            Field::Usize(n) => Number(*n as f64),
            Field::PackedInt(n) => Number((*n as i32).into()),
            Field::Bool(value) => Bool(*value),
            Field::Text(text) => HostValue::String(text.clone()),
            Field::OptionalText(text) => text.clone().map_or(Null, HostValue::String),
            Field::TextureRegion(region) => region.clone().map_or(Null, renderer::region_handle),
            Field::TextureRegions(regions) => region_array(regions),
            Field::TextureRegionRows(rows) => rows.as_ref().map_or(Null, |rows| {
                Array(rows.iter().map(region_array).collect())
            }),
            Field::SoundName(name) => super::audio::content_sound(audio, name)?,
            Field::SoundChoices(choices, Some(name)) if choices.is_empty() => {
                super::audio::content_sound(audio, name)?
            }
            Field::SoundChoices(choices, _) => {
                let key = format!("{}:{}", self.owner.key(), self.path.join("."));
                super::audio::content_choices(audio, &key, choices)?
            }
            Field::EffectName(name) => super::fx::named(effects, name)?,
            Field::OptionalEffectName(Some(name)) => super::fx::named(effects, name)?,
            Field::OptionalEffectName(None) => Null,
            Field::OptionalTeam(team) => team.map_or(Null, GameHost::team_value),
            Field::Block(block) => GameHost::block_value(block),
            Field::OptionalBlock(block) | Field::Floor(block) => {
                block.as_ref().map_or(Null, GameHost::block_value)
            }
            Field::Content(id, kind) => return Ok(Read::Content(kind, *id)),
            Field::MassDriverBoltRef(id) => GameHost::content(ContentType::Bullet, *id),
            Field::OptionalContent(Some(id), kind) => return Ok(Read::Content(kind, *id)),
            Field::OptionalContent(None, _) => Null,
            Field::OptionalColor(None)
            | Field::OptionalItemStack(None)
            | Field::OptionalLiquidStack(None)
            | Field::OptionalItemStacks(None)
            | Field::OptionalLiquidStacks(None)
            | Field::OptionalPattern(None)
            | Field::OptionalContentVec(None, _) => Null,
            Field::OptionalColor(Some(_)) | Field::Color(_) => self.object("arc.graphics.Color"),
            Field::Colors(colors) => self.array(colors.len(), "arc.graphics.Color"),
            Field::Rect(_) => self.object("arc.math.geom.Rect"),
            Field::Rects(rectangles) => self.array(rectangles.len(), "arc.math.geom.Rect"),
            Field::OutputSlot(_, fields) | Field::OutputMember(fields) => {
                return self.read(fields.0, effects, audio);
            }
            Field::ItemStack(_) | Field::OptionalItemStack(Some(_)) => {
                self.object("mindustry.type.ItemStack")
            }
            Field::LiquidStack(_) | Field::OptionalLiquidStack(Some(_)) => {
                self.object("mindustry.type.LiquidStack")
            }
            Field::ItemStacks(stacks) | Field::OptionalItemStacks(Some(stacks)) => {
                self.array(stacks.len(), "mindustry.type.ItemStack")
            }
            Field::LiquidStacks(stacks) | Field::OptionalLiquidStacks(Some(stacks)) => {
                self.array(stacks.len(), "mindustry.type.LiquidStack")
            }
            Field::RequiredItems(stacks) => self.array(stacks.len(), "mindustry.type.ItemStack"),
            Field::RequiredLiquids(stacks) => {
                self.array(stacks.len(), "mindustry.type.LiquidStack")
            }
            Field::RequiredItemField(stack, RequirementMember::Content) => {
                return Ok(Read::Content(ContentType::Item, stack.borrow().item));
            }
            Field::RequiredItemField(stack, RequirementMember::Amount) => {
                Number(stack.borrow().amount.into())
            }
            Field::RequiredLiquidField(stack, RequirementMember::Content) => {
                return Ok(Read::Content(ContentType::Liquid, stack.borrow().liquid));
            }
            Field::RequiredLiquidField(stack, RequirementMember::Amount) => {
                Number(stack.borrow().amount.into())
            }
            Field::F32Vec(values) => {
                Array(values.iter().map(|&value| Number(value.into())).collect())
            }
            Field::I32Vec(values) => {
                Array(values.iter().map(|&value| Number(value.into())).collect())
            }
            Field::PackedInts(values) => Array(
                values
                    .iter()
                    .map(|&value| Number((value as i32).into()))
                    .collect(),
            ),
            Field::BoolVec(values) => Array(values.iter().copied().map(Bool).collect()),
            Field::Pattern(_) | Field::OptionalPattern(Some(_)) => {
                self.object("mindustry.entities.pattern.ShootPattern")
            }
            Field::Patterns(patterns) => {
                self.array(patterns.len(), "mindustry.entities.pattern.ShootPattern")
            }
            Field::Weapons(_)
            | Field::Engines(_)
            | Field::Abilities(_)
            | Field::ContentVec(_, _)
            | Field::OptionalContentVec(Some(_), _)
            | Field::Blocks(_) => self.object("arc.struct.Seq"),
            _ => return Err(format!("No JavaScript binding for {}", self.path.join("."))),
        }))
    }
    pub(super) fn get(&self, host: &mut GameHost<'_>) -> Result<HostValue, HostError> {
        let audio = host.event_hub.audio.get().cloned();
        let value = self.with(host, |field, effects| {
            self.read(field, effects, audio.as_ref())
        })?;
        Ok(value.resolve(host))
    }
    pub(super) fn field(
        &self,
        host: &mut GameHost<'_>,
        object: &HostHandle,
        name: &str,
    ) -> Result<HostValue, HostError> {
        if object.class() == "arc.struct.Seq" && name == "size" {
            return self.with(host, |field, _| {
                Ok(HostValue::Number(sequence_len(&field)? as f64))
            });
        }
        self.child(name).get(host)
    }
    pub(super) fn set(&self, host: &mut GameHost<'_>, value: HostValue) -> Result<(), HostError> {
        self.assign(host, &[], value)
    }

    pub(super) fn set_region_slot(
        host: &mut GameHost<'_>,
        owner: &HostHandle,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let [HostValue::String(name), indices @ .., value] = args else {
            return Err(HostError::new("Expected a TextureRegion array field and index"));
        };
        Self::root(owner, name).assign(host, indices, value.clone())?;
        Ok(HostValue::Undefined)
    }

    fn assign(
        &self,
        host: &mut GameHost<'_>,
        indices: &[HostValue],
        value: HostValue,
    ) -> Result<(), HostError> {
        let value = host.resolve_color_arg(value)?;
        let audio = host.event_hub.audio.get().cloned();
        let registry = host.registry;
        let region = self.with(host, |mut field, effects| {
            for index in indices {
                let HostValue::Number(index) = index else {
                    return Err("Expected TextureRegion array index".into());
                };
                if !matches!(field, Field::TextureRegions(_) | Field::TextureRegionRows(_)) {
                    return Err("Expected TextureRegion array".into());
                }
                field = field.child(&index.to_string(), registry)?;
            }
            let region = matches!(
                field, Field::TextureRegion(_) | Field::TextureRegions(_) | Field::TextureRegionRows(_)
            );
            write_field(field, value, effects, audio.as_ref()).map_err(|e| e.to_string())?;
            Ok(region)
        })?;
        if region && matches!(self.owner.reference, Some(HostReference::Block(_))) {
            host.logic.world.cache_layers.invalidate();
        }
        Ok(())
    }
    pub(super) fn set_child(
        &self,
        host: &mut GameHost<'_>,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        self.child(name).set(host, value)
    }
    fn color(&self, host: &mut GameHost<'_>) -> Result<Color, HostError> {
        self.with(host, |field, _| match field {
            Field::Color(color) | Field::OptionalColor(Some(color)) => Ok(*color),
            _ => Err("Expected Color".into()),
        })
    }
    fn entry(&self, field: &Field<'_>, index: usize) -> Result<Read, String> {
        if index >= sequence_len(field)? {
            return Err(format!("Seq index {index} out of bounds"));
        }
        Ok(Read::Value(match field {
            Field::Weapons(_) => self.child(index).object("mindustry.type.Weapon"),
            Field::Engines(_) => self
                .child(index)
                .object("mindustry.type.UnitType.UnitEngine"),
            Field::Abilities(_) => self
                .child(index)
                .object("mindustry.entities.abilities.Ability"),
            Field::Blocks(blocks) => GameHost::block_value(&blocks[index]),
            Field::ContentVec(ids, kind) => return Ok(Read::Content(*kind, ids[index])),
            Field::OptionalContentVec(Some(ids), kind) => {
                return Ok(Read::Content(*kind, ids[index]));
            }
            _ => unreachable!(),
        }))
    }

    pub(super) fn call(
        &self,
        host: &mut GameHost<'_>,
        object: &HostHandle,
        method: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match object.class() {
            "arc.struct.Seq" => {
                let value = self.with(host, |field, _| {
                    let n = sequence_len(&field)?;
                    match method {
                        "get" => self.entry(
                            &field,
                            super::number_arg(args, 0).map_err(|e| e.to_string())? as i32 as usize,
                        ),
                        "peek" | "first" if n == 0 => Err("Array is empty.".into()),
                        "peek" => self.entry(&field, n - 1),
                        "first" => self.entry(&field, 0),
                        "isEmpty" => Ok(Read::Value(HostValue::Bool(n == 0))),
                        "any" => Ok(Read::Value(HostValue::Bool(n != 0))),
                        "toArray" => Ok(Read::Entries(
                            (0..n)
                                .map(|i| self.entry(&field, i))
                                .collect::<Result<_, _>>()?,
                        )),
                        _ => Err(format!("Unknown Seq method '{method}'")),
                    }
                })?;
                Ok(value.resolve(host))
            }
            "arc.graphics.Color" => {
                let HostValue::Object(color) = renderer::color_value(self.color(host)?) else {
                    unreachable!()
                };
                let result = host.graphics_call(&color, method, args)?;
                if matches!(&result, HostValue::Object(c) if c == &color) {
                    self.set(host, result)?;
                    Ok(HostValue::Object(object.clone()))
                } else {
                    Ok(result)
                }
            }
            "mindustry.type.ItemStack" => {
                let HostValue::Object(item) = self.child("item").get(host)? else {
                    return Err(HostError::new("Expected Item"));
                };
                let amount = number_value(self.child("amount").get(host)?)? as i32;
                match method {
                    "copy" => Ok(super::EventObject::stack(item.resource()?.clone(), amount)),
                    "toString" => Ok(HostValue::String(format!(
                        "{}: {}",
                        host.logic
                            .world
                            .resolve_item(item.resource()?)
                            .localized_name,
                        amount
                    ))),
                    _ => Err(HostError::new(format!(
                        "Unknown ItemStack method '{method}'"
                    ))),
                }
            }
            _ => Err(HostError::new(format!(
                "Unknown {} method '{method}'",
                object.class()
            ))),
        }
    }
}

fn sequence_len(field: &Field<'_>) -> Result<usize, String> {
    Ok(match field {
        Field::Weapons(values) => values.len(),
        Field::Engines(values) => values.len(),
        Field::Abilities(values) => values.len(),
        Field::Blocks(values) => values.len(),
        Field::ContentVec(values, _) => values.len(),
        Field::OptionalContentVec(Some(values), _) => values.len(),
        _ => return Err("Expected a content sequence".into()),
    })
}

fn content_id(value: HostValue, kind: ContentType) -> Result<ContentId, HostError> {
    if let HostValue::Object(handle) = value {
        let (actual, id) = GameHost::parse_content(&handle)?;
        if actual == kind {
            return Ok(id);
        }
    }
    Err(HostError::new(format!("Expected {kind}")))
}

fn texture_region(value: HostValue) -> Result<Option<crate::graphics::TextureRegion>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostHandle {
            reference: Some(HostReference::Drawing(renderer::DrawObject::Region(region))),
            ..
        }) => Ok(Some(region)),
        _ => Err(HostError::new("Expected TextureRegion or null")),
    }
}

fn texture_regions(value: HostValue) -> Result<crate::graphics::draw::TextureRegionArray, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Array(entries) => entries.into_iter().map(texture_region).collect::<Result<Vec<_>, _>>().map(Some),
        _ => Err(HostError::new("Expected TextureRegion[] or null")),
    }
}

fn write_field(
    field: Field<'_>,
    value: HostValue,
    effects: &EffectSystem,
    audio: Option<&Rc<crate::audio::ClientAudio>>,
) -> Result<(), HostError> {
    match field {
        Field::F32(n) => *n = number_value(value)? as f32,
        Field::F32Cell(n) => n.set(number_value(value)? as f32),
        Field::F64(n) => *n = number_value(value)?,
        Field::I32(n) => *n = number_value(value)? as i32,
        Field::Campaign(CampaignField::GeneratorSeed(mut n)) => *n = number_value(value)? as i32,
        Field::Campaign(CampaignField::GeneratorHeight(mut n)) => *n = number_value(value)? as f32,
        Field::Campaign(CampaignField::Generator(slot, loadout)) => {
            (*slot, *loadout) = match value {
                HostValue::Null => (None, None),
                HostValue::Object(HostHandle {
                    reference: Some(HostReference::PlanetGenerator(generator, schematic)),
                    ..
                }) => (Some(generator), schematic),
                _ => return Err(HostError::new("Expected a PlanetGenerator or null")),
            };
        }
        Field::PackedInt(n) => *n = number_value(value)? as i64 as u32,
        Field::Usize(n) => *n = number_value(value)? as usize,
        Field::Bool(b) => *b = bool_value(value)?,
        Field::Text(t) => *t = string_value(value)?,
        Field::OptionalText(t) => *t = renderer::nullable_string(value)?,
        Field::TextureRegion(region) => *region = texture_region(value)?,
        Field::TextureRegions(regions) => *regions = texture_regions(value)?,
        Field::TextureRegionRows(rows) => {
            *rows = match value {
                HostValue::Null => None,
                HostValue::Array(entries) => Some(entries.into_iter().map(texture_regions)
                    .collect::<Result<Vec<_>, _>>()?),
                _ => return Err(HostError::new("Expected TextureRegion[][] or null")),
            };
        }
        Field::SoundName(name) => *name = super::audio::content_name(audio, &value)?,
        Field::SoundChoices(choices, scalar) => {
            let name = super::audio::content_name(audio, &value)?;
            choices.clear();
            if let Some(sound) = scalar {
                *sound = name;
            } else {
                choices.push(name);
            }
        }
        Field::EffectName(name) => *name = super::fx::effect_name(effects, &value)?,
        Field::OptionalEffectName(name) => {
            *name = match value {
                HostValue::Null => None,
                _ => Some(super::fx::effect_name(effects, &value)?),
            };
        }
        Field::Color(color) => *color = renderer::color(&value)?,
        Field::OptionalColor(color) => {
            *color = match value {
                HostValue::Null => None,
                _ => Some(renderer::color(&value)?),
            }
        }
        Field::Block(block) => {
            let HostValue::Object(object) = value else {
                return Err(HostError::new("Expected Block"));
            };
            *block = object.block()?.clone();
        }
        Field::OptionalBlock(block) | Field::Floor(block) => {
            *block = match value {
                HostValue::Null => None,
                HostValue::Object(object) => Some(object.block()?.clone()),
                _ => return Err(HostError::new("Expected Block or null")),
            }
        }
        Field::Content(id, kind) => *id = content_id(value, kind)?,
        Field::MassDriverBoltRef(id) => *id = content_id(value, ContentType::Bullet)?,
        Field::OptionalContent(id, kind) => {
            *id = match value {
                HostValue::Null => None,
                _ => Some(content_id(value, kind)?),
            }
        }
        Field::OptionalTeam(team) => {
            *team = match value {
                HostValue::Null => None,
                _ => Some(GameHost::team(value)?),
            }
        }
        Field::OutputMember(fields) => {
            write_field(fields.0, value.clone(), effects, audio)?;
            write_field(fields.1, value, effects, audio)?;
        }
        Field::RequiredItemField(stack, RequirementMember::Content) => {
            stack.borrow_mut().item = content_id(value, ContentType::Item)?
        }
        Field::RequiredItemField(stack, RequirementMember::Amount) => {
            stack.borrow_mut().amount = number_value(value)? as i32
        }
        Field::RequiredLiquidField(stack, RequirementMember::Content) => {
            stack.borrow_mut().liquid = content_id(value, ContentType::Liquid)?
        }
        Field::RequiredLiquidField(stack, RequirementMember::Amount) => {
            stack.borrow_mut().amount = number_value(value)? as f32
        }
        _ => return Err(HostError::new("This content field cannot be assigned")),
    }
    Ok(())
}

impl GameHost<'_> {
    pub(super) fn resolve_color_arg(&mut self, value: HostValue) -> Result<HostValue, HostError> {
        if let HostValue::Object(object) = &value
            && object.class() == "arc.graphics.Color"
            && let Some(HostReference::Member(member)) = &object.reference
        {
            return Ok(renderer::color_value(member.color(self)?));
        }
        Ok(value)
    }
    pub(super) fn graphics_call(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if args.iter().any(|arg| {
            matches!(
                arg,
                HostValue::Object(HostHandle {
                    reference: Some(HostReference::Member(_)),
                    ..
                })
            )
        }) {
            let args = args
                .iter()
                .cloned()
                .map(|value| self.resolve_color_arg(value))
                .collect::<Result<Vec<_>, _>>()?;
            self.graphics_method(object, name, &args)
        } else {
            self.graphics_method(object, name, args)
        }
    }
}
