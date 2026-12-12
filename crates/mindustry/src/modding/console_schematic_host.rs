// Source: core/src/mindustry/game/Schematic.java
//! Runtime-backed schematic calculations operate on the retained Schematic body
//! and the current canonical block/item definitions.
use super::{
    console_host::{CanonicalRuntime, HostObject, error, object, number, string},
    console_event_objects::{EventFieldObject, config_arg},
    console_schematic_collections::SchematicCollectionObject,
    console_rule_children::RuleCollectionObject,
    console_item_seq_host::SharedItemSeq,
    script_host::{HostError, HostValue},
};
use crate::{
    ctype::{ContentRef, ContentValue},
    game::{Schematic, SchematicHandle, Stile},
    world::blocks::distribution::runtime::{LogisticsBlock, LogisticsRuntime},
};

pub(super) const SCHEMATIC_RUNTIME_METHODS: &[&str] = &[
    "powerProduction",
    "powerConsumption",
    "requirements",
    "hasCore",
    "findCore",
    "save", "addSteamID", "removeSteamID", "createSteamFolder", "createSteamPreview",
];

impl CanonicalRuntime<'_> {
    pub(super) fn schematic_call(
        &mut self,
        reference: &SchematicHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if matches!(name, "createSteamFolder" | "createSteamPreview") {
            if args.len() != 1 { return Err(error(format!("Schematic.{name} expects an id"))); }
            let id = string(&args[0])?;
            let temporary_directory = self.services.settings.get_data_directory().join("tmp");
            let target = if name == "createSteamFolder" {
                reference.borrow().create_steam_folder(id, &temporary_directory)
                    .map_err(|cause| error(cause.to_string()))?
            } else {
                let target = temporary_directory.join(format!("schematic_preview_{id}.png"));
                std::fs::create_dir_all(&temporary_directory).map_err(|cause| error(cause.to_string()))?;
                self.services.schematic_preview.as_deref_mut()
                    .ok_or_else(|| error("Schematic preview graphics are absent in the headless application"))?
                    .save_preview(reference, self.logic.world, &target)
                    .map_err(|cause| error(cause.to_string()))?;
                crate::arc::files::Fi::new(target)
            };
            return Ok(object(HostObject::Fi(target)));
        }
        if matches!(name, "save" | "addSteamID" | "removeSteamID") {
            let expected = usize::from(name == "addSteamID");
            if args.len() != expected {
                return Err(error(format!("Schematic.{name} expects {expected} arguments")));
            }
            match name {
                "addSteamID" => { reference.borrow().tags.insert("steamid".into(), string(&args[0])?.to_owned()); }
                "removeSteamID" => { reference.borrow().tags.remove("steamid"); }
                _ => {}
            }
            let world = &self.logic.world;
            let units = &self.logic.units;
            let library = self.services.schematics.as_deref_mut()
                .ok_or_else(|| error("Vars.schematics is null in the headless application"))?;
            let message = self.services.schematic_errors.as_deref_mut().unwrap();
            library.save_changes_with_feedback(reference, self.services.registry, &world.blocks,
                &|building| world.resolve_building_ref(units, building, None).tile,
                |cause| {
                    message.info = false;
                    message.text = Some(cause.to_string());
                });
            return Ok(HostValue::Undefined);
        }
        if !args.is_empty() {
            return Err(error(format!("Schematic.{name} expects no arguments")));
        }
        let schematic = reference.borrow();
        let world = &self.logic.world;
        Ok(match name {
            "powerProduction" => HostValue::Number(
                schematic.power_production(|block| {
                    displayed_power_production(&world.logistics, block)
                }) as f64,
            ),
            "powerConsumption" => {
                HostValue::Number(schematic.power_consumption(&world.blocks) as f64)
            }
            "requirements" => object(HostObject::ItemSeq(SharedItemSeq::new(
                schematic.requirements(&world.blocks, &world.items),
            ))),
            "hasCore" => HostValue::Bool(schematic.has_core(|block| {
                is_core(&world.logistics, block)
            })),
            "findCore" => object(HostObject::Content(ContentValue::Block(
                schematic.find_core(|block| is_core(&world.logistics, block)).map_err(error)?,
            ))),
            _ => return Err(error(format!("Schematic has no runtime method '{name}'"))),
        })
    }
    pub(super) fn schematic_class_call(
        &mut self, receiver: &HostObject, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if name != "<init>" { return Err(error(format!("{} has no method '{name}'", receiver.class_name()))); }
        use std::{cell::RefCell, rc::Rc};
        Ok(match receiver {
            HostObject::SchematicClass => {
                if args.len() != 4 { return Err(error("Schematic constructor expects tiles, tags, width, height")); }
                let HostValue::Object(HostObject::SchematicCollection(SchematicCollectionObject::Tiles(tiles))) = &args[0]
                    else { return Err(error("Expected Seq<Stile>")); };
                let HostValue::Object(HostObject::RuleCollection(RuleCollectionObject::Tags(tags))) = &args[1]
                    else { return Err(error("Expected StringMap")); };
                let schematic = Schematic::from_shared(
                    tiles.clone(), tags.clone(), number(&args[2])? as i32, number(&args[3])? as i32,
                );
                object(HostObject::EventField(EventFieldObject::Schematic(Rc::new(RefCell::new(schematic)))))
            }
            HostObject::SchematicTileClass => {
                let tile = if args.is_empty() {
                    Stile::new(self.logic.world.blocks.current_ref(0), 0, 0, crate::io::type_io::Object::Null, 0)
                } else {
                    if args.len() != 5 { return Err(error("Stile constructor expects block, x, y, config, rotation")); }
                    let HostValue::Object(HostObject::Content(ContentValue::Block(block))) = &args[0]
                        else { return Err(error("Expected Block")); };
                    Stile::new(block.clone(), number(&args[1])? as i32, number(&args[2])? as i32,
                        config_arg(&args[3])?, number(&args[4])? as i32 as i8)
                };
                object(HostObject::SchematicTile(Rc::new(RefCell::new(tile))))
            }
            _ => unreachable!(),
        })
    }

}

// This is the Java PowerGenerator instanceof/virtual-method dispatch. A power
// source extends PowerNode, so it contributes zero just like other non-generators.
fn displayed_power_production(logistics: &LogisticsRuntime, reference: &ContentRef) -> f32 {
    let definition = logistics.definitions.get(&reference.object_id()).map(|value| value.borrow());
    match definition.as_deref() {
        Some(LogisticsBlock::PowerGenerator(block)) => block.power_production,
        Some(LogisticsBlock::SolarGenerator(block)) => block.generator.power_production,
        Some(LogisticsBlock::ThermalGenerator(block)) => block.displayed_power_production(),
        Some(LogisticsBlock::ConsumeGenerator(block)) => block.generator.power_production,
        Some(LogisticsBlock::HeaterGenerator(block)) => block.consumer.generator.power_production,
        Some(LogisticsBlock::NuclearReactor(block)) => block.generator.power_production,
        Some(LogisticsBlock::ImpactReactor(block)) => block.generator.power_production,
        Some(LogisticsBlock::VariableReactor(block)) => block.generator.power_production,
        _ => 0.0,
    }
}

fn is_core(logistics: &LogisticsRuntime, reference: &ContentRef) -> bool {
    logistics.definitions.get(&reference.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
}
