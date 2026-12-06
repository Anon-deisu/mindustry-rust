// Source: core/src/mindustry/world/blocks/payloads/PayloadSource.java
use super::{PayloadBlock, PayloadBlockState, PayloadContent};
use crate::{
    ContentId,
    arc::math::Vec2,
    core::World,
    ctype::{ContentRef, ContentType, ModOrigin},
    entities::unit_world::UnitWorld,
    game::Rules,
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    type_::UnitType,
    world::{Block, Building, command_building::CommandPositionRef, draw::sprite, meta::VisibilityContext},
};
use std::{cell::RefCell, io::{self, Read, Write}};

#[derive(Clone, Debug)]
pub struct PayloadSource {
    pub payload: PayloadBlock,
}

/// The same content-visibility inputs used by Block.isVisible/environmentBuildable.
pub struct PayloadSourceSelection<'a> {
    pub rules: &'a Rules,
    pub visibility: Option<&'a VisibilityContext>,
    pub advanced_launch_pad_unlocked: bool,
    pub planet: Option<ContentId>,
    pub sun: ContentId,
}

impl PayloadSource {
    pub fn new(block: &mut Block) -> Self {
        let payload = PayloadBlock::new(block);
        block.size = 3;
        block.update = true;
        block.outputs_payload = true;
        block.has_power = false;
        block.rotate = true;
        block.configurable = true;
        block.selection_rows = 8;
        block.selection_columns = 8;
        block.clip_size = 120.0;
        block.no_update_disabled = true;
        block.clear_on_double_tap = true;
        block.region_rotated1 = 1;
        block.accepts_unit_payloads = false;
        block.commandable = true;
        Self { payload }
    }

    pub fn can_produce_block(&self, base: &Block, block: &Block, context: &PayloadSourceSelection<'_>) -> bool {
        !block.removed
            && block.is_visible(
                context.rules,
                context.visibility,
                context.advanced_launch_pad_unlocked,
            )
            && block.size < base.size
            && block.allowed_in_payloads
            && !context.rules.is_block_banned(&block.reference())
            && block.environment_buildable(context.planet, context.sun)
    }

    pub fn can_produce_unit(&self, unit: &UnitType, rules: &Rules) -> bool {
        !unit.removed
            && !unit.is_hidden()
            && !rules.is_unit_banned(&unit.unlockable.content.reference())
            && unit.supports_env(rules.env)
    }

    pub fn plan_configs(
        &self,
        base: &Block,
        world: &World,
        units: &UnitWorld,
        context: &PayloadSourceSelection<'_>,
    ) -> Vec<PayloadContent> {
        world
            .blocks
            .iter()
            .filter(|block| self.can_produce_block(base, block, context))
            .map(|block| PayloadContent::Block(block.reference()))
            .chain(
                units
                    .unit_types
                    .values()
                    .filter(|unit| self.can_produce_unit(unit, context.rules))
                    .map(|unit| PayloadContent::Unit(unit.unlockable.content.reference())),
            )
            .collect()
    }

    pub fn icons(&self, base: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
        vec![
            regions.region(&base.name),
            self.region(base, "-out", regions),
            self.region(base, "-top", regions),
        ]
    }

    fn region(&self, base: &Block, suffix: &str, regions: &impl RegionSource) -> TextureRegion {
        let mod_name = match &base.minfo.origin {
            Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
            _ => None,
        };
        self.payload.factory_region(base, suffix, mod_name, regions)
    }

    pub fn draw_plan(
        &self,
        base: &Block,
        x: f32,
        y: f32,
        rotation: i32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        sprite(draw, &regions.region(&base.name), x, y, 0.0);
        sprite(
            draw,
            &self.region(base, "-out", regions),
            x,
            y,
            rotation as f32 * 90.0,
        );
        sprite(draw, &self.region(base, "-top", regions), x, y, 0.0);
    }
}

#[derive(Default)]
pub struct PayloadSourceState {
    pub base: PayloadBlockState,
    pub unit: Option<ContentRef>,
    pub config_block: Option<ContentRef>,
    pub command_position: Option<CommandPositionRef>,
    pub scale: f32,
}

impl PayloadSourceState {
    pub const VERSION: u8 = 1;

    pub fn config(&self) -> Option<PayloadContent> {
        self.unit.clone().map(PayloadContent::Unit)
            .or_else(|| self.config_block.clone().map(PayloadContent::Block))
    }

    pub fn configure_block(
        &mut self,
        source: &PayloadSource,
        base: &Block,
        block: ContentRef,
        context: &PayloadSourceSelection<'_>,
        world: &mut World,
        units: &mut UnitWorld,
    ) {
        if source.can_produce_block(base, world.resolve_block(&block), context) && self.config_block.as_ref() != Some(&block)
        {
            self.config_block = Some(block);
            self.unit = None;
            self.discard_payload(world, units);
        }
    }

    pub fn configure_unit(
        &mut self,
        source: &PayloadSource,
        unit: ContentRef,
        rules: &Rules,
        world: &mut World,
        units: &mut UnitWorld,
    ) {
        if source.can_produce_unit(units.resolve_unit_type(&unit), rules) && self.unit.as_ref() != Some(&unit) {
            self.unit = Some(unit);
            self.config_block = None;
            self.discard_payload(world, units);
        }
    }

    pub fn clear(&mut self, world: &mut World, units: &mut UnitWorld) {
        self.config_block = None;
        self.unit = None;
        self.discard_payload(world, units);
    }

    fn discard_payload(&mut self, _world: &mut World, _units: &mut UnitWorld) {
        self.base.payload = None;
        self.scale = 0.0;
    }

    pub fn on_command(&mut self, position: &CommandPositionRef) {
        self.command_position = Some(position.clone());
    }
    pub fn accept_payload(&self) -> bool {
        false
    }

    pub fn draw(
        &mut self,
        source: &PayloadSource,
        base: &Block,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        renderer: &mut impl super::render::PayloadDraw,
    ) {
        if renderer.phase() == 0 {
            source.draw_plan(base, building.x, building.y, building.rotation, regions, draw);
            draw.scale = [self.scale, self.scale];
            renderer.resume_at(1);
            if super::render::draw_block_payload(building, &mut self.base, draw, renderer) {
                return;
            }
        }
        draw.reset();
    }

    /// PayloadBlock fields precede these subclass bytes.
    pub fn write_extra(&self, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&self.unit.as_ref().map_or(-1, ContentRef::id).to_be_bytes())?;
        output.write_all(&self.config_block.as_ref().map_or(-1, ContentRef::id).to_be_bytes())?;
        let position = self
            .command_position
            .as_ref()
            .map_or(Vec2::new(f32::NAN, f32::NAN), |position| *position.borrow());
        output.write_all(&position.x.to_be_bytes())?;
        output.write_all(&position.y.to_be_bytes())
    }

    pub fn read_extra(
        &mut self,
        input: &mut dyn Read,
        revision: u8,
        map_content: &mut dyn FnMut(ContentType, ContentId) -> Option<PayloadContent>,
    ) -> io::Result<()> {
        let mut content = [0; 2];
        input.read_exact(&mut content)?;
        let unit = i16::from_be_bytes(content);
        self.unit = if unit == -1 {
            None
        } else {
            map_content(ContentType::Unit, unit).map(|content| match content { PayloadContent::Unit(id) => id, _ => unreachable!("unit decoder returns its original content kind") })
        };
        input.read_exact(&mut content)?;
        let block = i16::from_be_bytes(content);
        self.config_block = if block == -1 {
            None
        } else {
            map_content(ContentType::Block, block).map(|content| match content { PayloadContent::Block(reference) => reference, _ => unreachable!("block decoder binds a canonical Block reference") })
        };
        if revision >= 1 {
            let mut number = [0; 4];
            input.read_exact(&mut number)?;
            let x = f32::from_be_bytes(number);
            input.read_exact(&mut number)?;
            let y = f32::from_be_bytes(number);
            self.command_position = if x.is_nan() || y.is_nan() {
                None
            } else {
                Some(CommandPositionRef::new(RefCell::new(Vec2::new(x, y))))
            };
        }
        Ok(())
    }
}
