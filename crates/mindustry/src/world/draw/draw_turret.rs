// Source: core/src/mindustry/world/draw/DrawTurret.java
use super::{sprite, white, DrawBehavior, DrawContext, PlanContext};
use crate::{
    arc::math::Rand,
    core::World,
    ctype::{ContentKey, ContentType, ContentValue, ModOrigin},
    entities::part::{DrawPart, PartParams},
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        light_renderer::{LightRenderer, Lighting},
    },
    world::{
        blocks::defense::turrets::{TurretBuild, TurretDefinition},
        Block, Building,
    },
    ContentId,
};
use std::collections::HashMap;
#[derive(Clone, Debug)]
pub struct DrawTurret {
    pub parts: Vec<DrawPart>,
    pub ammo_parts: HashMap<ContentValue, Vec<DrawPart>>,
    pub base_prefix: String,
    pub liquid_draw: Option<ContentId>,
    pub turret_layer: f32,
    pub shadow_layer: f32,
    pub heat_layer: f32,
}
impl Default for DrawTurret {
    fn default() -> Self {
        Self {
            parts: Vec::new(),
            ammo_parts: HashMap::new(),
            base_prefix: String::new(),
            liquid_draw: None,
            turret_layer: Layer::TURRET,
            shadow_layer: Layer::TURRET - 0.5,
            heat_layer: Layer::TURRET_HEAT,
        }
    }
}
impl DrawTurret {
    pub fn new(base_prefix: impl Into<String>) -> Self {
        Self {
            base_prefix: base_prefix.into(),
            ..Self::default()
        }
    }
    fn preview(&self, b: &Block, r: &dyn RegionSource) -> TextureRegion {
        let name = format!("{}-preview", b.name);
        if r.has_region(&name) {
            r.region(&name)
        } else {
            r.region(&b.name)
        }
    }
    fn base(&self, b: &Block, r: &dyn RegionSource) -> TextureRegion {
        let name = format!("{}-base", b.name);
        if r.has_region(&name) {
            return r.region(&name);
        }
        if let Some(ModOrigin::Mod { name, .. }) = &b.minfo.origin {
            let name = format!("{name}-{}block-{}", self.base_prefix, b.size);
            if r.has_region(&name) {
                return r.region(&name);
            }
        }
        r.region(&format!("{}block-{}", self.base_prefix, b.size))
    }
    fn ammo_key(
        config: &TurretDefinition,
        state: &TurretBuild,
        b: &Building,
    ) -> Option<ContentValue> {
        match config {
            TurretDefinition::Item(_) => state.ammo.last().map(|entry| ContentValue::Other(ContentKey {
                content_type: ContentType::Item,
                id: entry.item,
            })),
            TurretDefinition::Liquid(_) | TurretDefinition::ContinuousLiquid(_) => b
                .liquids
                .as_ref()
                .filter(|module| module.current_amount() > 0.0)
                .map(|module| ContentValue::Other(ContentKey {
                    content_type: ContentType::Liquid,
                    id: module.current(),
                })),
            TurretDefinition::PayloadAmmo(config) => {
                let crate::world::blocks::defense::turrets::TurretSpecialState::PayloadAmmo(state) =
                    &state.special
                else {
                    unreachable!("payload ammo turret owns its ammo sequence")
                };
                state.current_ammo(config).map(|content| match content {
                    crate::world::blocks::payloads::PayloadContent::Block(reference) => ContentValue::Block(reference),
                    crate::world::blocks::payloads::PayloadContent::Unit(id) => ContentValue::Other(ContentKey { content_type: ContentType::Unit, id }),
                    crate::world::blocks::payloads::PayloadContent::Other(key) => ContentValue::Other(key),
                })
            }
            _ => None,
        }
    }
    fn params(config: &TurretDefinition, state: &TurretBuild, b: &Building) -> PartParams {
        let progress = state.progress(config);
        let mut params = PartParams::default();
        params.set(
            state.shoot_warmup,
            1.0 - progress,
            1.0 - progress,
            state.heat,
            state.cur_recoil,
            state.charge,
            b.x + state.recoil_offset.x,
            b.y + state.recoil_offset.y,
            state.rotation,
        );
        params
    }
    pub fn draw_turret(
        &self,
        config: &TurretDefinition,
        state: &TurretBuild,
        b: &Building,
        world: &World,
        r: &dyn RegionSource,
        d: &mut DrawList,
    ) {
        let block = world.resolve_block(&b.block);
        let (x, y) = (b.x + state.recoil_offset.x, b.y + state.recoil_offset.y);
        let rotation = state.rotation - 90.0;
        sprite(d, &self.base(block, r), b.x, b.y, 0.0);
        d.color = white();
        d.z = self.shadow_layer;
        Drawf::shadow_region(
            d,
            &self.preview(block, r),
            x - config.elevation,
            y - config.elevation,
            rotation,
        );
        d.z = self.turret_layer;
        if r.has_region(&block.name) {
            sprite(d, &r.region(&block.name), x, y, rotation);
        }
        let liquid = format!("{}-liquid", block.name);
        if r.has_region(&liquid) {
            let module = b.liquids.as_ref().unwrap();
            let id = self.liquid_draw.unwrap_or_else(|| module.current());
            let mut color = world.liquids[id as usize].color;
            color.a = 1.0;
            Drawf::liquid(
                d,
                &r.region(&liquid),
                x,
                y,
                module.get(id) / block.liquid_capacity,
                color,
                rotation,
            );
        }
        let top = format!("{}-top", block.name);
        if r.has_region(&top) {
            sprite(d, &r.region(&top), x, y, rotation);
        }
        let heat = format!("{}-heat", block.name);
        if state.heat > 0.00001 && r.has_region(&heat) {
            let mut color = config.heat_color;
            color.a = state.heat;
            Drawf::additive(
                d,
                &r.region(&heat),
                color,
                1.0,
                x,
                y,
                rotation,
                self.heat_layer,
            );
        }
        if !self.parts.is_empty() {
            let outline = format!("{}-outline", block.name);
            if r.has_region(&outline) {
                d.z = self.turret_layer - 0.01;
                sprite(d, &r.region(&outline), x, y, rotation);
                d.z = self.turret_layer;
            }
            let mut params = Self::params(config, state, b);
            for part in &self.parts {
                params.recoil = if part.recoil_index >= 0 {
                    state
                        .cur_recoils
                        .as_ref()
                        .map_or(state.cur_recoil, |values| {
                            values[part.recoil_index as usize]
                        })
                } else {
                    state.cur_recoil
                };
                part.draw(&params, r, d, world.time);
            }
        }
        if let Some(parts) =
            Self::ammo_key(config, state, b).and_then(|key| self.ammo_parts.get(&key))
        {
            let mut params = Self::params(config, state, b);
            for part in parts {
                params.recoil = if part.recoil_index >= 0 {
                    state
                        .cur_recoils
                        .as_ref()
                        .map_or(state.cur_recoil, |values| {
                            values[part.recoil_index as usize]
                        })
                } else {
                    state.cur_recoil
                };
                part.draw(&params, r, d, world.time);
            }
        }
    }
    pub fn draw_turret_light(
        &self,
        config: &TurretDefinition,
        state: &TurretBuild,
        b: &Building,
        world: &World,
        r: &dyn RegionSource,
        l: &mut LightRenderer,
        s: &Lighting,
    ) {
        let mut params = Self::params(config, state, b);
        let ammunition = Self::ammo_key(config, state, b).and_then(|key| self.ammo_parts.get(&key));
        for part in self.parts.iter().chain(ammunition.into_iter().flatten()) {
            params.recoil = if part.recoil_index >= 0 {
                state
                    .cur_recoils
                    .as_ref()
                    .map_or(state.cur_recoil, |values| {
                        values[part.recoil_index as usize]
                    })
            } else {
                state.cur_recoil
            };
            part.draw_light(&params, r, l, s, world.time);
        }
    }
}
impl DrawBehavior for DrawTurret {
    fn spawn_effects(
        &self,
        c: &DrawContext<'_>,
        effects: &mut crate::entities::part::PartEffectContext<'_>,
    ) {
        let definition = &c.world.defense.turrets.blocks[&c.building.block.object_id()];
        let config = definition.borrow();
        let state = &c.world.defense.turrets.states[&c.building.id];
        let mut params = Self::params(&config, state, c.building);
        let ammunition =
            Self::ammo_key(&config, state, c.building).and_then(|key| self.ammo_parts.get(&key));
        for part in self.parts.iter().chain(ammunition.into_iter().flatten()) {
            params.recoil = if part.recoil_index >= 0 {
                state
                    .cur_recoils
                    .as_ref()
                    .map_or(state.cur_recoil, |values| {
                        values[part.recoil_index as usize]
                    })
            } else {
                state.cur_recoil
            };
            part.spawn_effects(&params, effects);
        }
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let definition = &c.world.defense.turrets.blocks[&c.building.block.object_id()];
        let config = definition.borrow();
        let state = &c.world.defense.turrets.states[&c.building.id];
        self.draw_turret(&config, state, c.building, c.world, r, d);
    }
    fn draw_light(
        &self,
        c: &DrawContext<'_>,
        r: &dyn RegionSource,
        l: &mut LightRenderer,
        s: &Lighting,
    ) {
        let definition = &c.world.defense.turrets.blocks[&c.building.block.object_id()];
        let config = definition.borrow();
        let state = &c.world.defense.turrets.states[&c.building.id];
        self.draw_turret_light(&config, state, c.building, c.world, r, l, s);
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        sprite(d, &self.base(c.block, r), c.x, c.y, 0.0);
        let rotation = if c.block.rotate {
            c.rotation as f32 * 90.0 - 90.0
        } else {
            0.0
        };
        sprite(d, &self.preview(c.block, r), c.x, c.y, rotation);
        let top = format!("{}-top", c.block.name);
        if r.has_region(&top) {
            sprite(d, &r.region(&top), c.x, c.y, rotation);
        }
    }
    fn load(&mut self, b: &mut Block, _: &dyn RegionSource) {
        for part in self
            .parts
            .iter_mut()
            .chain(self.ammo_parts.values_mut().flatten())
        {
            part.turret_shading = true;
            part.load(&b.name);
        }
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource) -> Vec<TextureRegion> {
        let mut icons = vec![self.base(b, r), self.preview(b, r)];
        let top = format!("{}-top", b.name);
        if r.has_region(&top) {
            icons.push(r.region(&top));
        }
        icons
    }
    fn outline_regions(&self, b: &Block, r: &dyn RegionSource) -> Vec<TextureRegion> {
        let mut output = self
            .parts
            .iter()
            .chain(self.ammo_parts.values().flatten())
            .flat_map(|part| part.get_outlines(r))
            .collect::<Vec<_>>();
        let icons = self.icons(b, r);
        if r.has_region(&b.name)
            && !(b.outlined_icon > 0
                && (b.outlined_icon as usize) < icons.len()
                && icons[b.outlined_icon as usize].name == b.name)
        {
            output.push(r.region(&b.name));
        }
        output
    }
}
