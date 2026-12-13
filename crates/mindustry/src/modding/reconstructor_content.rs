// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: arc-core/src/arc/util/serialization/Json.java
use super::patch_fields::{Field, array};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::{
            payloads::{PayloadDefinition, PayloadRuntime},
            units::{Reconstructor, UnitDefinition},
        },
    },
};
use std::cell::RefMut;

pub(super) fn construct(world: &mut World, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let config = Reconstructor::new(&mut block);
    block.subclass = Some("Reconstructor".into());
    let reference = world.blocks.declare(block, BlockClass::Reconstructor);
    world.payloads.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), PayloadDefinition::Units(UnitDefinition::Reconstructor(config))),
    );
    reference
}

// Anonymous vanilla reconstructors use this same definition for no-type overrides.
pub(super) fn config_mut<'a>(
    payloads: &'a PayloadRuntime, reference: &ContentRef,
) -> Option<RefMut<'a, Reconstructor>> {
    let definition = payloads.definitions.get(&reference.object_id())?;
    RefMut::filter_map(definition.borrow_mut(), |config| match config {
        PayloadDefinition::Units(UnitDefinition::Reconstructor(reconstructor)) => Some(reconstructor),
        _ => None,
    }).ok()
}

pub(super) fn field<'a>(config: &'a mut Reconstructor, name: &str) -> Option<Field<'a>> {
    Some(match name {
        "constructTime" => Field::F32(&mut config.construct_time),
        "capacities" => Field::I32Vec(&mut config.capacities),
        "createSound" => Field::SoundName(&mut config.create_sound),
        "createSoundVolume" => Field::F32(&mut config.create_sound_volume),
        "showAllCommands" => Field::Bool(&mut config.show_all_commands),
        "payloadSpeed" => Field::F32(&mut config.unit.payload.payload_speed),
        "payloadRotateSpeed" => Field::F32(&mut config.unit.payload.payload_rotate_speed),
        "regionSuffix" => Field::Text(&mut config.unit.payload.region_suffix),
        _ => return None,
    })
}

pub(super) fn read_upgrades(
    world: &World, reference: &ContentRef, value: &Jval, registry: &ContentRegistry,
) -> Result<bool, String> {
    let Some(mut config) = config_mut(&world.payloads, reference) else {
        return Ok(false);
    };
    let add = match value {
        Jval::Object(fields) => fields.iter().find(|(key, _)| key.eq_ignore_ascii_case("add"))
            .map(|(_, entries)| entries),
        _ => None,
    };
    // Arc reads the complete Seq<UnitType[]> before assignment or addAll.
    // Preserve source order and duplicate inputs: upgrade() selects the first.
    let pairs = array(add.unwrap_or(value))?.iter().enumerate()
        .map(|(index, entry)| {
            let [from, to] = array(entry)? else {
                return Err(format!("Reconstructor.upgrades[{index}] requires two unit types"));
            };
            Ok([read_unit(from, registry)?, read_unit(to, registry)?])
        })
        .collect::<Result<Vec<_>, String>>()?;
    if add.is_some() {
        config.upgrades.extend(pairs);
    } else {
        config.upgrades = pairs;
    }
    Ok(true)
}

fn read_unit(value: &Jval, registry: &ContentRegistry) -> Result<ContentRef, String> {
    let mut unit = None;
    Field::OptionalUnit(&mut unit).assign(value, registry)?;
    unit.ok_or_else(|| "Reconstructor upgrade requires a unit type".into())
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(mut config) = config_mut(&world.payloads, reference) else {
        return false;
    };
    let block = world.blocks.resolve_mut(reference);
    // Built-ins already ran init. During deferred declaration findConsumer
    // must see the final consumeBuilder, including any removals and additions.
    block.consumers.clear();
    config.init_capacities(block, &world.items);
    // Reconstructor registers UnitCommand and clear, with no UnitType selector.
    block.initialize_content(&world.items, &world.liquids, false);
    true
}
