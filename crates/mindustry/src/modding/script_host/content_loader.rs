// Source: core/src/mindustry/core/ContentLoader.java
// Source: core/src/mindustry/ctype/ContentType.java
// Source: core/src/mindustry/content/{Blocks,Bullets,Items,Liquids,Planets,SectorPresets,StatusEffects,UnitTypes,Weathers}.java
// Source: core/src/mindustry/ai/{UnitCommand,UnitStance,ItemUnitStance}.java
// Source: Arc/arc-core/src/arc/struct/{ObjectMap,Seq}.java
use super::{GameHost, HostError, HostValue, content_type_arg, number_arg, string_arg};
use crate::{
    ContentId,
    arc::structs::ObjectMap,
    content::Items,
    ctype::{ContentType, ContentValue},
    io::save_file_reader::MOD_CONTENT_NAME_MAP,
};

pub(super) fn kind(name: &str) -> Result<ContentType, HostError> {
    ContentType::ALL
        .into_iter()
        .find(|kind| kind.name() == name)
        .ok_or_else(|| HostError::new(format!("Unknown ContentType '{name}'")))
}

fn content_list(kind: ContentType) -> HostValue {
    GameHost::handle("arc.struct.Seq", format!("content-list:{kind}"))
}

fn static_name(kind: ContentType, field: &str) -> String {
    use ContentType::*;
    let name = match (kind, field) {
        (UnitCommand, name) => name.strip_suffix("Command").unwrap_or(name),
        (UnitStance, name) => return name.to_ascii_lowercase(),
        (Weather, "snow") => "snowing",
        (Sector, "caldera") => "caldera-erekir",
        (Sector, name) => name,
        (Block, "deepwater") => "deep-water",
        (Block, "water") => "shallow-water",
        (Block, "cryofluid") => "pooled-cryofluid",
        (Block, "slag") => "molten-slag",
        (Block, "craters") => "crater-stone",
        (Block, "charr") => "char",
        (Block, "sand") => "sand-floor",
        (Block, "purbush") => "pur-bush",
        (Block, "yellowCoral") => "yellowcoral",
        (Block, "characterOverlayGray") => "character-overlay",
        (Block, "cruxRuneOverlay") => "rune-overlay-crux",
        (Block, "wallOreThorium") => "ore-wall-thorium",
        (Block, "wallOreBeryllium") => "ore-wall-beryllium",
        (Block, "wallOreGraphite") => "ore-wall-graphite",
        (Block, "wallOreTungsten") => "ore-wall-tungsten",
        (Block, "itemBridge") => "bridge-conveyor",
        (Block, "largeSolarPanel") => "solar-panel-large",
        (Block, "switchBlock") => "switch",
        _ => {
            let mut result = String::new();
            let mut digit = false;
            for ch in field.chars() {
                if ch.is_ascii_uppercase() || (ch.is_ascii_digit() && !digit) {
                    result.push('-');
                }
                digit = ch.is_ascii_digit();
                result.push(ch.to_ascii_lowercase());
            }
            return result;
        }
    };
    name.to_owned()
}

impl GameHost<'_> {
    pub(super) fn command_method(
        &self,
        kind: ContentType,
        id: ContentId,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let world = &self.logic.world;
        let index = id as usize;
        let (content, icon, prefix) = if kind == ContentType::UnitCommand {
            let command = &world.unit_commands[index];
            (&command.mappable, command.get_emoji(), "command")
        } else {
            let stance = &world.unit_stances.all[index];
            (&stance.mappable, stance.get_emoji(), "stance")
        };
        Ok(match (name, args) {
            ("isVanilla", []) => HostValue::Bool(content.is_vanilla()),
            ("isModded", []) => HostValue::Bool(content.is_modded()),
            ("isPatchContent", []) => HostValue::Bool(content.is_patch_content()),
            ("hasErrored", []) => HostValue::Bool(content.has_errored()),
            // Ordinary commands share the generated Icon.icons entry. The
            // ItemUnitStance override wraps the current item's uiIcon instead.
            ("getIcon", []) if kind == ContentType::UnitCommand => {
                HostValue::String(world.unit_commands[index].icon.clone())
            }
            ("getIcon", []) => match world.unit_stances.all[index].as_item() {
                Some(stance) => self.catalog_value(ContentType::Item, stance.item),
                None => HostValue::String(world.unit_stances.all[index].icon.clone()),
            },
            ("getEmoji", []) => HostValue::String(icon.to_string()),
            ("toString", []) if kind == ContentType::UnitCommand => {
                HostValue::String(world.unit_commands[index].to_string())
            }
            ("toString", []) => HostValue::String(world.unit_stances.all[index].to_string()),
            ("localized", []) => {
                if kind == ContentType::UnitStance
                    && let Some(item) = world.unit_stances.all[index].as_item()
                {
                    return Ok(HostValue::String(item.localized(self.bundle, &world.items)));
                }
                let key = format!("{prefix}.{}", content.name);
                HostValue::String(
                    self.bundle
                        .get(&key)
                        .map_or_else(|| format!("???{key}???"), str::to_owned),
                )
            }
            ("isCompatible", [value]) if kind == ContentType::UnitStance => {
                let command = match value {
                    HostValue::Null => None,
                    HostValue::Object(command) if command.class() == "mindustry.ai.UnitCommand" => {
                        Some(&world.unit_commands[Self::parse_content(command)?.1 as usize])
                    }
                    _ => return Err(HostError::new("Expected a UnitCommand or null")),
                };
                HostValue::Bool(world.unit_stances.all[index].is_compatible(command))
            }
            _ => return Err(HostError::new(format!("Unknown {kind} method '{name}'"))),
        })
    }

    pub(super) fn catalog_size(&self, kind: ContentType) -> usize {
        if kind == ContentType::Bullet {
            // BulletType extends Content, not MappableContent. Its registration
            // order belongs to the live CombatWorld, never the name table.
            self.logic.combat.bullet_types.len()
        } else {
            self.registry.count(kind)
        }
    }

    pub(super) fn catalog_value(&self, kind: ContentType, id: ContentId) -> HostValue {
        match kind {
            ContentType::Weather => {
                Self::resource_value(self.logic.weather.definitions[id as usize].reference())
            }
            _ => Self::world_content(&self.logic.world, kind, id),
        }
    }

    pub(super) fn catalog_constant(
        &self,
        kind: ContentType,
        field: &str,
    ) -> Result<HostValue, HostError> {
        let items = match (kind, field) {
            (ContentType::Item, "serpuloItems") => Some(Items::SERPULO_ITEMS),
            (ContentType::Item, "erekirItems") => Some(Items::EREKIR_ITEMS),
            (ContentType::Item, "erekirOnlyItems") => Some(Items::EREKIR_ONLY_ITEMS),
            _ => None,
        };
        if let Some(ids) = items {
            return Ok(HostValue::Array(
                ids.iter().map(|&id| self.catalog_value(kind, id)).collect(),
            ));
        }
        if kind == ContentType::Bullet {
            let Some(bullets) = self.logic.combat.special_bullets else {
                return Ok(HostValue::Null);
            };
            let id = match field {
                "placeholder" => bullets.placeholder,
                "spaceLiquid" => bullets.space_liquid,
                "damageLightning" => bullets.damage_lightning,
                "damageLightningGround" => bullets.damage_lightning_ground,
                "damageLightningAir" => bullets.damage_lightning_air,
                "fireball" => bullets.fireball,
                _ => return Err(HostError::new(format!("Unknown Bullets field '{field}'"))),
            };
            return Ok(Self::content(kind, id));
        }
        let name = static_name(kind, field);
        let id = self
            .registry
            .id(kind, &name)
            .ok_or_else(|| HostError::new(format!("Unknown {kind} content '{name}'")))?;
        Ok(self.catalog_value(kind, id))
    }

    pub(super) fn content_type_field(
        kind: ContentType,
        name: &str,
    ) -> Result<HostValue, HostError> {
        match name {
            "folderName" => Ok(HostValue::String(kind.folder_name().to_owned())),
            "contentClass" => Ok(kind.content_class().map_or(HostValue::Null, |class| {
                HostValue::String(class.java_name().into())
            })),
            _ => Err(HostError::new(format!(
                "Unknown ContentType field '{name}'"
            ))),
        }
    }

    pub(super) fn loader_method(
        &self,
        method: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        Ok(match method {
            "getByID" => {
                let kind = content_type_arg(args, 0)?;
                let id = number_arg(args, 1)? as i32;
                if id < 0 || id as usize >= self.catalog_size(kind) {
                    return Ok(HostValue::Null);
                }
                self.catalog_value(kind, id as ContentId)
            }
            "getByName" => {
                if matches!(args.get(1), Some(HostValue::Null)) {
                    return Ok(HostValue::Null);
                }
                let kind = content_type_arg(args, 0)?;
                let mut name = string_arg(args, 1)?;
                if kind == ContentType::Block
                    && let Some((_, new)) =
                        MOD_CONTENT_NAME_MAP.iter().find(|(old, _)| *old == name)
                {
                    name = new;
                }
                self.registry
                    .id(kind, name)
                    .map_or(HostValue::Null, |id| self.catalog_value(kind, id))
            }
            "byName" => match self.registry.by_name_value(string_arg(args, 0)?) {
                Some(ContentValue::Block(block)) => Self::block_value(&block),
                Some(ContentValue::Other(key)) => self.catalog_value(key.content_type, key.id),
                None => HostValue::Null,
            },
            "getLastAdded" => self.registry.last_added().map_or(HostValue::Null, |key| {
                self.catalog_value(key.content_type, key.id)
            }),
            "getBy" => content_list(content_type_arg(args, 0)?),
            "getNamesBy" => Self::handle(
                "arc.struct.ObjectMap",
                format!("content-names:{}", content_type_arg(args, 0)?),
            ),
            "getContentMap" => HostValue::Array(ContentType::ALL.map(content_list).into()),
            "transformName" => {
                HostValue::String(self.registry.transform_name(string_arg(args, 0)?))
            }
            _ => {
                return Err(HostError::new(format!(
                    "Unknown ContentLoader method '{method}'"
                )));
            }
        })
    }

    pub(super) fn catalog_list_method(
        &self,
        kind: ContentType,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let size = self.catalog_size(kind);
        let index = match name {
            "get" => number_arg(args, 0)? as i32,
            "first" | "peek" if size == 0 => return Err(HostError::new("Array is empty.")),
            "first" => 0,
            "peek" => size as i32 - 1,
            "isEmpty" => return Ok(HostValue::Bool(size == 0)),
            "any" => return Ok(HostValue::Bool(size != 0)),
            "toArray" => {
                return Ok(HostValue::Array(
                    (0..size)
                        .map(|index| self.catalog_value(kind, index as ContentId))
                        .collect(),
                ));
            }
            _ => return Err(HostError::new(format!("Unknown Seq method '{name}'"))),
        };
        if index < 0 || index as usize >= size {
            return Err(HostError::new(format!(
                "index can't be >= size: {index} >= {size}"
            )));
        }
        Ok(self.catalog_value(kind, index as ContentId))
    }

    pub(super) fn catalog_names_method(
        &self,
        kind: ContentType,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let names = self.registry.names(kind);
        Ok(match name {
            "get" => match self.registry.id(kind, string_arg(args, 0)?) {
                Some(id) => self.catalog_value(kind, id),
                None => args.get(1).cloned().unwrap_or(HostValue::Null),
            },
            "containsKey" => {
                HostValue::Bool(self.registry.id(kind, string_arg(args, 0)?).is_some())
            }
            "isEmpty" => HostValue::Bool(names.is_empty()),
            "notEmpty" => HostValue::Bool(!names.is_empty()),
            "__entries" => {
                let mut ordered = ObjectMap::new();
                for (id, name) in names.iter().enumerate() {
                    ordered.put(name.clone(), id as ContentId);
                }
                HostValue::Array(
                    ordered
                        .iter()
                        .map(|(name, id)| {
                            HostValue::Array(vec![
                                HostValue::String(name.clone()),
                                self.catalog_value(kind, *id.unwrap()),
                            ])
                        })
                        .collect(),
                )
            }
            _ => return Err(HostError::new(format!("Unknown ObjectMap method '{name}'"))),
        })
    }
}
