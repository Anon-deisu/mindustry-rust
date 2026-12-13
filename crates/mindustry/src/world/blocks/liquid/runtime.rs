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
        context: PuddleContext,
    ) {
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
                    destination,
                    source,
                    liquid,
                    amount,
                    true,
                    true,
                    context,
                ),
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
                    // An earlier reaction in the same building update can destroy an
                    // endpoint; Java still has that dead object, but it no longer reacts.
                    let Some(a) = self.build_at(source) else {
                        continue;
                    };
                    let Some(b) = self.build_at(destination) else {
                        continue;
                    };
                    let (a_id, b_id, x, y) = (a.id, b.id, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                    if burns {
                        self.damage_building(a_id, context.delta);
                        if b_id != a_id {
                            self.damage_building(b_id, context.delta);
                        }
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
    }
}
