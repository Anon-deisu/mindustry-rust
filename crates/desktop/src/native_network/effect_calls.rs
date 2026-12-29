// Source: core/src/mindustry/core/NetClient.java (effect, effectReliable)
// Source: core/src/mindustry/io/TypeIO.java (readEffect, readColor, readObjectSafe)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
// Source: core/src/mindustry/entities/Effect.java (get, at, add)
use super::{DesktopClientContext, Logic, Net, NetClient, RpcId, RpcPacket};
use mindustry::{
    EntityId,
    content::runtime_context::unlockable_content,
    core::logic::effect_parent_with_data,
    ctype::ContentType,
    entities::{
        UnitWorld,
        effect::{BlockEffectData, EffectData, EffectSpawn, ItemEffectData},
    },
    io::type_io::{self, Object},
};
use std::{io, rc::Rc};

pub(super) fn read(
    packet: &RpcPacket,
    context: &mut DesktopClientContext<'_>,
    logic: &mut Logic,
    client: &mut NetClient,
    net: &mut Net,
) -> io::Result<()> {
    let (effect, x, y, rotation, color, data) = packet.read(|input| {
        let effect = i32::from(input.read_u16()?);
        let x = input.read_f32()?;
        let y = input.read_f32()?;
        let rotation = input.read_f32()?;
        let color = type_io::read_color(input)?;
        let data = if packet.id == RpcId::Effect2 {
            type_io::read_object_net(
                input,
                &logic.world,
                &logic.units,
                context.registry,
                &|key| {
                    if key.content_type == ContentType::Team {
                        let entry = context.registry.team_entry(key.id).ok_or_else(|| {
                            io::Error::new(io::ErrorKind::InvalidData, "Missing TeamEntry owner")
                        })?;
                        return Ok(entry.tech_node.is_some());
                    }
                    Ok(unlockable_content(
                        &logic.world,
                        &logic.units,
                        &logic.weather.definitions,
                        context.planets,
                        context.presets,
                        key,
                    )
                    .tech_node
                    .is_some())
                },
            )?
        } else {
            Object::Null
        };
        Ok((effect, x, y, rotation, color, data))
    })?;
    // Generated handled() reads every argument before NetClient's null check.
    let Some(definition) = logic.effects.get(effect) else {
        return Ok(());
    };
    let (data, parent) = bind_data(data, &logic.units, &definition.name);
    let parent_data = data.clone();
    context.with_frame(client, logic, net, |world, units, combat, frame| {
        frame.effects.create(
            EffectSpawn {
                effect,
                x,
                y,
                rotation,
                color,
                data,
                parent,
            },
            frame.services.effect_viewport.unwrap(),
            frame.services.headless,
            frame.services.settings.get_bool_or("effects", true),
            &world.timers,
            |id| effect_parent_with_data(world, units, combat, id, parent_data.as_ref()),
        );
        Ok(())
    })
}

/// Bind Java instanceof operands to the data types consumed by the Fx renderers.
/// Only Posc data supplies a ChildComp parent; a Vec2 is just a Position.
fn bind_data(
    data: Object,
    units: &UnitWorld,
    effect_name: &str,
) -> (Option<EffectData>, Option<EntityId>) {
    let data: EffectData = match data {
        Object::Null => return (None, None),
        Object::Unit(id) => {
            let Some(unit) = units.unit_ref(id) else {
                return (None, None);
            };
            let parent = unit.id();
            return (Some(Rc::new(unit)), Some(parent));
        }
        Object::Building(build) => {
            let parent = build.current_id();
            return (Some(Rc::new(build)), Some(parent));
        }
        Object::Block(block) => Rc::new(BlockEffectData { block }),
        Object::Content(ContentType::Item, item) => Rc::new(ItemEffectData { item }),
        Object::Content(ContentType::Unit, id) => Rc::new(units.unit_type_ref(id)),
        Object::Float(value) => Rc::new(value),
        Object::Vec2(value) => Rc::new(value),
        // Fx.debugLine expects Vec2[], whereas Fx.lightning requires a Seq.
        Object::Vec2Array(points) if effect_name == "debugLine" => Rc::new(points),
        other => Rc::new(other),
    };
    (Some(data), None)
}
