// Source: core/src/mindustry/entities/comp/BuildingComp.java
use crate::world::blocks::distribution::runtime::LiquidEvent;
use crate::{
    arc::graphics::Color,
    core::World,
    entities::{PuddleContext, PuddleEvent, Puddles},
};

impl World {
    /// Called after each building's update, once its canonical Building is back
    /// in the world store. Thus reaction deaths also update group membership.
    pub fn process_logistics_liquid_events(
        &mut self,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        context: PuddleContext,
    ) -> std::io::Result<()> {
        let events = std::mem::take(&mut self.logistics.liquid_events);
        for event in events {
            match event {
                LiquidEvent::PuddleDeposit {
                    source,
                    destination,
                    liquid,
                    amount,
                } => Puddles::deposit(
                    self,
                    combat,
                    access,
                    frame,
                    destination,
                    source,
                    liquid,
                    amount,
                    true,
                    true,
                    context,
                    None,
                )?,
                LiquidEvent::Contact {
                    source,
                    destination,
                    liquid,
                    other,
                } => {
                    let current = &self.liquids[liquid as usize];
                    let other = &self.liquids[other as usize];
                    if !current.block_reactive || !other.block_reactive {
                        continue;
                    }
                    let burns = (other.flammability > 0.3 && current.temperature > 0.7)
                        || (current.flammability > 0.3 && other.temperature > 0.7);
                    let steams = (current.temperature > 0.7 && other.temperature < 0.55)
                        || (other.temperature > 0.7 && current.temperature < 0.55);
                    // This legacy queue still identifies its initial endpoints by tile.
                    // The synchronous transfer adapter replaces that enqueue boundary.
                    let Some(a) = self.build_at(source) else {
                        continue;
                    };
                    let Some(b) = self.build_at(destination) else {
                        continue;
                    };
                    let (a_ref, b_ref, x, y) = (
                        a.object_ref(),
                        b.object_ref(),
                        (a.x + b.x) / 2.0,
                        (a.y + b.y) / 2.0,
                    );
                    if burns {
                        crate::world::blocks::defense::block_unit_world::damage_building_direct_ref(
                            self, combat, access, frame, &a_ref, context.delta, None, None,
                        )?;
                        crate::world::blocks::defense::block_unit_world::damage_building_direct_ref(
                            self, combat, access, frame, &b_ref, context.delta, None, None,
                        )?;
                        if crate::arc::math::Mathf::chance_delta(&mut self.rng, 0.1, context.delta)
                        {
                            self.puddles.events.push(PuddleEvent::Effect {
                                name: "fire".into(),
                                x,
                                y,
                                rotation: 0.0,
                                color: Color::WHITE,
                            });
                        }
                    } else if steams {
                        let inventory =
                            self.build_at_mut(source).unwrap().liquids.as_mut().unwrap();
                        inventory.remove(liquid, inventory.get(liquid).min(0.7 * context.delta));
                        if crate::arc::math::Mathf::chance_delta(
                            &mut self.rng,
                            0.2f32 as f64,
                            context.delta,
                        ) {
                            self.puddles.events.push(PuddleEvent::Effect {
                                name: "steam".into(),
                                x,
                                y,
                                rotation: 0.0,
                                color: Color::WHITE,
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
