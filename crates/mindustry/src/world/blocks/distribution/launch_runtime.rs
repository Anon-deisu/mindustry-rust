// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java
use super::runtime::{LogisticsBlock, LogisticsState};
use crate::{
    TilePosition,
    arc::{graphics::Color, math::Rand, util::time::DelayQueue},
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentType,
    entities::{
        CombatWorld, UnitCombatAccess,
        all_group::{AllEntity, AllGroup},
        draw_group::{DrawEntity, DrawGroup},
        entity_pool::EntityHandle,
        simulation_timers::SimulationTask,
    },
    game::event_type::LaunchItemEvent,
    graphics::{DrawList, draw::RegionSource},
    type_::ItemSeq,
    world::{
        blocks::campaign::{
            LaunchPad, LaunchPadBuild, LaunchPayload, launch_pad::LaunchPadContext,
        },
        building_ref::BuildingRefTarget,
        consumers::ConsumerContext,
    },
};
use std::io;

#[derive(Clone, Debug)]
pub enum LaunchEvent {
    Sound {
        name: String,
        x: f32,
        y: f32,
        pitch: f32,
    },
    Shake {
        x: f32,
        y: f32,
        amount: f32,
        duration: f32,
    },
}
struct LiveLaunchContext<'a, 'frame, 'services> {
    payloads: &'a mut Vec<LaunchPayload>,
    group: &'a AllGroup,
    draw_group: &'a DrawGroup,
    events: &'a mut Vec<LaunchEvent>,
    random: &'a mut Rand,
    timers: &'a DelayQueue<SimulationTask>,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
}
impl LaunchPadContext for LiveLaunchContext<'_, '_, '_> {
    fn launch_sound(&mut self, config: &LaunchPad, x: f32, y: f32) {
        self.events.push(LaunchEvent::Sound {
            name: config.launch_sound.clone(),
            x,
            y,
            pitch: 1.0
                + self.random.random(
                    -config.launch_sound_pitch_rand,
                    config.launch_sound_pitch_rand,
                ),
        });
    }
    fn add_payload(&mut self, payload: LaunchPayload) {
        add_payload(self.payloads, self.group, self.draw_group, payload);
    }
    fn launch_effect(&mut self, x: f32, y: f32) {
        self.frame
            .emit_plain_effect(self.timers, "launchPod", x, y, 0.0, Color::WHITE);
    }
    fn shake(&mut self, x: f32, y: f32, amount: f32, duration: f32) {
        self.events.push(LaunchEvent::Shake {
            x,
            y,
            amount,
            duration,
        });
    }
}
fn add_payload(
    payloads: &mut Vec<LaunchPayload>,
    group: &AllGroup,
    draw_group: &DrawGroup,
    mut payload: LaunchPayload,
) {
    if payload.added {
        return;
    }
    group.add(AllEntity::LaunchPayload(payload.identity.clone()));
    draw_group.add(DrawEntity::LaunchPayload(payload.identity.clone()));
    payload.added = true;
    payloads.push(payload);
}

impl World {
    pub fn add_launch_payload(&mut self, payload: LaunchPayload) {
        add_payload(
            &mut self.logistics.launch_payloads,
            &self.all_entities,
            &self.draw_entities,
            payload,
        );
    }

    /// Position parents keep the exact LaunchPayload allocation after removal.
    pub fn launch_payload_ref(&self, reference: &EntityHandle) -> &LaunchPayload {
        self.logistics
            .launch_payloads
            .iter()
            .chain(self.logistics.retired_launch_payloads.iter())
            .find(|payload| payload.identity.ptr_eq(reference))
            .unwrap()
    }

    pub(crate) fn launch_payload_ref_mut(&mut self, reference: &EntityHandle) -> &mut LaunchPayload {
        self.logistics
            .launch_payloads
            .iter_mut()
            .chain(self.logistics.retired_launch_payloads.iter_mut())
            .find(|payload| payload.identity.ptr_eq(reference))
            .unwrap()
    }

    pub fn update_launch_pad(
        &mut self,
        position: TilePosition,
        delta: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let id = self.build_at(position).unwrap().id;
        self.update_launch_pad_target(BuildingRefTarget::Live(id), delta, frame);
    }

    pub(super) fn update_launch_pad_target(
        &mut self,
        target: BuildingRefTarget<'_>,
        delta: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let (building, state) = match target {
            BuildingRefTarget::Live(id) => {
                let building = self.buildings.get_mut(&id).unwrap();
                let state = self.logistics.states.get_ref_mut(&building.reference).unwrap();
                (building, state)
            }
            BuildingRefTarget::Payload(payload) => (
                &mut payload.build,
                payload.logistics.as_deref_mut().unwrap(),
            ),
        };
        let block = building.block.clone();
        let definition = self.logistics.definitions[&block.object_id()].borrow();
        let LogisticsBlock::LaunchPad(config) = &*definition else {
            unreachable!()
        };
        let LogisticsState::LaunchPad(state) = state else {
            unreachable!()
        };
        let mut context = LiveLaunchContext {
            payloads: &mut self.logistics.launch_payloads,
            group: &self.all_entities,
            draw_group: &self.draw_entities,
            events: &mut self.logistics.launch_events,
            random: &mut self.rng,
            timers: &self.timers,
            frame,
        };
        state.update(
            config,
            self.blocks.resolve(&block),
            building,
            ConsumerContext {
                items: &self.items,
                liquids: &self.liquids,
            },
            delta,
            &mut context,
        );
    }
    /// Invoked at this entity's position in Groups.all. Allocation identity,
    /// rather than its mutable numeric entity ID, locates the canonical body.
    pub fn update_launch_payload(
        &mut self,
        reference: &EntityHandle,
        delta: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let payload = self
            .logistics
            .launch_payloads
            .iter_mut()
            .find(|payload| payload.identity.ptr_eq(reference))
            .unwrap();
        let timers = &self.timers;
        let removed = payload.update(delta, self.time, &mut self.rng, |x, y, progress| {
            frame.emit_plain_effect(timers, "rocketSmoke", x, y, progress, Color::WHITE);
        });
        if removed {
            self.remove_launch_payload(reference, combat, access, frame)?;
        }
        Ok(())
    }

    /// EntityGroup.clear calls this same removal body with the old campaign
    /// state. Each item event runs before the next item export and destination
    /// delivery, with no outstanding mutable borrow of planets or settings.
    pub fn remove_launch_payload(
        &mut self,
        reference: &EntityHandle,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        if !self.launch_payload_ref(reference).added {
            return Ok(());
        }
        let index = self
            .logistics
            .launch_payloads
            .iter()
            .position(|payload| payload.identity.ptr_eq(reference))
            .unwrap();
        let mut payload = self.logistics.launch_payloads.remove(index);
        self.all_entities
            .remove(&AllEntity::LaunchPayload(payload.identity.clone()));
        self.draw_entities
            .remove(&DrawEntity::LaunchPayload(payload.identity.clone()));
        payload.added = false;
        self.logistics.retired_launch_payloads.push(payload);
        if !frame.state.is_campaign() || frame.services.net.client() {
            return Ok(());
        }
        let source = frame.state.rules.sector.unwrap();
        let destination = frame.services.planets[source.planet as usize].sectors
            [source.id as usize]
            .info
            .destination;
        if self.launch_payload_ref(reference).team != frame.state.rules.default_team
            || destination.is_none()
            || destination == Some(source)
        {
            return Ok(());
        }
        // Java captures destsec once, but reads state.rules.sector anew in each
        // loop iteration and the active planet after the synchronous listeners.
        let destination = destination.unwrap();
        let mut cargo = ItemSeq::new(frame.services.registry.count(ContentType::Item));
        let mut index = 0;
        while let Some(stack) = self
            .launch_payload_ref(reference)
            .stacks
            .get(index)
            .copied()
        {
            index += 1;
            cargo.add_stack(stack);
            let source = frame.state.rules.sector.unwrap();
            frame.services.planets[source.planet as usize].sectors[source.id as usize]
                .info
                .handle_stack_export(stack);
            frame.fire_combat_event(
                self,
                access,
                combat,
                &mut LaunchItemEvent::new(stack),
                None,
                None,
                None,
            )?;
        }
        if frame.services.planets[frame.state.get_planet() as usize]
            .campaign_rules
            .legacy_launch_pads
        {
            let client = frame.services.net.client();
            let live_core = if frame.services.planets[destination.planet as usize].sectors
                [destination.id as usize]
                .is_being_played(frame.state, client)
            {
                frame
                    .state
                    .teams
                    .cores(frame.state.rules.default_team)
                    .first()
                    .cloned()
            } else {
                None
            };
            let live_core = match live_core {
                Some(reference) => {
                    let LogisticsState::Core(core) =
                        super::state_refs::state(self, access, &reference, None, None).unwrap()
                    else {
                        unreachable!()
                    };
                    let capacity = core.storage_capacity;
                    let building = crate::world::building_ref::BuildingRefPartsMut {
                        buildings: &mut self.buildings,
                        retired_buildings: &mut self.retired_buildings,
                        payloads: &mut self.payloads.states,
                        units: &mut access.world.units,
                        block_units: &mut access.world.block_units,
                        retired_units: &mut access.world.retired_units,
                    }
                    .resolve(&reference, None);
                    Some((building.items.as_mut().unwrap(), capacity))
                }
                None => None,
            };
            let planet = &mut frame.services.planets[destination.planet as usize];
            let name = &planet.unlockable.name;
            planet.sectors[destination.id as usize].add_items(
                &cargo,
                frame.state,
                client,
                live_core,
                name,
                frame.services.settings,
                frame.services.registry,
                &self.blocks,
            )?;
        }
        Ok(())
    }
    pub fn draw_launch_payload(
        &self,
        reference: &EntityHandle,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let payload = self.launch_payload_ref(reference);
        let name = self
            .tile(Self::to_tile(payload.x), Self::to_tile(payload.y))
            .filter(|tile| {
                matches!(
                    self.logistics.definition(&tile.block).as_deref(),
                    Some(LogisticsBlock::LaunchPad(_))
                )
            })
            .map(|tile| format!("{}-pod", self.resolve_block(&tile.block).name));
        let region = match &name {
            Some(name) if regions.has_region(name) => name.as_str(),
            _ => "launchpod",
        };
        payload.draw(region, regions, draw);
    }
}
