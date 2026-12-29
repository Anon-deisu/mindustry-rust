// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
        settings::Settings,
        util::interval::Interval,
    },
    content::ContentRegistry,
    entities::{
        comp::launch_core_comp::{LaunchFlight, LaunchIcon},
        entity_pool::EntityHandle,
    },
    game::{GameState, SectorInfo, event_type::LaunchItemEvent},
    graphics::{BlockRenderer, DrawList, Drawf, Pal, draw::RegionSource},
    type_::{ItemSeq, ItemStack, Liquid, Planet, SectorId},
    world::{
        Block, Building, TILE_SIZE, blocks::liquid::liquid_block::draw_tiled_frames,
        consumers::ConsumerContext, meta::BlockFlag,
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct LaunchPad {
    pub launch_time: f32,
    pub launch_sound_pitch_rand: f32,
    pub launch_sound: String,
    pub light_color: Color,
    pub accept_multiple_items: bool,
    pub light_step: f32,
    pub light_steps: i32,
    pub liquid_pad: f32,
    pub draw_liquid: Option<ContentId>,
    pub bottom_color: Color,
}
impl Default for LaunchPad {
    fn default() -> Self {
        Self {
            launch_time: 1.0,
            launch_sound_pitch_rand: 0.1,
            launch_sound: "padLaunch".into(),
            light_color: Color::value_of("eab678").unwrap(),
            accept_multiple_items: false,
            light_step: 1.0,
            light_steps: 3,
            liquid_pad: 2.0,
            draw_liquid: None,
            bottom_color: Pal::DARKER_METAL,
        }
    }
}
impl LaunchPad {
    pub fn apply(&self, block: &mut Block) {
        block.has_items = true;
        block.solid = true;
        block.update = true;
        block.configurable = true;
        block.flags = vec![BlockFlag::LaunchPad];
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug, Default)]
pub struct LaunchPadBuild {
    pub launch_counter: f32,
}

/// Synchronous simulation hooks preserve updateTile's sound, entity-add,
/// effect and inventory ordering. The entity is added before the pad is cleared.
pub trait LaunchPadContext {
    fn launch_sound(&mut self, config: &LaunchPad, x: f32, y: f32);
    fn add_payload(&mut self, payload: LaunchPayload);
    fn launch_effect(&mut self, x: f32, y: f32);
    fn shake(&mut self, x: f32, y: f32, amount: f32, duration: f32);
}

/// Both pad types draw a metal base and LiquidBlock.drawTiledFrames before super.draw().
pub(super) fn draw_pad_liquid(
    block: &Block,
    building: &Building,
    bottom: Color,
    padding: f32,
    liquid: &Liquid,
    time: f32,
    regions: &(impl RegionSource + ?Sized),
    draw: &mut DrawList,
) {
    let half = block.size as f32 * TILE_SIZE / 2.0 - padding;
    draw.color = bottom;
    draw.rect(building.x - half, building.y - half, half * 2.0, half * 2.0);
    draw.color = Color::WHITE;
    let alpha = building.liquids.as_ref().unwrap().get(liquid.id) / block.liquid_capacity;
    draw_tiled_frames(
        block.size, building, [padding; 4], liquid, alpha, time, regions, draw,
    );
}

impl LaunchPadBuild {
    pub const VERSION: u8 = 1;
    pub fn should_consume(&self, config: &LaunchPad) -> bool {
        self.launch_counter < config.launch_time
    }
    pub fn progress(&self, config: &LaunchPad) -> f32 {
        Mathf::clamp(self.launch_counter / config.launch_time)
    }
    pub fn light_progress(&self, config: &LaunchPad, block: &Block, building: &Building) -> f32 {
        Mathf::min(
            building.items.as_ref().unwrap().total() as f32 / block.item_capacity as f32,
            self.launch_counter / config.launch_time,
        )
    }
    pub fn accept_item(
        &self,
        config: &LaunchPad,
        block: &Block,
        building: &Building,
        item: ContentId,
    ) -> bool {
        let items = building.items.as_ref().unwrap();
        items.total() < block.item_capacity
            && (config.accept_multiple_items || items.total() == 0 || items.first() == Some(item))
    }
    /// Uses the canonical Building's edelta and consumer trigger before copying cargo.
    pub fn update(
        &mut self,
        config: &LaunchPad,
        block: &Block,
        building: &mut Building,
        content: ConsumerContext<'_>,
        delta: f32,
        context: &mut impl LaunchPadContext,
    ) -> bool {
        self.launch_counter += building.edelta(delta);
        if !(self.launch_counter >= config.launch_time
            && building.items.as_ref().unwrap().total() >= block.item_capacity)
        {
            return false;
        }
        building.consume(block, content);
        context.launch_sound(config, building.x, building.y);
        let id = crate::entities::entity_group::next_id();
        let mut stacks = Vec::new();
        building
            .items
            .as_ref()
            .unwrap()
            .each(|item, amount| stacks.push(ItemStack::new(item, amount)));
        let payload = LaunchPayload {
            identity: EntityHandle::new(id),
            id,
            added: false,
            x: building.x,
            y: building.y,
            team: building.team,
            stacks,
            time: 0.0,
            lifetime: 120.0,
            smoke_interval: Interval::new(1),
        };
        context.add_payload(payload);
        context.launch_effect(building.x, building.y);
        building.items.as_mut().unwrap().clear();
        context.shake(building.x, building.y, 3.0, 3.0);
        self.launch_counter = 0.0;
        true
    }
    pub fn should_show_configure(state: &GameState) -> bool {
        state.is_campaign()
    }
    pub fn uses_arrow_cursor(state: &GameState, network_client: bool) -> bool {
        !state.is_campaign() || network_client
    }
    pub fn draw(
        &self,
        config: &LaunchPad,
        block: &Block,
        building: &Building,
        liquids: &[Liquid],
        time: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if block.has_liquids {
            if let Some(id) = config.draw_liquid {
                draw_pad_liquid(
                    block,
                    building,
                    config.bottom_color,
                    config.liquid_pad,
                    &liquids[id as usize],
                    time,
                    regions,
                    draw,
                );
            }
        }
        BlockRenderer::draw_building_default(building, block, regions, draw);
        let light_name = format!("{}-light", block.name);
        if regions.has_region(&light_name) {
            let region = regions.region(&light_name);
            let progress = self.light_progress(config, block, building);
            for (i, [dx, dy]) in [[1, 1], [-1, 1], [-1, -1], [1, -1]].into_iter().enumerate() {
                for j in 0..config.light_steps {
                    let alpha = Mathf::curve(
                        progress,
                        j as f32 / config.light_steps as f32,
                        (j + 1) as f32 / config.light_steps as f32,
                    );
                    let offset = -(j as f32 - 1.0) * config.light_step;
                    draw.color = Pal::METAL_GRAY_DARK;
                    draw.color.lerp(config.light_color, alpha);
                    draw.sprite(
                        &region.name,
                        building.x + dx as f32 * offset,
                        building.y + dy as f32 * offset,
                        region.width * region.scale,
                        region.height * region.scale,
                        i as f32 * 90.0,
                    );
                }
            }
            draw.reset();
        }
        Drawf::shadow(
            draw,
            building.x,
            building.y,
            block.size as f32 * TILE_SIZE,
            1.0,
        );
        let pod_name = format!("{}-pod", block.name);
        // The source @Load explicitly selects launchpod when the block has no pod atlas entry.
        let region = regions.region(if regions.has_region(&pod_name) {
            &pod_name
        } else {
            "launchpod"
        });
        draw.sprite(
            &region.name,
            building.x,
            building.y,
            region.width * region.scale,
            region.height * region.scale,
            0.0,
        );
        draw.reset();
    }
    pub fn configure_destination(
        state: &GameState,
        network_client: bool,
        planets: &mut [Planet],
        destination: SectorId,
        item_count: usize,
    ) {
        if !state.is_campaign() || network_client {
            return;
        }
        let source = state.rules.sector.unwrap();
        if destination.planet != source.planet {
            return;
        }
        let info = &mut planets[source.planet as usize].sectors[source.id as usize].info;
        let previous = info.destination.replace(destination);
        if let Some(previous) = previous {
            SectorInfo::refresh_sector_import_rates(previous, planets, state, item_count);
        }
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self.launch_counter.to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        if revision >= 1 {
            let mut bytes = [0; 4];
            input.read_exact(&mut bytes)?;
            self.launch_counter = f32::from_be_bytes(bytes);
        }
        Ok(())
    }
}

/// LaunchPayloadComp cargo is held by the timed entity, not by the source pad.
/// Removing a pad after launch therefore does not delete its in-flight export.
#[derive(Clone, Debug)]
pub struct LaunchPayload {
    pub identity: EntityHandle,
    pub id: EntityId,
    pub added: bool,
    pub x: f32,
    pub y: f32,
    pub team: TeamId,
    pub stacks: Vec<ItemStack>,
    pub time: f32,
    pub lifetime: f32,
    pub smoke_interval: Interval,
}
impl LaunchPayload {
    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.identity.set_id(id);
    }
    pub fn reference(&self) -> EntityHandle {
        self.identity.clone()
    }
    pub fn fin(&self) -> f32 {
        self.time / self.lifetime
    }
    fn flight(&self) -> LaunchFlight {
        LaunchFlight {
            id: self.id,
            x: self.x,
            y: self.y,
            fin: self.fin(),
        }
    }
    pub fn cx(&self) -> f32 {
        self.flight().cx()
    }
    pub fn cy(&self) -> f32 {
        self.flight().cy()
    }
    /// Smoke callbacks execute at the entity's pre-TimedComp progress. Returns
    /// true exactly when TimedComp requests removal; remove performs the export.
    pub fn update(
        &mut self,
        delta: f32,
        time: f32,
        rng: &mut Rand,
        mut smoke: impl FnMut(f32, f32, f32),
    ) -> bool {
        let fin = self.fin();
        if self.smoke_interval.get_first(4.0 - fin * 2.0, time) {
            smoke(
                self.cx() + rng.random(-3.0, 3.0),
                self.cy() + rng.random(-3.0, 3.0),
                fin,
            );
        }
        let mut timed = crate::entities::comp::timed_comp::TimedComp {
            time: self.time,
            lifetime: self.lifetime,
        };
        let remove = timed.update(delta);
        self.time = timed.time;
        remove
    }
    pub fn remove(
        &self,
        state: &GameState,
        network_client: bool,
        planets: &mut [Planet],
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &crate::world::BlockStore,
        mut fire: impl FnMut(LaunchItemEvent),
    ) -> io::Result<()> {
        if !state.is_campaign() || network_client {
            return Ok(());
        }
        let source = state.rules.sector.unwrap();
        let destination = planets[source.planet as usize].sectors[source.id as usize]
            .info
            .destination;
        if self.team != state.rules.default_team
            || destination.is_none()
            || destination == Some(source)
        {
            return Ok(());
        }
        let destination = destination.unwrap();
        let mut cargo = ItemSeq::new(registry.names(crate::ctype::ContentType::Item).len());
        for &stack in &self.stacks {
            cargo.add_stack(stack);
            planets[source.planet as usize].sectors[source.id as usize]
                .info
                .handle_stack_export(stack);
            fire(LaunchItemEvent::new(stack));
        }
        if planets[state.get_planet() as usize]
            .campaign_rules
            .legacy_launch_pads
        {
            let planet = &mut planets[destination.planet as usize];
            let name = planet.name.clone();
            planet.sectors[destination.id as usize].add_items(
                &cargo,
                state,
                network_client,
                None,
                &name,
                settings,
                registry,
                blocks,
            )?;
        }
        Ok(())
    }

    pub fn draw(&self, pod_region: &str, regions: &impl RegionSource, draw: &mut DrawList) {
        self.flight()
            .draw(LaunchIcon::Pod(&regions.region(pod_region)), draw);
    }
}
