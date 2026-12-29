// Source: core/src/mindustry/entities/comp/BuildingComp.java
use super::{
    Block, Tile,
    consumers::{ConsumerContext, ConsumptionInputs, ConsumptionPass, ConsumptionState},
    modules::{BlockModule, ItemModule, LiquidModule, PowerModule},
};
use crate::{ContentId, EntityId, TeamId, TilePosition, arc::math::Mathf, ctype::ContentRef};
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_BUILDING_OBJECT: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub struct Building {
    pub id: EntityId,
    pub object_id: u64,
    pub reference: super::building_ref::BuildingRef,
    pub tile: TilePosition,
    tile_reference: Option<super::TileRef>,
    /// The Block captured by Building.create; Tile remapping does not replace it.
    pub block: ContentRef,
    pub team: TeamId,
    pub x: f32,
    pub y: f32,
    pub health: f32,
    pub max_health: f32,
    pub dead: bool,
    /// EntityComp.added; independent of tile validity and updated by add/remove.
    pub added: bool,
    pub proximity: Vec<super::BuildingRef>,
    pub cdump: i32,
    pub rotation: i32,
    pub enabled: bool,
    pub last_disabler: Option<super::BuildingRef>,
    pub last_accessed: Option<String>,
    pub visual_liquid: f32,
    pub visible_flags: i64,
    pub was_visible: bool,
    pub power: Option<PowerModule>,
    pub items: Option<ItemModule>,
    pub liquids: Option<LiquidModule>,
    pub efficiency: f32,
    pub optional_efficiency: f32,
    pub potential_efficiency: f32,
    pub should_consume_power: bool,
    pub time_scale: f32,
    pub time_scale_duration: f32,
    pub heal_suppression_time: f32,
    pub suppress_color: crate::arc::graphics::Color,
    pub last_heal_time: f32,
    pub last_damage_time: f32,
    pub sleeping: bool,
    pub update_group: Option<crate::entities::entity_group::EntityIdGroup>,
    pub sleep_time: f32,
    pub dump_accum: f32,
    pub timers: Vec<f32>,
}
impl Building {
    /// BuildingComp.drawLight and drawLiquidLight. The visual amount belongs
    /// to this building and advances only in the visible light pass.
    pub(crate) fn draw_liquid_light(
        &mut self,
        block: &Block,
        liquids: &[crate::type_::Liquid],
        delta: f32,
        lights: &mut crate::graphics::light_renderer::LightRenderer,
        lighting: &crate::graphics::light_renderer::Lighting,
    ) {
        if !block.has_liquids || !block.draw_liquid_light {
            return;
        }
        let module = self.liquids.as_ref().unwrap();
        let id = block.light_liquid.unwrap_or_else(|| module.current());
        let color = liquids[id as usize].light_color;
        if color.a > 0.001 {
            let target = if module.get(id) >= 0.01 { 1.0 } else { 0.0 };
            self.visual_liquid =
                crate::arc::math::Mathf::lerp_delta(self.visual_liquid, target, 0.06, delta);
            if self.visual_liquid > 0.01 {
                lights.add(
                    lighting,
                    self.x,
                    self.y,
                    block.size as f32 * 30.0,
                    color,
                    color.a * self.visual_liquid,
                );
            }
        }
    }

    /// BuildingComp.canWithdraw; no source building subclass overrides this.
    pub fn can_withdraw(&self) -> bool {
        true
    }

    pub fn new(block: &Block, team: TeamId, content_counts: (usize, usize), graph_id: i32) -> Self {
        let health = block.health as f32;
        Self::with_modules(block, team, content_counts, graph_id, health, health, block.timers as usize)
    }

    /// CachedTile.changeBuild allocates the modules but skips Building.create.
    /// HealthComp and TimerComp therefore keep their generated field defaults.
    pub(super) fn cached(block: &Block, content_counts: (usize, usize), graph_id: i32) -> Self {
        Self::with_modules(block, crate::game::team::DERELICT, content_counts, graph_id, 0.0, 1.0, 6)
    }

    fn with_modules(
        block: &Block,
        team: TeamId,
        content_counts: (usize, usize),
        graph_id: i32,
        health: f32,
        max_health: f32,
        timers: usize,
    ) -> Self {
        let object_id = NEXT_BUILDING_OBJECT.fetch_add(1, Ordering::Relaxed);
        Self {
            id: 0,
            object_id,
            reference: super::building_ref::BuildingRef::new(object_id, 0),
            tile: 0,
            tile_reference: None,
            block: block.reference(),
            team,
            x: 0.0,
            y: 0.0,
            health,
            max_health,
            dead: false,
            added: false,
            proximity: Vec::new(),
            cdump: 0,
            rotation: 0,
            enabled: true,
            last_disabler: None,
            last_accessed: None,
            visual_liquid: 0.0,
            visible_flags: 0,
            was_visible: false,
            power: block.has_power.then(|| PowerModule::new(graph_id)),
            items: block.has_items.then(|| ItemModule::new(content_counts.0)),
            liquids: block
                .has_liquids
                .then(|| LiquidModule::new(content_counts.1)),
            efficiency: 0.0,
            optional_efficiency: 0.0,
            potential_efficiency: 0.0,
            should_consume_power: false,
            time_scale: 1.0,
            time_scale_duration: 0.0,
            heal_suppression_time: -1.0,
            suppress_color: crate::graphics::Pal::SAP_BULLET,
            last_heal_time: -1200.0,
            last_damage_time: -300.0,
            sleeping: false,
            update_group: None,
            sleep_time: 0.0,
            dump_accum: 0.0,
            timers: vec![0.0; timers],
        }
    }
    pub fn object_ref(&self) -> super::building_ref::BuildingRef {
        self.reference.clone()
    }
    pub fn update_last_access(&mut self, player: &crate::entities::comp::player_comp::Player) {
        self.last_accessed = Some(player.colored_name());
    }
    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.reference.set_id(id);
    }
    pub fn set_tile(&mut self, tile: &Tile, block: &Block, rotation: i32) {
        self.bind_tile_ref(tile.object_ref());
        self.x = tile.drawx(block);
        self.y = tile.drawy(block);
        self.rotation = rotation;
        self.proximity.clear();
    }
    pub fn tile_ref(&self) -> &super::TileRef {
        self.tile_reference.as_ref().unwrap()
    }
    pub fn tile_ref_opt(&self) -> Option<&super::TileRef> {
        self.tile_reference.as_ref()
    }
    pub fn bind_tile_ref(&mut self, tile: super::TileRef) {
        self.tile = tile.pos();
        self.reference.bind_tile(&tile);
        self.tile_reference = Some(tile);
    }
    pub fn pos(&self) -> TilePosition {
        self.tile
    }
    pub fn tile_x(&self) -> i32 {
        (self.tile >> 16) as i16 as i32
    }
    pub fn tile_y(&self) -> i32 {
        self.tile as i16 as i32
    }
    pub fn delta(&self, delta: f32) -> f32 {
        delta * self.time_scale
    }
    pub fn edelta(&self, delta: f32) -> f32 {
        self.efficiency * self.delta(delta)
    }
    pub fn get_progress_increase(&self, base_time: f32, delta: f32) -> f32 {
        1.0 / base_time * self.edelta(delta)
    }
    pub fn should_consume(&self) -> bool {
        self.enabled
    }
    /// Base BuildingComp is non-solid; concrete building types override via runtime dispatch.
    pub fn check_solid(&self) -> bool {
        false
    }
    pub fn healthf(&self) -> f32 {
        self.health / self.max_health
    }
    pub fn damaged(&self) -> bool {
        self.health < self.max_health - 0.001
    }
    pub fn heal(&mut self, amount: f32) {
        self.health = Mathf::min(self.health + amount, self.max_health);
        // HealthComp.clampHealth explicitly assigns zero after the Java min.
        if self.health.is_nan() {
            self.health = 0.0;
        }
    }
    pub fn apply_boost(&mut self, intensity: f32, duration: f32, can_overdrive: bool) {
        if !can_overdrive {
            return;
        }
        if intensity >= self.time_scale - 0.001 {
            self.time_scale_duration = Mathf::max(self.time_scale_duration, duration);
        }
        self.time_scale = Mathf::max(self.time_scale, intensity);
    }
    pub fn apply_slowdown(&mut self, intensity: f32, duration: f32) {
        if intensity <= self.time_scale + 0.001 {
            self.time_scale_duration = Mathf::max(self.time_scale_duration, duration);
        }
        self.time_scale = Mathf::min(self.time_scale, intensity);
    }
    pub fn update_time_scale(&mut self, delta: f32) {
        self.time_scale_duration -= delta;
        if self.time_scale_duration <= 0.0 {
            self.time_scale = 1.0;
        }
    }
    pub fn apply_heal_suppression(&mut self, amount: f32, time: f32) {
        self.apply_heal_suppression_color(amount, time, crate::graphics::Pal::SAP_BULLET);
    }
    pub fn apply_heal_suppression_color(
        &mut self,
        amount: f32,
        time: f32,
        color: crate::arc::graphics::Color,
    ) {
        self.heal_suppression_time = self.heal_suppression_time.max(time + amount);
        self.suppress_color = color;
    }
    pub fn is_heal_suppressed(&self, suppressable: bool, time: f32) -> bool {
        suppressable && time <= self.heal_suppression_time
    }
    pub fn was_recently_healed(&self, duration: f32, time: f32) -> bool {
        self.last_heal_time + duration >= time
    }
    pub fn was_recently_damaged(&self, time: f32) -> bool {
        self.last_damage_time + 300.0 >= time
    }
    pub fn no_sleep(&mut self) {
        self.sleep_time = 0.0;
        if self.sleeping {
            // BuildingComp.noSleep calls generated add before clearing sleeping.
            if !self.added {
                if let Some(group) = &self.update_group {
                    group.add(self.id);
                }
                self.added = true;
            }
            self.sleeping = false;
        }
    }
    pub fn sleep(&mut self, delta: f32) {
        self.sleep_time += delta;
        if self.sleep_time >= 60.0 && !self.sleeping {
            // BuildingComp.sleep calls generated remove before setting sleeping.
            if self.added {
                if let Some(group) = &self.update_group {
                    group.remove(self.id);
                }
                self.added = false;
            }
            self.sleeping = true;
        }
    }
    pub fn timer(&mut self, index: usize, interval: f32, time: f32) -> bool {
        crate::entities::comp::timer_comp::timer(&mut self.timers, index, interval, time)
    }
    pub fn handle_item(&mut self, item: ContentId) {
        self.items.as_mut().unwrap().add(item, 1);
    }
    pub fn handle_stack(&mut self, item: ContentId, amount: i32) {
        self.no_sleep();
        self.items.as_mut().unwrap().add(item, amount);
    }
    pub fn remove_stack(&mut self, item: ContentId, amount: i32) -> i32 {
        let Some(items) = &self.items else {
            return 0;
        };
        let amount = amount.min(items.get(item));
        self.no_sleep();
        self.items.as_mut().unwrap().remove(item, amount);
        amount
    }
    pub fn accept_item(&self, block: &Block, item: ContentId) -> bool {
        block.consumes_item(item) && self.items.as_ref().unwrap().get(item) < block.item_capacity
    }
    pub fn accept_liquid(&self, block: &Block, liquid: ContentId) -> bool {
        block.has_liquids && block.consumes_liquid(liquid)
    }
    pub fn handle_liquid(&mut self, liquid: ContentId, amount: f32) {
        self.liquids.as_mut().unwrap().add(liquid, amount);
    }
    pub fn consume(&mut self, block: &Block, content: ConsumerContext<'_>) {
        self.consume_inputs(block, content, ConsumptionInputs::default());
    }
    pub fn consume_inputs(
        &mut self,
        block: &Block,
        content: ConsumerContext<'_>,
        inputs: ConsumptionInputs,
    ) {
        for consumer in &block.consumers {
            consumer.trigger_with_inputs(self, content, &inputs);
        }
    }
    pub fn can_consume(&self) -> bool {
        self.potential_efficiency > 0.0
    }
    pub fn status(
        &self,
        tick: f64,
        should_consume: bool,
        production_valid: bool,
    ) -> super::meta::BlockStatus {
        use super::meta::BlockStatus;
        if !self.enabled {
            return BlockStatus::LogicDisable;
        }
        if !should_consume {
            return BlockStatus::NoOutput;
        }
        if self.efficiency <= 0.0 || !production_valid {
            return BlockStatus::NoInput;
        }
        if (tick / 30.0) % 1.0 < self.efficiency as f64 {
            BlockStatus::Active
        } else {
            BlockStatus::NoInput
        }
    }
    /// Runs the local prefix of BuildingComp.updateConsumption. A returned
    /// pass must be finished by the owner before it evaluates updateTile.
    pub fn update_consumption(
        &mut self,
        block: &Block,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
    ) -> Option<Box<ConsumptionPass>> {
        self.update_consumption_internal(
            block,
            delta,
            state,
            content,
            ConsumptionInputs::default(),
            None::<fn(&Building) -> f32>,
            |building| {
                building.efficiency *= state.efficiency_scale;
                building.optional_efficiency *= state.efficiency_scale;
            },
        )
    }
    pub fn update_consumption_with_extra(
        &mut self,
        block: &Block,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        extra: impl FnOnce(&Building) -> f32,
    ) -> Option<Box<ConsumptionPass>> {
        self.update_consumption_internal(
            block,
            delta,
            state,
            content,
            ConsumptionInputs::default(),
            Some(extra),
            |building| {
                building.efficiency *= state.efficiency_scale;
                building.optional_efficiency *= state.efficiency_scale;
            },
        )
    }
    /// Dynamic owner requirements plus a block-specific production/ammo gate.
    pub fn update_consumption_inputs_with_extra(
        &mut self,
        block: &Block,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        inputs: ConsumptionInputs,
        extra: impl FnOnce(&Building) -> f32,
    ) -> Option<Box<ConsumptionPass>> {
        self.update_consumption_internal(
            block,
            delta,
            state,
            content,
            inputs,
            Some(extra),
            |building| {
                building.efficiency *= state.efficiency_scale;
                building.optional_efficiency *= state.efficiency_scale;
            },
        )
    }
    /// The original updateEfficiencyMultiplier virtual call, after consumer
    /// efficiencies are known and before the consumer update pass.
    pub fn update_consumption_with_multiplier(
        &mut self,
        block: &Block,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        multiplier: impl FnOnce(&mut Building),
    ) -> Option<Box<ConsumptionPass>> {
        self.update_consumption_internal(
            block,
            delta,
            state,
            content,
            ConsumptionInputs::default(),
            None::<fn(&Building) -> f32>,
            multiplier,
        )
    }
    /// Dynamic requirements borrow the original plan; the Block and its consumers stay canonical.
    pub fn update_consumption_inputs(
        &mut self,
        block: &Block,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        inputs: ConsumptionInputs,
        extra: Option<f32>,
    ) -> Option<Box<ConsumptionPass>> {
        self.update_consumption_inputs_with_multiplier(
            block,
            delta,
            state,
            content,
            inputs,
            extra,
            |building| {
                building.efficiency *= state.efficiency_scale;
                building.optional_efficiency *= state.efficiency_scale;
            },
        )
    }
    pub(crate) fn update_consumption_inputs_with_multiplier(
        &mut self,
        block: &Block,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        inputs: ConsumptionInputs,
        extra: Option<f32>,
        multiplier: impl FnOnce(&mut Building),
    ) -> Option<Box<ConsumptionPass>> {
        self.update_consumption_internal(
            block,
            delta,
            state,
            content,
            inputs,
            extra.map(|value| move |_: &Building| value),
            multiplier,
        )
    }
    fn update_consumption_internal(
        &mut self,
        block: &Block,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        inputs: ConsumptionInputs,
        extra: Option<impl FnOnce(&Building) -> f32>,
        multiplier: impl FnOnce(&mut Building),
    ) -> Option<Box<ConsumptionPass>> {
        if !self
            .prepare_consumption_internal(block, delta, state, content, &inputs, extra, multiplier)
        {
            return None;
        }
        ConsumptionPass::begin(self, &block.update_consumers, delta, content, inputs)
    }
    fn prepare_consumption_internal(
        &mut self,
        block: &Block,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        inputs: &ConsumptionInputs,
        extra: Option<impl FnOnce(&Building) -> f32>,
        multiplier: impl FnOnce(&mut Building),
    ) -> bool {
        if (!block.has_consumers && extra.is_none()) || state.cheating {
            self.potential_efficiency = if self.enabled && state.production_valid {
                1.0
            } else {
                0.0
            };
            self.efficiency = if state.should_consume {
                self.potential_efficiency
            } else {
                0.0
            };
            self.optional_efficiency = self.efficiency;
            self.should_consume_power = true;
            multiplier(self);
            return false;
        }
        if !self.enabled {
            self.potential_efficiency = 0.0;
            self.efficiency = 0.0;
            self.optional_efficiency = 0.0;
            self.should_consume_power = false;
            return false;
        }
        let update = state.should_consume && state.production_valid;
        self.efficiency = 1.0;
        self.optional_efficiency = 1.0;
        self.should_consume_power = true;
        let mut min_efficiency: f32 = 1.0;
        if let Some(extra) = extra {
            let result = extra(self);
            if result <= 0.0000001 {
                self.should_consume_power = false;
            }
            min_efficiency = crate::arc::math::Mathf::min(min_efficiency, result);
        }
        for consumer in &block.non_optional_consumers {
            let result = consumer.efficiency_with_inputs(self, delta, state, content, inputs);
            if block.cons_power.as_ref() != Some(consumer) && result <= 0.0000001 {
                self.should_consume_power = false;
            }
            min_efficiency = crate::arc::math::Mathf::min(min_efficiency, result);
        }
        for consumer in &block.optional_consumers {
            let result = consumer.efficiency_with_inputs(self, delta, state, content, inputs);
            self.optional_efficiency =
                crate::arc::math::Mathf::min(self.optional_efficiency, result);
        }
        self.efficiency = min_efficiency;
        self.optional_efficiency =
            crate::arc::math::Mathf::min(self.optional_efficiency, min_efficiency);
        self.potential_efficiency = self.efficiency;
        if !update {
            self.efficiency = 0.0;
            self.optional_efficiency = 0.0;
        }
        multiplier(self);
        update && self.efficiency > 0.0
    }
    fn module_bitmask(&self, valid_disabler: bool) -> u8 {
        u8::from(self.items.is_some())
            | (u8::from(self.power.is_some()) << 1)
            | (u8::from(self.liquids.is_some()) << 2)
            | 8
            | (u8::from(self.time_scale != 1.0) << 4)
            | (u8::from(valid_disabler) << 5)
    }
    pub fn write_base<'a, W: Write>(
        &self,
        out: &mut W,
        fog: bool,
        world: &crate::core::World,
        resolve: impl FnOnce(&super::BuildingRef) -> &'a Building,
    ) -> io::Result<()> {
        let visibility = fog && self.visible_flags != 0;
        let disabler = self.last_disabler.as_ref().map(resolve).filter(|building| {
            world.building_is_valid(building)
        });
        out.write_all(&self.health.to_be_bytes())?;
        out.write_all(&[
            self.rotation as u8 | 0x80,
            self.team,
            if visibility { 4 } else { 3 },
            u8::from(self.enabled),
            self.module_bitmask(disabler.is_some()),
        ])?;
        if let Some(module) = &self.items {
            module.write(out)?;
        }
        if let Some(module) = &self.power {
            module.write(out)?;
        }
        if let Some(module) = &self.liquids {
            module.write(out)?;
        }
        if self.time_scale != 1.0 {
            out.write_all(&self.time_scale.to_be_bytes())?;
            out.write_all(&self.time_scale_duration.to_be_bytes())?;
        }
        if let Some(disabler) = disabler {
            out.write_all(&disabler.pos().to_be_bytes())?;
        }
        out.write_all(&[
            (self.efficiency.clamp(0.0, 1.0) * 255.0) as u8,
            (self.optional_efficiency.clamp(0.0, 1.0) * 255.0) as u8,
        ])?;
        if visibility {
            out.write_all(&self.visible_flags.to_be_bytes())?;
        }
        Ok(())
    }
    pub fn read_base<R: Read>(
        &mut self,
        input: &mut R,
        block: &Block,
        tiles: &super::Tiles,
        counts: (usize, usize),
    ) -> io::Result<()> {
        self.read_base_mapped(input, block, tiles, counts, Some, Some)
    }
    pub fn read_base_mapped<R: Read>(
        &mut self,
        input: &mut R,
        block: &Block,
        tiles: &super::Tiles,
        counts: (usize, usize),
        mut item_map: impl FnMut(ContentId) -> Option<ContentId>,
        mut liquid_map: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> io::Result<()> {
        fn byte<R: Read>(input: &mut R) -> io::Result<u8> {
            let mut b = [0];
            input.read_exact(&mut b)?;
            Ok(b[0])
        }
        fn float<R: Read>(input: &mut R) -> io::Result<f32> {
            let mut b = [0; 4];
            input.read_exact(&mut b)?;
            Ok(f32::from_be_bytes(b))
        }
        self.health = float(input)?.min(block.health as f32);
        let rot = byte(input)?;
        self.team = byte(input)?;
        self.rotation = (rot & 0x7f) as i32;
        let mut bits = self.module_bitmask(self.last_disabler.is_some());
        let mut version = 0;
        let legacy = rot & 0x80 == 0;
        if !legacy {
            version = byte(input)?;
            if version >= 1 {
                self.enabled = byte(input)? == 1;
            }
            if version >= 2 {
                bits = byte(input)?;
            }
        }
        if bits & 1 != 0 {
            if let Some(module) = &mut self.items {
                module.read_mapped(input, legacy, &mut item_map)?;
            } else {
                ItemModule::new(counts.0).read_mapped(input, legacy, &mut item_map)?;
            }
        }
        if bits & 2 != 0 {
            if let Some(module) = &mut self.power {
                module.read(input, legacy)?;
            } else {
                PowerModule::new(0).read(input, legacy)?;
            }
        }
        if bits & 4 != 0 {
            if let Some(module) = &mut self.liquids {
                module.read_mapped(input, legacy, &mut liquid_map)?;
            } else {
                LiquidModule::new(counts.1).read_mapped(input, legacy, &mut liquid_map)?;
            }
        }
        if bits & 16 != 0 {
            self.time_scale = float(input)?;
            self.time_scale_duration = float(input)?;
        }
        if bits & 32 != 0 {
            let mut b = [0; 4];
            input.read_exact(&mut b)?;
            self.last_disabler = tiles.getp(i32::from_be_bytes(b)).and_then(|tile| tile.build.clone());
        }
        if version <= 2 {
            byte(input)?;
        }
        if version >= 3 {
            self.efficiency = byte(input)? as f32 / 255.0;
            self.potential_efficiency = self.efficiency;
            self.optional_efficiency = byte(input)? as f32 / 255.0;
        }
        if version == 4 {
            let mut b = [0; 8];
            input.read_exact(&mut b)?;
            self.visible_flags = i64::from_be_bytes(b);
        }
        Ok(())
    }
}
