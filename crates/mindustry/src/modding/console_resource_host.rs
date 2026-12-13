// Sources: type/Item.java, type/Liquid.java, type/StatusEffect.java, ctype/UnlockableContent.java,
// ctype/Content.java, Arc Color.java and TextureRegion.java.
use super::{
    console_content_host::{unlockable_fields, unlockable_methods},
    console_host::{CanonicalRuntime, HostObject, error, missing, object},
    script_host::{HostError, HostValue},
};
use crate::{
    arc::graphics::Color,
    content::Planets,
    ctype::{ContentRef, ContentType, ContentValue, UnlockableContent},
    graphics::draw::TextureRegion,
    world::meta::Attribute,
};

pub(super) const ITEM_FIELDS: &[&str] = unlockable_fields!(
    "hidden", "color", "explosiveness", "flammability", "radioactivity", "charge", "hardness",
    "cost", "healthScaling", "lowPriority", "frames", "transitionFrames", "frameTime", "buildable",
);
pub(super) const LIQUID_FIELDS: &[&str] = unlockable_fields!(
    "hidden", "color", "gas", "gasColor", "lightColor", "flammability", "temperature",
    "heatCapacity", "viscosity", "explosiveness", "blockReactive", "coolant", "moveThroughBlocks",
    "incinerable", "effect", "particleSpacing", "boilPoint", "capPuddles",
);
pub(super) const LIQUID_METHODS: &[&str] = unlockable_methods!(
    "willBoil", "canExtinguish", "getAnimationFrame", "barColor",
);

fn num(value: impl Into<f64>) -> HostValue { HostValue::Number(value.into()) }
fn text(value: &Option<String>) -> HostValue {
    value.as_ref().map_or(HostValue::Null, |s| HostValue::String(s.clone()))
}

// Colors resolve through the original owner. TextureRegion clones retain the
// atlas identity and native texture allocation even if a later load replaces the icon.
#[derive(Clone, Debug)]
pub enum ResourcePart {
    TeamColor(crate::TeamId),
    TeamPalette(crate::TeamId, usize),
    ItemColor(ContentRef),
    StatusColor(ContentRef),
    StatusApplyColor(ContentRef),
    BlockMapColor(ContentRef),
    BlockOutlineColor(ContentRef),
    BlockLightColor(ContentRef),
    LiquidColor(ContentRef),
    GasColor(ContentRef),
    LightColor(ContentRef),
    BarColor(ContentRef),
    Icon(TextureRegion),
}

impl ResourcePart {
    fn wrap(self) -> HostValue { object(HostObject::ResourcePart(self)) }

    pub(super) fn identity_key(&self) -> String {
        match self {
            Self::TeamColor(id) => format!("teamColor:{id}"),
            Self::TeamPalette(id, index) => format!("teamPalette:{id}:{index}"),
            Self::ItemColor(r) | Self::LiquidColor(r) | Self::StatusColor(r) => format!("color:{}", r.object_id()),
            Self::StatusApplyColor(r) => format!("statusApplyColor:{}", r.object_id()),
            Self::BlockMapColor(r) => format!("blockMapColor:{}", r.object_id()),
            Self::BlockOutlineColor(r) => format!("blockOutlineColor:{}", r.object_id()),
            Self::BlockLightColor(r) => format!("blockLightColor:{}", r.object_id()),
            Self::GasColor(r) => format!("gasColor:{}", r.object_id()),
            Self::LightColor(r) => format!("lightColor:{}", r.object_id()),
            Self::BarColor(r) => format!("barColor:{}", r.object_id()),
            // uiIcon and fullIcon may point at the same atlas allocation.
            Self::Icon(region) => format!("region:{:?}", region.identity),
        }
    }

    pub(super) fn class_name(&self) -> &'static str {
        match self {
            Self::Icon(_) => "arc.graphics.g2d.TextureAtlas.AtlasRegion",
            _ => "arc.graphics.Color",
        }
    }

    pub(super) fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::Icon(_) => &["name", "width", "height"],
            _ => &["r", "g", "b", "a"],
        }
    }

    pub(super) fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::Icon(_) => &["ratio", "scl"],
            _ => &["rgba", "rgba8888", "abgr", "argb8888", "rgb888", "rgb565", "rgba4444",
                   "toFloatBits", "toDoubleBits", "sum", "hue", "saturation", "value"],
        }
    }

    fn color(&self, runtime: &CanonicalRuntime<'_>) -> Color {
        let world = &runtime.logic.world;
        match self {
            Self::TeamColor(id) => crate::game::Team::get(i32::from(*id)).color,
            Self::TeamPalette(id, index) => crate::game::Team::get(i32::from(*id)).palette[*index],
            Self::ItemColor(r) => world.items.resolve(r).color,
            Self::StatusColor(r) => runtime.logic.units.status_effects.resolve(r).color,
            Self::StatusApplyColor(r) => runtime.logic.units.status_effects.resolve(r).apply_color,
            Self::BlockMapColor(r) => world.resolve_block(r).map_color,
            Self::BlockOutlineColor(r) => world.resolve_block(r).outline_color,
            Self::BlockLightColor(r) => world.resolve_block(r).light_color,
            Self::LiquidColor(r) => world.liquids.resolve(r).color,
            Self::GasColor(r) => world.liquids.resolve(r).gas_color,
            Self::LightColor(r) => world.liquids.resolve(r).light_color,
            Self::BarColor(r) => world.liquids.resolve(r).bar_color(),
            Self::Icon(_) => unreachable!(),
        }
    }

    pub(super) fn get(&self, runtime: &CanonicalRuntime<'_>, name: &str) -> Result<HostValue, HostError> {
        if let Self::Icon(region) = self {
            return Ok(match name {
                "name" => HostValue::String(region.name.clone()),
                "width" => num(region.width),
                "height" => num(region.height),
                _ => return Err(error(format!("AtlasRegion has no bound member '{name}'"))),
            });
        }
        let color = self.color(runtime);
        Ok(match name {
            "r" => num(color.r),
            "g" => num(color.g),
            "b" => num(color.b),
            "a" => num(color.a),
            _ => return Err(error(format!("Color has no bound member '{name}'"))),
        })
    }

    pub(super) fn call(
        &self, runtime: &CanonicalRuntime<'_>, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if !args.is_empty() {
            return Err(error(format!("{}.{} expects no arguments", self.class_name(), name)));
        }
        if let Self::Icon(region) = self {
            return Ok(match name {
                "ratio" => num(region.width / region.height),
                "scl" => num(region.scale),
                _ => return Err(error(format!("AtlasRegion has no bound method '{name}'"))),
            });
        }
        let color = self.color(runtime);
        Ok(match name {
            "rgba" | "rgba8888" => num(color.rgba() as i32),
            "abgr" => num(color.abgr() as i32),
            "argb8888" => num(color.argb8888() as i32),
            "rgb888" => num(color.rgb888()),
            "rgb565" => num(color.rgb565()),
            "rgba4444" => num(color.rgba4444()),
            "toFloatBits" => num(color.to_float_bits()),
            "toDoubleBits" => num(color.to_double_bits()),
            "sum" => num(color.sum()),
            "hue" => num(color.hue()),
            "saturation" => num(color.saturation()),
            "value" => num(color.value()),
            _ => return Err(error(format!("Color has no bound method '{name}'"))),
        })
    }

    pub(super) fn display_string(&self, runtime: &CanonicalRuntime<'_>) -> String {
        match self {
            Self::Icon(region) => region.name.clone(),
            _ => self.color(runtime).to_string(),
        }
    }
}

impl CanonicalRuntime<'_> {
    pub(super) fn resource_field(
        &self, value: &ContentValue, content: &UnlockableContent, name: &str,
    ) -> Result<HostValue, HostError> {
        use HostValue::Bool;
        Ok(match name {
            "credit" => text(&content.credit),
            "inlineDescription" => Bool(content.inline_description),
            "hideDetails" => Bool(content.hide_details),
            "hideDatabase" => Bool(content.hide_database),
            "generateIcons" => Bool(content.generate_icons),
            "selectionSize" => num(content.selection_size),
            "fullOverride" => HostValue::String(content.full_override.clone()),
            "allDatabaseTabs" => Bool(content.all_database_tabs),
            "databaseCategory" => text(&content.database_category),
            "databaseTag" => text(&content.database_tag),
            "uiIcon" | "fullIcon" => {
                let icon = if name == "fullIcon" { &content.full_icon } else { &content.ui_icon };
                icon.as_ref().map_or(HostValue::Null, |region| ResourcePart::Icon(region.clone()).wrap())
            }
            _ => match value {
                ContentValue::Block(r) => return self.block_field(r, name),
                ContentValue::Status(r) => {
                    let effect = self.logic.units.status_effects.resolve(r);
                    match name {
                        "damageMultiplier" => num(effect.damage_multiplier),
                        "healthMultiplier" => num(effect.health_multiplier),
                        "speedMultiplier" => num(effect.speed_multiplier),
                        "reloadMultiplier" => num(effect.reload_multiplier),
                        "buildSpeedMultiplier" => num(effect.build_speed_multiplier),
                        "dragMultiplier" => num(effect.drag_multiplier),
                        "transitionDamage" => num(effect.transition_damage),
                        "disarm" => Bool(effect.disarm),
                        "damage" => num(effect.damage),
                        "intervalDamageTime" => num(effect.interval_damage_time),
                        "intervalDamage" => num(effect.interval_damage),
                        "intervalDamagePierce" => Bool(effect.interval_damage_pierce),
                        "effectChance" => num(effect.effect_chance),
                        "parentizeEffect" => Bool(effect.parentize_effect),
                        "permanent" => Bool(effect.permanent),
                        "reactive" => Bool(effect.reactive),
                        "dynamic" => Bool(effect.dynamic),
                        "show" => Bool(effect.show),
                        "color" => ResourcePart::StatusColor(r.clone()).wrap(),
                        "applyExtend" => Bool(effect.apply_extend),
                        "applyColor" => ResourcePart::StatusApplyColor(r.clone()).wrap(),
                        "parentizeApplyEffect" => Bool(effect.parentize_apply_effect),
                        "outline" => Bool(effect.outline),
                        _ => return Err(missing(&HostObject::Content(value.clone()), name)),
                    }
                }
                ContentValue::Item(r) => {
                    let item = self.logic.world.items.resolve(r);
                    match name {
                        "hidden" => Bool(item.hidden),
                        "color" => ResourcePart::ItemColor(r.clone()).wrap(),
                        "explosiveness" => num(item.explosiveness),
                        "flammability" => num(item.flammability),
                        "radioactivity" => num(item.radioactivity),
                        "charge" => num(item.charge),
                        "hardness" => num(item.hardness),
                        "cost" => num(item.cost),
                        "healthScaling" => num(item.health_scaling),
                        "lowPriority" => Bool(item.low_priority),
                        "frames" => num(item.frames),
                        "transitionFrames" => num(item.transition_frames),
                        "frameTime" => num(item.frame_time),
                        "buildable" => Bool(item.buildable),
                        _ => return Err(missing(&HostObject::Content(value.clone()), name)),
                    }
                }
                ContentValue::Liquid(r) => {
                    let liquid = self.logic.world.liquids.resolve(r);
                    match name {
                        "hidden" => Bool(liquid.hidden),
                        "color" => ResourcePart::LiquidColor(r.clone()).wrap(),
                        "gas" => Bool(liquid.gas),
                        // Liquid.init assigns gasColor = color for gases.
                        "gasColor" if liquid.gas => ResourcePart::LiquidColor(r.clone()).wrap(),
                        "gasColor" => ResourcePart::GasColor(r.clone()).wrap(),
                        "lightColor" => ResourcePart::LightColor(r.clone()).wrap(),
                        "flammability" => num(liquid.flammability),
                        "temperature" => num(liquid.temperature),
                        "heatCapacity" => num(liquid.heat_capacity),
                        "viscosity" => num(liquid.viscosity),
                        "explosiveness" => num(liquid.explosiveness),
                        "blockReactive" => Bool(liquid.block_reactive),
                        "coolant" => Bool(liquid.coolant),
                        "moveThroughBlocks" => Bool(liquid.move_through_blocks),
                        "incinerable" => Bool(liquid.incinerable),
                        "effect" => object(HostObject::Content(ContentValue::Status(liquid.effect.clone()))),
                        "particleSpacing" => num(liquid.particle_spacing),
                        "boilPoint" => num(liquid.boil_point),
                        "capPuddles" => Bool(liquid.cap_puddles),
                        _ => return Err(missing(&HostObject::Content(value.clone()), name)),
                    }
                }
                ContentValue::Other(key) if key.content_type == ContentType::Planet =>
                    return self.planet_field(&HostObject::Content(value.clone()), *key, name),
                _ => return Err(missing(&HostObject::Content(value.clone()), name)),
            },
        })
    }

    pub(super) fn resource_call(
        &self, value: &ContentValue, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::Bool;
        let content = self.content_receiver(value)?;
        Ok(match (name, args, value) {
            ("reactsWith", [HostValue::Object(HostObject::Content(ContentValue::Status(other)))], ContentValue::Status(r)) =>
                Bool(self.logic.units.status_effects.resolve(r).reacts_with(other)),
            ("isOnPlanet", [planet], _) => {
                let id = match planet {
                    HostValue::Null => None,
                    HostValue::Object(HostObject::Content(ContentValue::Other(key)))
                        if key.content_type == ContentType::Planet => Some(key.id),
                    _ => return Err(error("isOnPlanet expects Planet or null")),
                };
                Bool(match value {
                    ContentValue::Item(r) => self.logic.world.items.resolve(r).is_on_planet(id, Planets::SUN),
                    _ => content.is_on_planet(id, Planets::SUN),
                })
            }
            ("displayDescription", [], _) => text(&content.display_description(|mod_name| {
                self.services.bundle.format("mod.display", &[mod_name])
            })),
            ("getLogicId", [], _) => {
                let key = value.public_key();
                num(self.logic.world.processors.globals.lookup_logic_id(key.content_type as u8, key.id))
            }
            ("hasErrored", [], _) => Bool(content.has_errored()),
            ("isVanilla", [], _) => Bool(content.is_vanilla()),
            ("isModded", [], _) => Bool(content.is_modded()),
            ("isPatchContent", [], _) => Bool(content.is_patch_content()),
            (_, _, ContentValue::Other(key)) if key.content_type == ContentType::Planet =>
                return self.planet_call(*key, name, args),
            (_, _, ContentValue::Block(r)) => return self.block_call(r, name, args),
            (_, [], ContentValue::Liquid(r)) => {
                let liquid = self.logic.world.liquids.resolve(r);
                match name {
                    "willBoil" => Bool(liquid.will_boil(self.logic.state.env_attrs.get(Attribute::HEAT))),
                    "canExtinguish" => Bool(liquid.can_extinguish()),
                    "getAnimationFrame" => num(liquid.animation_frame(self.logic.world.time)),
                    "barColor" if liquid.bar_color.is_some() => ResourcePart::BarColor(r.clone()).wrap(),
                    "barColor" => ResourcePart::LiquidColor(r.clone()).wrap(),
                    _ => return Err(missing(&HostObject::Content(value.clone()), name)),
                }
            }
            _ => return Err(error(format!("No matching resource method {name} with {} arguments", args.len()))),
        })
    }
}
