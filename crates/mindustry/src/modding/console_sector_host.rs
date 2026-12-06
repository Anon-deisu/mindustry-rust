// Source: core/src/mindustry/type/Sector.java
//! Console Sector methods use the same retained body and application services.
use super::{
    console_host::{CanonicalRuntime, HostObject, argument, error, number, object, string},
    console_item_seq_host::SharedItemSeq,
    script_host::{HostError, HostValue},
};
use crate::{ctype::ContentValue, type_::SectorRef};

pub(super) const SECTOR_RUNTIME_METHODS: &[&str] = &[
    "displayThreat",
    "unlocked",
    "allowLaunchSchematics",
    "allowLaunchLoadout",
    "isShielded",
    "isAttacked",
    "hasBase",
    "isFrozen",
    "hasEnemyBase",
    "isBeingPlayed",
    "name",
    "setName",
    "isCaptured",
    "locked",
    "getSize",
    "getLight",
    "saveInfo",
    "loadInfo",
    "clearInfo",
    "items",
    "addItems",
    "removeItems",
    "removeItem",
];

fn arity(args: &[HostValue], expected: usize) -> Result<(), HostError> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(error(format!(
            "Sector method expects {expected} arguments, got {}",
            args.len()
        )))
    }
}

impl CanonicalRuntime<'_> {
    pub(super) fn sector_call(
        &mut self,
        reference: &SectorRef,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match name {
            "setName" | "addItems" | "removeItems" => arity(args, 1)?,
            "removeItem" => arity(args, 2)?,
            _ => arity(args, 0)?,
        }

        // Planet and preset metadata are resolved from the real application;
        // no Sector/Rules snapshot becomes the receiver retained by JavaScript.
        let key = reference.key();
        let planet = self
            .services
            .planets
            .iter()
            .find(|planet| planet.declaration_key().id == key.planet)
            .unwrap();
        let network_client = self.services.net.client();

        match name {
            "saveInfo" => {
                reference
                    .borrow()
                    .save_info(
                        &planet.name,
                        self.services.settings,
                        self.services.registry,
                        &self.logic.world.blocks,
                        &self.logic.world.items,
                    )
                    .map_err(|failure| error(failure.to_string()))?;
                return Ok(HostValue::Undefined);
            }
            "loadInfo" => {
                reference
                    .borrow_mut()
                    .load_info(
                        &planet.name,
                        self.services.settings,
                        self.services.registry,
                        &self.logic.world.items,
                    )
                    .map_err(|failure| error(failure.to_string()))?;
                return Ok(HostValue::Undefined);
            }
            "clearInfo" => {
                reference.borrow_mut().clear_info(
                    &planet.name,
                    self.logic.world.items.len(),
                    self.services.settings,
                    self.services
                        .registry
                        .block_reference(crate::content::Blocks::CORE_SHARD),
                );
                return Ok(HostValue::Undefined);
            }
            "setName" => {
                if matches!(&args[0], HostValue::Null) {
                    let mut sector = reference.borrow_mut();
                    sector.info.borrow_mut().name = None;
                    sector
                        .save_info(
                            &planet.name,
                            self.services.settings,
                            self.services.registry,
                            &self.logic.world.blocks,
                            &self.logic.world.items,
                        )
                        .map_err(|failure| error(failure.to_string()))?;
                } else {
                    reference
                        .borrow_mut()
                        .set_name(
                            string(&args[0])?.to_owned(),
                            &planet.name,
                            self.services.settings,
                            self.services.registry,
                            &self.logic.world.blocks,
                            &self.logic.world.items,
                        )
                        .map_err(|failure| error(failure.to_string()))?;
                }
                return Ok(HostValue::Undefined);
            }
            _ => {}
        }

        if matches!(name, "items" | "addItems" | "removeItems" | "removeItem") {
            // ItemModule::share retains the actual core inventory. The local
            // handle permits borrowing content and settings while Sector's
            // original method updates that inventory through its own API.
            let core = if reference
                .borrow()
                .is_being_played(self.logic.state, network_client)
            {
                let default_team = self.logic.state.rules.borrow().default_team;
                self.logic.state.teams.cores(default_team).first().cloned()
            } else {
                None
            };
            let mut inventory = core
                .as_ref()
                .map(|core| self.logic.building(core).items.as_ref().unwrap().share());
            if name == "items" {
                let values = reference.borrow().items(
                    self.logic.state,
                    network_client,
                    &self.logic.world.items,
                    inventory.as_ref(),
                );
                // Sector.items() allocates a new ItemSeq in the original.
                return Ok(object(HostObject::ItemSeq(SharedItemSeq::new(values))));
            }
            let capacity = core.as_ref().map(|core| {
                crate::game::sector_info::core_storage_capacity(
                    self.logic.world,
                    self.logic.units,
                    core,
                )
            });
            let live = inventory.as_mut().zip(capacity);
            let mut sector = reference.borrow_mut();
            let result = match name {
                "removeItem" => {
                    let HostValue::Object(HostObject::Content(ContentValue::Item(item))) =
                        argument(args, 0)?
                    else {
                        return Err(error("Sector.removeItem expects Item"));
                    };
                    sector.remove_item(
                        item,
                        number(argument(args, 1)?)? as i32,
                        self.logic.state,
                        network_client,
                        live,
                        &planet.name,
                        self.services.settings,
                        self.services.registry,
                        &self.logic.world.blocks,
                        &self.logic.world.items,
                    )
                }
                "addItems" | "removeItems" => {
                    let HostValue::Object(HostObject::ItemSeq(items)) = argument(args, 0)? else {
                        return Err(error("Sector item transfer expects ItemSeq"));
                    };
                    // Source ItemSeq may be the sector's own info.items object.
                    // The shared entry points release each source slot borrow
                    // before mutating the destination or saving its JSON body.
                    if name == "addItems" {
                        sector.add_items_ref(
                            items,
                            self.logic.state,
                            network_client,
                            live,
                            &planet.name,
                            self.services.settings,
                            self.services.registry,
                            &self.logic.world.blocks,
                            &self.logic.world.items,
                        )
                    } else {
                        sector.remove_items_ref(
                            items,
                            self.logic.state,
                            network_client,
                            live,
                            &planet.name,
                            self.services.settings,
                            self.services.registry,
                            &self.logic.world.blocks,
                            &self.logic.world.items,
                        )
                    }
                }
                _ => unreachable!(),
            };
            result.map_err(|failure| error(failure.to_string()))?;
            return Ok(HostValue::Undefined);
        }

        let sector = reference.borrow();
        let preset = sector
            .preset
            .and_then(|id| self.services.presets.iter().find(|preset| preset.id() == id));
        Ok(match name {
            "displayThreat" => HostValue::String(sector.display_threat(preset, |key| {
                self.services.bundle.resolve(&format!("@{key}")).to_owned()
            })),
            "unlocked" => HostValue::Bool(sector.unlocked(self.logic.state, preset)),
            "allowLaunchSchematics" => {
                HostValue::Bool(sector.allow_launch_schematics(planet, preset))
            }
            "allowLaunchLoadout" => HostValue::Bool(sector.allow_launch_loadout(planet, preset)),
            "isShielded" => HostValue::Bool(sector.is_shielded(
                self.logic.state,
                network_client,
                preset,
                |key| {
                    self.services
                        .planets
                        .iter()
                        .find(|planet| planet.declaration_key().id == key.planet)
                        .unwrap()
                        .get_sector(key.id)
                        .is_captured(self.logic.state, network_client)
                },
            )),
            "isAttacked" => HostValue::Bool(sector.is_attacked(self.logic.state, network_client)),
            "hasBase" => HostValue::Bool(sector.has_base(self.logic.state)),
            "isFrozen" => HostValue::Bool(sector.is_frozen(self.logic.state, network_client)),
            "hasEnemyBase" => HostValue::Bool(sector.has_enemy_base(self.logic.state, preset)),
            "isBeingPlayed" => {
                HostValue::Bool(sector.is_being_played(self.logic.state, network_client))
            }
            "name" => HostValue::String(sector.name(planet, preset)),
            "isCaptured" => HostValue::Bool(sector.is_captured(self.logic.state, network_client)),
            "locked" => HostValue::Bool(sector.locked(self.logic.state, preset)),
            "getSize" => HostValue::Number(sector.get_size(planet) as f64),
            "getLight" => HostValue::Number(sector.get_light(
                planet,
                self.services.planets[planet.solar_system as usize].position,
                self.services.universe.secondsf(network_client),
            ) as f64),
            _ => return Err(error(format!("Sector has no runtime method '{name}'"))),
        })
    }
}
