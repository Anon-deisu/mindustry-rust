// Source: core/src/mindustry/game/FogControl.java
use super::{
    Rules, Team,
    event_type::{TileChangeEvent, TilePreChangeEvent, UnitDestroyEvent, WorldLoadEvent},
};
use crate::{
    TeamId,
    arc::events::EventListener,
    core::simulation_events::{SimulationEventBus, SimulationEventContext, SimulationEvents},
    entities::CombatWorld,
    io::data::{Reads, Writes},
    world::{TileRef, meta::BlockFlag},
};
use std::io::{self, Read, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FogEvent(pub u64);
impl FogEvent {
    pub fn new(x: i32, y: i32, radius: i32, team: TeamId) -> Self {
        Self(
            (x as u16 as u64)
                | ((y as u16 as u64) << 16)
                | ((radius as u16 as u64) << 32)
                | ((team as u64) << 48),
        )
    }
    pub fn x(self) -> i32 {
        (self.0 & 0xffff) as i32
    }
    pub fn y(self) -> i32 {
        ((self.0 >> 16) & 0xffff) as i32
    }
    pub fn radius(self) -> i32 {
        ((self.0 >> 32) & 0xffff) as i32
    }
    pub fn team(self) -> TeamId {
        (self.0 >> 48) as TeamId
    }
}

#[derive(Clone, Debug)]
pub struct FogBits {
    words: Vec<u64>,
}
impl FogBits {
    pub fn new(size: usize) -> Self {
        Self {
            words: vec![0; (size >> 6) + 1],
        }
    }
    pub fn get(&self, index: usize) -> bool {
        self.words
            .get(index >> 6)
            .is_some_and(|word| word & (1 << (index & 63)) != 0)
    }
    pub fn words(&self) -> &[u64] {
        &self.words
    }
    pub fn clear(&mut self) {
        self.words.fill(0);
    }
    pub fn set_range(&mut self, start: usize, end: usize) {
        if start == end {
            return;
        }
        let first = start >> 6;
        let last = (end - 1) >> 6;
        if last >= self.words.len() {
            self.words.resize(last + 1, 0);
        }
        let first_mask = u64::MAX << (start & 63);
        let last_mask = u64::MAX >> (63 - ((end - 1) & 63));
        if first == last {
            self.words[first] |= first_mask & last_mask;
        } else {
            self.words[first] |= first_mask;
            self.words[first + 1..last].fill(u64::MAX);
            self.words[last] |= last_mask;
        }
    }
}

#[derive(Clone, Debug)]
pub struct FogData {
    pub read: FogBits,
    pub write: FogBits,
    pub static_data: FogBits,
    pub last_dynamic_ms: i64,
    pub dynamic_updated: bool,
}
impl FogData {
    fn new(size: usize) -> Self {
        Self {
            read: FogBits::new(size),
            write: FogBits::new(size),
            static_data: FogBits::new(size),
            last_dynamic_ms: 0,
            dynamic_updated: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FogControl {
    pub width: i32,
    pub height: i32,
    fog: Option<Box<[Option<FogData>; 256]>>,
    static_events: Vec<FogEvent>,
    dynamic_events: Vec<FogEvent>,
    pub loaded_static: bool,
    pub just_loaded: bool,
    last_entity_update_index: usize,
}
impl Default for FogControl {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            fog: None,
            static_events: Vec::new(),
            dynamic_events: Vec::new(),
            loaded_static: false,
            just_loaded: false,
            last_entity_update_index: 0,
        }
    }
}
impl FogControl {
    pub const DYNAMIC_UPDATE_INTERVAL: i64 = 1000 / 25;

    pub(crate) fn register_events(events: &SimulationEventBus) {
        events.on(&EventListener::<SimulationEvents, WorldLoadEvent>::new(
            |_, context, _| {
                context.fog.world_loaded(context.world.width(), context.world.height());
                context.fog.world_load_static(
                    context.world,
                    &*context.combat.as_ref().unwrap().combat,
                    &context.state.rules,
                );
                Ok(())
            },
        ));
        events.on(&EventListener::<SimulationEvents, TileChangeEvent>::new(
            |_, context, event| {
                Self::tile_change(context, event.tile.as_ref().unwrap(), true);
                Ok(())
            },
        ));
        events.on(&EventListener::<SimulationEvents, TilePreChangeEvent>::new(
            |_, context, event| {
                Self::tile_change(context, event.tile.as_ref().unwrap(), false);
                Ok(())
            },
        ));
        events.on(&EventListener::<SimulationEvents, UnitDestroyEvent>::new(
            |_, context, event| {
                if context.state.rules.fog {
                    let team = context.unit(&event.unit).team;
                    context.fog.invalidate_dynamic(team);
                }
                Ok(())
            },
        ));
    }

    fn invalidate_dynamic(&mut self, team: TeamId) {
        if let Some(data) = self.data_mut(team) {
            data.dynamic_updated = true;
        }
    }

    fn tile_change(context: &mut SimulationEventContext<'_>, reference: &TileRef, after: bool) {
        let rules = &context.state.rules;
        if !rules.fog {
            return;
        }
        let tile = context.world.resolve_tile(reference);
        let Some(build) = &tile.build else {
            return;
        };
        if after && !tile.is_center() {
            return;
        }
        let building = context.building(build);
        let team = building.team;
        if (Team::get(i32::from(team)).is_ai(rules, context.state.is_campaign())
            && context.state.teams.data(team).players.is_empty())
            || !context.world.resolve_block(&tile.block).flags.contains(&BlockFlag::HasFogRadius)
        {
            return;
        }
        // The static light survives even if the building is removed before the next update.
        let event = (after && rules.static_fog).then(|| {
            let combat = &*context.combat.as_ref().unwrap().combat;
            let radius = context.world.building_fog_radius(building, combat, rules);
            FogEvent::new(reference.x(), reference.y(), crate::arc::math::Mathf::round(radius), team)
        });
        context.fog.invalidate_dynamic(team);
        if let Some(event) = event {
            let player_team = context.local_player_id.map(|id| context.players.player(id).team);
            let renderer = &mut context.fog_renderer;
            context.fog.push_event(event, true, false, player_team, |event| {
                renderer.as_deref_mut().unwrap().handle_event(event);
            });
        }
    }

    pub fn world_loaded(&mut self, width: i32, height: i32) {
        self.stop();
        self.width = width;
        self.height = height;
        self.loaded_static = false;
        self.just_loaded = true;
    }
    /// WorldLoadEvent runs before entities/custom chunks are read. Only the
    /// already loaded Groups.build members seed static fog at this point.
    pub fn world_load_static(
        &mut self,
        world: &crate::core::World,
        combat: &CombatWorld,
        rules: &Rules,
    ) {
        if rules.fog && rules.static_fog {
            self.push_static_blocks(world, combat, rules);
            self.update_static();
            self.loaded_static = true;
        }
    }
    fn push_static_blocks(
        &mut self,
        world: &crate::core::World,
        combat: &CombatWorld,
        rules: &Rules,
    ) -> Vec<FogEvent> {
        self.fog
            .get_or_insert_with(|| Box::new(std::array::from_fn(|_| None)));
        let mut events = Vec::new();
        for id in world.building_group.copy() {
            let building = &world.buildings[&id];
            if world
                .resolve_block(&building.block)
                .flags
                .contains(&BlockFlag::HasFogRadius)
            {
                let event = building_event(world, building, combat, rules);
                self.ensure_team(event.team());
                self.static_events.push(event);
                events.push(event);
            }
        }
        events
    }
    pub fn data(&self, team: TeamId) -> Option<&FogData> {
        self.fog
            .as_ref()
            .and_then(|fog| fog[team as usize].as_ref())
    }
    pub fn data_mut(&mut self, team: TeamId) -> Option<&mut FogData> {
        self.fog
            .as_mut()
            .and_then(|fog| fog[team as usize].as_mut())
    }
    pub fn ensure_team(&mut self, team: TeamId) -> &mut FogData {
        let size = (self.width * self.height) as usize;
        let fog = self
            .fog
            .get_or_insert_with(|| Box::new(std::array::from_fn(|_| None)));
        fog[team as usize].get_or_insert_with(|| FogData::new(size))
    }
    pub fn get_discovered(&self, team: TeamId) -> Option<&FogBits> {
        self.data(team).map(|data| &data.static_data)
    }
    pub fn is_discovered(
        &self,
        team: Option<TeamId>,
        x: i32,
        y: i32,
        rules: &Rules,
        campaign: bool,
    ) -> bool {
        if !rules.static_fog
            || !rules.fog
            || team.is_none()
            || Team::get(i32::from(team.unwrap())).is_ai(rules, campaign)
        {
            return true;
        }
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        self.get_discovered(team.unwrap())
            .is_some_and(|bits| bits.get((x + y * self.width) as usize))
    }
    pub fn is_visible(
        &self,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        rules: &Rules,
        campaign: bool,
    ) -> bool {
        self.is_visible_tile(
            team,
            crate::core::World::to_tile(x),
            crate::core::World::to_tile(y),
            rules,
            campaign,
        )
    }
    pub fn is_visible_tile(
        &self,
        team: Option<TeamId>,
        x: i32,
        y: i32,
        rules: &Rules,
        campaign: bool,
    ) -> bool {
        if !rules.fog
            || team.is_none()
            || Team::get(i32::from(team.unwrap())).is_ai(rules, campaign)
        {
            return true;
        }
        self.data(team.unwrap()).is_some_and(|data| {
            data.read.get(
                (x.clamp(0, self.width - 1) + y.clamp(0, self.height - 1) * self.width) as usize,
            )
        })
    }
    pub fn reset_fog(&mut self) {
        self.fog = None;
    }
    pub fn stop(&mut self) {
        self.last_entity_update_index = 0;
        self.fog = None;
        self.static_events.clear();
        self.dynamic_events.clear();
    }
    pub fn push_event(
        &mut self,
        event: FogEvent,
        static_fog: bool,
        skip_render: bool,
        player_team: Option<TeamId>,
        mut render_event: impl FnMut(FogEvent),
    ) {
        if !static_fog {
            return;
        }
        self.static_events.push(event);
        if !skip_render && player_team == Some(event.team()) {
            render_event(event);
        }
    }
    pub fn force_update(
        &mut self,
        team: TeamId,
        event: FogEvent,
        rules: &Rules,
        player_team: Option<TeamId>,
        render_event: impl FnMut(FogEvent),
    ) {
        if rules.fog && self.data(team).is_some() {
            self.data_mut(team).unwrap().dynamic_updated = true;
            self.push_event(event, rules.static_fog, false, player_team, render_event);
        }
    }
    pub fn dynamic_due(&mut self, team: TeamId, now_ms: i64) -> bool {
        let data = self.ensure_team(team);
        if data.dynamic_updated
            && now_ms.wrapping_sub(data.last_dynamic_ms) > Self::DYNAMIC_UPDATE_INTERVAL
        {
            data.dynamic_updated = false;
            data.last_dynamic_ms = now_ms;
            true
        } else {
            false
        }
    }
    pub fn queue_dynamic(&mut self, events: impl IntoIterator<Item = FogEvent>) {
        self.dynamic_events.clear();
        self.dynamic_events.extend(events);
    }
    pub fn update_building_visibility(&mut self, size: usize, mut update: impl FnMut(usize)) {
        if size == 0 {
            return;
        }
        let chunks = 5usize.min(size);
        let iterated = 1usize.max(size / chunks);
        let mut index = self.last_entity_update_index % size;
        for _ in 0..iterated {
            update(index);
            index += 1;
            if index >= size {
                index = 0;
            }
        }
        self.last_entity_update_index = index;
    }
    pub fn update_static(&mut self) {
        let width = self.width;
        let height = self.height;
        let events = std::mem::take(&mut self.static_events);
        for event in events {
            if let Some(data) = self.data_mut(event.team()) {
                circle(
                    &mut data.static_data,
                    width,
                    height,
                    event.x(),
                    event.y(),
                    event.radius(),
                );
            }
        }
    }
    pub fn update_dynamic(&mut self) {
        let mut cleared = [false; 256];
        let width = self.width;
        let height = self.height;
        let events = std::mem::take(&mut self.dynamic_events);
        for event in events {
            if event.radius() <= 0 {
                continue;
            }
            if let Some(data) = self.data_mut(event.team()) {
                if !cleared[event.team() as usize] {
                    cleared[event.team() as usize] = true;
                    data.write.clear();
                }
                circle(
                    &mut data.write,
                    width,
                    height,
                    event.x(),
                    event.y(),
                    event.radius() + 1,
                );
            }
        }
        for (team, cleared) in cleared.into_iter().enumerate() {
            if cleared {
                let data = self.data_mut(team as TeamId).unwrap();
                std::mem::swap(&mut data.read, &mut data.write);
            }
        }
    }
    /// Runs the source queues against the canonical world and entity stores.
    /// BuildingComp.updateFogVisibility updates the renderers while this
    /// particular building and its tile are still in the live group.
    pub fn update_world(
        &mut self,
        world: &mut crate::core::World,
        units: &mut crate::entities::unit_world::UnitWorld,
        combat: &CombatWorld,
        state: &super::GameState,
        now_ms: i64,
        players: &crate::entities::PlayerWorld,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) {
        let player_team = services.local_player_id.map(|id| players.player(id).team);
        let mut render_event = |event| services.fog_renderer.as_deref_mut().unwrap().handle_event(event);
        let rules = &state.rules;
        let campaign = state.is_campaign();
        self.fog
            .get_or_insert_with(|| Box::new(std::array::from_fn(|_| None)));
        if rules.static_fog && !self.loaded_static {
            for event in self.push_static_blocks(world, combat, rules) {
                if player_team == Some(event.team()) {
                    render_event(event);
                }
            }
            self.update_static();
            self.loaded_static = true;
        }

        if let Some(viewer) = player_team {
            let ids = world.building_group.copy();
            let mut indices = Vec::new();
            self.update_building_visibility(ids.len(), |index| indices.push(index));
            for index in indices {
                let id = ids[index];
                let build = &world.buildings[&id];
                if !build.was_visible
                    && !self.building_in_fog(build, viewer, world, rules, campaign)
                {
                    let build = world.buildings.get_mut(&id).unwrap();
                    build.visible_flags |= 1i64.wrapping_shl(u32::from(viewer));
                    build.was_visible = true;
                    let build = &world.buildings[&id];
                    let block = world.resolve_block(&build.block);
                    let blocks = services.blocks.as_deref_mut().unwrap();
                    blocks.update_shadow(build, block);
                    services.minimap.as_deref_mut().unwrap().update_tile(
                        world, world.tile_at(build.tile).unwrap(), state.is_game(),
                    );
                    if block.draw_cached {
                        blocks.recache_building(build, block);
                    }
                }
            }
        }
        let mut dynamic = Vec::new();
        for &team in &state.teams.present {
            let team_data = state.teams.data(team);
            if Team::get(i32::from(team)).is_only_ai(rules, campaign, team_data.players.len()) {
                continue;
            }
            self.ensure_team(team);
            let mut unit_events = Vec::new();
            for reference in &team_data.units {
                let unit = units.resolve_ref(world, reference, None);
                let radius = units.unit_type(unit.type_id).fog_radius;
                if radius <= 0.0 {
                    continue;
                }
                let x = unit.tile_x();
                let y = unit.tile_y();
                let position = x + y * self.width;
                let event = FogEvent::new(x, y, radius as i32, team);
                unit_events.push(event);
                if unit.last_fog_pos != position {
                    self.push_event(
                        event,
                        rules.static_fog,
                        false,
                        player_team,
                        &mut render_event,
                    );
                    units.resolve_ref_mut(world, reference, None).last_fog_pos = position;
                    self.data_mut(team).unwrap().dynamic_updated = true;
                }
            }
            if self.dynamic_due(team, now_ms) {
                dynamic.extend(
                    world
                        .block_indexer
                        .flagged(team, BlockFlag::HasFogRadius)
                        .iter()
                        .map(|reference| {
                            let building = world.resolve_building_ref(units, reference, None);
                            building_event(world, building, combat, rules)
                        }),
                );
                dynamic.extend(unit_events);
            }
        }
        if !dynamic.is_empty() {
            self.queue_dynamic(dynamic);
            self.update_dynamic();
            self.just_loaded = false;
        }
        if rules.static_fog {
            self.update_static();
        }
    }
    pub fn building_in_fog(
        &self,
        build: &crate::world::Building,
        viewer: TeamId,
        world: &crate::core::World,
        rules: &Rules,
        campaign: bool,
    ) -> bool {
        if build.team == viewer || !rules.fog {
            return false;
        }
        if let Some(hidden) = world.defense.in_fog_to(build, viewer) {
            return hidden;
        }
        let block = world.resolve_block(&build.block);
        let x = build.tile_x();
        let y = build.tile_y();
        if !self.building_is_discovered(build, Some(viewer), world, rules, campaign) {
            return true;
        }
        for dx in 0..block.size {
            for dy in 0..block.size {
                if self.is_visible_tile(
                    Some(viewer),
                    x + dx + block.size_offset,
                    y + dy + block.size_offset,
                    rules,
                    campaign,
                ) {
                    return false;
                }
            }
        }
        true
    }
    /// BuildingComp.isDiscovered, including its nullable headless viewer.
    pub fn building_is_discovered(
        &self,
        build: &crate::world::Building,
        viewer: Option<TeamId>,
        world: &crate::core::World,
        rules: &Rules,
        campaign: bool,
    ) -> bool {
        let x = build.tile_x();
        let y = build.tile_y();
        if rules.limit_map_area && world.get_darkness(x, y, rules) >= 3.0 {
            return false;
        }
        if viewer.is_none() || !rules.static_fog || !rules.fog {
            return true;
        }
        let block = world.resolve_block(&build.block);
        if block.size <= 2 {
            return self.is_discovered(viewer, x, y, rules, campaign);
        }
        let offset = block.size / 2;
        [
            (x, y),
            (x - offset, y - offset),
            (x - offset, y + offset),
            (x + offset, y + offset),
            (x + offset, y - offset),
        ]
        .into_iter()
        .any(|(x, y)| self.is_discovered(viewer, x, y, rules, campaign))
    }
    pub fn should_write(&self, rules: &Rules) -> bool {
        rules.fog && rules.static_fog && self.fog.is_some()
    }
    pub fn write(&self, output: impl Write) -> io::Result<()> {
        let mut output = Writes::new(output);
        let fog = self.fog.as_ref().unwrap();
        output.write_u8(fog.iter().filter(|data| data.is_some()).count() as u8)?;
        output.write_i16(self.width as i16)?;
        output.write_i16(self.height as i16)?;
        for (team, data) in fog.iter().enumerate() {
            if let Some(data) = data {
                output.write_u8(team as u8)?;
                let size = (self.width * self.height) as usize;
                let mut position = 0;
                while position < size {
                    let current = data.static_data.get(position);
                    let mut consecutive = 0;
                    while consecutive < 127
                        && position < size
                        && current == data.static_data.get(position)
                    {
                        consecutive += 1;
                        position += 1;
                    }
                    output.write_u8((if current { 0x80 } else { 0 }) | consecutive)?;
                }
            }
        }
        Ok(())
    }
    pub fn read(&mut self, input: impl Read) -> io::Result<()> {
        let mut input = Reads::new(input);
        let teams = input.read_u8()?;
        self.width = i32::from(input.read_i16()?);
        self.height = i32::from(input.read_i16()?);
        let length = (self.width * self.height) as usize;
        self.fog
            .get_or_insert_with(|| Box::new(std::array::from_fn(|_| None)));
        for _ in 0..teams {
            let team = input.read_u8()?;
            self.fog.as_mut().unwrap()[team as usize] = Some(FogData::new(length));
            let bits = &mut self.data_mut(team).unwrap().static_data;
            let mut position = 0;
            while position < length {
                let byte = input.read_u8()?;
                let consecutive = (byte & 0x7f) as usize;
                if byte & 0x80 != 0 {
                    bits.set_range(position, position + consecutive);
                }
                position += consecutive;
            }
        }
        Ok(())
    }
}

fn building_event(
    world: &crate::core::World,
    building: &crate::world::Building,
    combat: &CombatWorld,
    rules: &Rules,
) -> FogEvent {
    FogEvent::new(
        building.tile_x(),
        building.tile_y(),
        crate::arc::math::Mathf::round(world.building_fog_radius(building, combat, rules)),
        building.team,
    )
}

fn circle(bits: &mut FogBits, width: i32, height: i32, x: i32, y: i32, radius: i32) {
    let mut f = 1 - radius;
    let mut ddf_x = 1;
    let mut ddf_y = -2 * radius;
    let mut px = 0;
    let mut py = radius;
    hline(bits, width, height, x, x, y + radius);
    hline(bits, width, height, x, x, y - radius);
    hline(bits, width, height, x - radius, x + radius, y);
    while px < py {
        if f >= 0 {
            py -= 1;
            ddf_y += 2;
            f += ddf_y;
        }
        px += 1;
        ddf_x += 2;
        f += ddf_x;
        hline(bits, width, height, x - px, x + px, y + py);
        hline(bits, width, height, x - px, x + px, y - py);
        hline(bits, width, height, x - py, x + py, y + px);
        hline(bits, width, height, x - py, x + py, y - px);
    }
}
fn hline(bits: &mut FogBits, width: i32, height: i32, mut x1: i32, mut x2: i32, y: i32) {
    if y < 0 || y >= height {
        return;
    }
    if x1 > x2 {
        std::mem::swap(&mut x1, &mut x2);
    }
    if x1 >= width || x2 < 0 {
        return;
    }
    if x1 < 0 {
        x1 = 0;
    }
    if x2 >= width {
        x2 = width - 1;
    }
    bits.set_range((y * width + x1) as usize, (y * width + x2 + 1) as usize);
}
