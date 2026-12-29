// Source: core/src/mindustry/mod/ContentParser.java (readFields research/postreads)
use super::{
    mods::ContentLoadRun,
    patch_fields::{Field, string},
};
use crate::{
    content::{ContentRegistry, TechNodeId, TechTree, TechTreeContext},
    ctype::{ContentKey, ContentType, ContentValue},
    game::Objective,
    io::{json_reader::Jval, save_file_reader::MOD_CONTENT_NAME_MAP},
};

pub(crate) struct PendingResearch {
    pub run: ContentLoadRun,
    pub content: ContentValue,
    pub value: Jval,
}

pub(crate) struct ResearchNode {
    pub pending: PendingResearch,
    pub node: TechNodeId,
    parent: Option<String>,
    custom_requirements: bool,
}

impl PendingResearch {
    pub fn declare(
        self,
        tree: &mut TechTree,
        context: &mut dyn TechTreeContext,
        registry: &ContentRegistry,
    ) -> Result<ResearchNode, String> {
        let parent = match &self.value {
            Jval::String(name) => Some(name.clone()),
            _ => scalar(&self.value, "parent").map(string).transpose()?,
        };
        // A null ItemStack[] defers to researchRequirements() in postreads;
        // an explicit [] keeps the node free.
        let mut requirements = None;
        if let Some(value) = property(&self.value, "requirements") {
            let mut lookup = registry.clone();
            lookup.set_current_mod(Some(self.run.mod_name.clone()));
            Field::OptionalItemStacks(&mut requirements).assign(value, &lookup)?;
        }
        if let Some(previous) = tree
            .all
            .iter()
            .copied()
            .find(|&node| tree.get(node).content == self.content)
        {
            tree.remove(previous);
        }
        let custom_requirements = requirements.is_some();
        let node = tree.add_node(
            None,
            self.content.clone(),
            requirements.unwrap_or_default(),
            context,
        );
        Ok(ResearchNode {
            pending: self,
            node,
            parent,
            custom_requirements,
        })
    }
}

impl ResearchNode {
    pub fn finish(
        &self,
        tree: &mut TechTree,
        context: &mut dyn TechTreeContext,
        registry: &ContentRegistry,
    ) -> Result<Vec<String>, String> {
        let mut warnings = Vec::new();
        let value = &self.pending.value;
        let prefix = &self.pending.run.mod_name;
        if let Some(objectives) = property(value, "objectives") {
            let Jval::Array(objectives) = objectives else {
                return Err("Research objectives must be an array".into());
            };
            for objective in objectives {
                tree.get_mut(self.node)
                    .objectives
                    .push(parse_objective(objective, prefix, registry)?);
            }
        }
        if matches!(
            self.pending.content.key().content_type,
            ContentType::Item | ContentType::Liquid
        ) {
            let objective = Objective::Produce {
                content: self.pending.content.clone(),
            };
            if !tree.get(self.node).objectives.contains(&objective) {
                tree.get_mut(self.node).objectives.push(objective);
            }
        }
        if !self.custom_requirements {
            let requirements = context.research_requirements(&self.pending.content);
            tree.get_mut(self.node)
                .setup_requirements(requirements, context);
        }
        if let Some(planet) = property(value, "planet") {
            let name = string(planet)?;
            tree.get_mut(self.node).planet = Some(
                locate(ContentType::Planet, &name, prefix, registry)
                    .ok_or_else(|| format!("Unknown planet content '{name}'"))?,
            );
        }
        if flag(value, "root") {
            let name = match scalar(value, "name") {
                Some(value) => string(value)?,
                None => context.content_name(&self.pending.content).to_owned(),
            };
            tree.get_mut(self.node).name = Some(name);
            tree.get_mut(self.node).requires_unlock = flag(value, "requiresUnlock");
            tree.roots.push(self.node);
        } else if let Some(parent_name) = &self.parent {
            let mod_name = format!("{prefix}-{parent_name}");
            let renamed = crate::io::save_file_reader::map_fallback(parent_name);
            let parent = tree.all.iter().copied().find(|&id| {
                let name = context.content_name(&tree.get(id).content);
                name == parent_name || name == mod_name || name == renamed
            });
            if let Some(parent) = parent {
                if !tree.get(parent).children.contains(&self.node) {
                    tree.get_mut(parent).children.push(self.node);
                }
                let planet = tree.get(parent).planet;
                // The source reparents an already-created rootless node here;
                // it does not rerun constructor depth/multiplier inheritance.
                let node = tree.get_mut(self.node);
                node.parent = Some(parent);
                node.planet = planet;
            } else {
                warnings.push(format!("Content '{parent_name}' isn't in the tech tree, but '{}' requires it to be researched.", context.content_name(&self.pending.content)));
            }
        } else {
            warnings.push(format!(
                "{} is not a root node, and does not have a `parent: ` property. Ignoring.",
                context.content_name(&self.pending.content)
            ));
        }
        Ok(warnings)
    }
}

fn property<'a>(value: &'a Jval, name: &str) -> Option<&'a Jval> {
    match value {
        Jval::Object(fields) => fields
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value),
        _ => None,
    }
}

// Arc JsonValue.getString/getBoolean with a default ignore null and containers.
fn scalar<'a>(value: &'a Jval, name: &str) -> Option<&'a Jval> {
    property(value, name).filter(|v| matches!(v, Jval::String(_) | Jval::Number(_) | Jval::Bool(_)))
}

fn flag(value: &Jval, name: &str) -> bool {
    match property(value, name) {
        Some(Jval::Bool(value)) => *value,
        Some(Jval::String(value)) => value.eq_ignore_ascii_case("true"),
        Some(Jval::Number(value)) => value.as_f64() != Some(0.0),
        _ => false,
    }
}

// ContentParser.locate checks the global name before the mod namespace.
fn locate(
    kind: ContentType,
    name: &str,
    prefix: &str,
    registry: &ContentRegistry,
) -> Option<crate::ContentId> {
    let get_by_name = |name: &str| {
        let name = if kind == ContentType::Block {
            MOD_CONTENT_NAME_MAP
                .iter()
                .find(|(old, _)| *old == name)
                .map_or(name, |(_, new)| *new)
        } else {
            name
        };
        registry.id(kind, name)
    };
    get_by_name(name).or_else(|| get_by_name(&format!("{prefix}-{name}")))
}
fn find_unlockable(
    name: &str,
    prefix: &str,
    registry: &ContentRegistry,
    types: &[ContentType],
) -> Result<ContentValue, String> {
    for &kind in types {
        if !matches!(
            kind,
            ContentType::Item
                | ContentType::Block
                | ContentType::Liquid
                | ContentType::Status
                | ContentType::Unit
                | ContentType::Weather
                | ContentType::Sector
                | ContentType::Planet
                | ContentType::Team
        ) {
            continue;
        }
        if let Some(id) = locate(kind, name, prefix, registry) {
            return Ok(if kind == ContentType::Block {
                ContentValue::Block(registry.block_reference(id))
            } else {
                ContentValue::Other(ContentKey {
                    content_type: kind,
                    id,
                })
            });
        }
    }
    Err(format!("Unknown objective content: {name}"))
}
fn parse_objective(
    value: &Jval,
    prefix: &str,
    registry: &ContentRegistry,
) -> Result<Objective, String> {
    if let Jval::String(name) = value {
        // String objectives use locateAny, not the five-type search for
        // an explicit Research.content or Produce.content field.
        return Ok(Objective::Research {
            content: find_unlockable(name, prefix, registry, &ContentType::ALL)?,
        });
    }
    let Jval::Object(fields) = value else {
        return Err("Objective must be a content name or an object".into());
    };
    let class = scalar(value, "type")
        .map(string)
        .transpose()?
        .unwrap_or_else(|| "SectorComplete".into());
    // readFields assigns exact field names in input order, unlike JsonValue.get.
    let field = |name: &str| {
        fields
            .iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
            .ok_or_else(|| format!("{class}.{name} cannot be null"))
            .and_then(string)
    };
    let unlockable_types = [
        ContentType::Block,
        ContentType::Item,
        ContentType::Unit,
        ContentType::Liquid,
        ContentType::Planet,
    ];
    let typed_reference = |kind, name: &str| {
        registry
            // Concrete Content fields, unlike UnlockableContent, prefer the mod.
            .id(kind, &format!("{prefix}-{name}"))
            .or_else(|| registry.id(kind, name))
            .ok_or_else(|| format!("Unknown {kind} content '{name}'"))
    };
    Ok(match class.as_str() {
        "Research" | "research" => Objective::Research {
            content: find_unlockable(&field("content")?, prefix, registry, &unlockable_types)?,
        },
        "Produce" | "produce" => Objective::Produce {
            content: find_unlockable(&field("content")?, prefix, registry, &unlockable_types)?,
        },
        "" | "SectorComplete" | "sectorComplete" => Objective::SectorComplete {
            preset: typed_reference(ContentType::Sector, &field("preset")?)?,
        },
        "OnSector" | "onSector" => Objective::OnSector {
            preset: typed_reference(ContentType::Sector, &field("preset")?)?,
        },
        "OnPlanet" | "onPlanet" => Objective::OnPlanet {
            planet: typed_reference(ContentType::Planet, &field("planet")?)?,
        },
        _ => {
            return Err(format!(
                "Objective class '{class}' has no typed constructor"
            ));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::{graphics::Color, settings::Settings},
        content::{Planets, SectorPresets, runtime_context::RuntimeTechContext},
        core::World,
        entities::UnitWorld,
        io::json_reader::parse_document,
        type_::{Item, ItemStack},
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn objective_shorthand_and_typed_fields_follow_their_own_lookup_order() {
        let mut registry = ContentRegistry::new();
        let sector = registry.register(ContentType::Sector, "onset").unwrap();
        let local = registry
            .register(ContentType::Sector, "test-onset")
            .unwrap();
        let item = registry.register(ContentType::Item, "water").unwrap();
        registry.register(ContentType::Item, "test-water").unwrap();
        let id = registry
            .register(ContentType::Block, "shallow-water")
            .unwrap();
        let block = Block::new(id, "shallow-water").reference();
        registry.bind_block(block.clone());
        let parse = |text| parse_objective(&parse_document(text).unwrap(), "test", &registry);
        let content = |content_type, id| ContentValue::Other(ContentKey { content_type, id });
        assert_eq!(
            parse(r#""onset""#).unwrap(),
            Objective::Research {
                content: content(ContentType::Sector, sector)
            }
        );
        assert_eq!(
            parse(r#"{"type":"","preset":"onset"}"#).unwrap(),
            Objective::SectorComplete { preset: local }
        );
        assert!(parse(r#"{"type":"research","content":"onset"}"#).is_err());
        assert_eq!(
            parse(r#""water""#).unwrap(),
            Objective::Research {
                content: content(ContentType::Item, item)
            }
        );
        assert_eq!(
            parse(r#"{"type":"produce","content":"water"}"#).unwrap(),
            Objective::Produce {
                content: ContentValue::Block(block)
            }
        );
    }

    #[test]
    fn postread_restores_default_cost_and_progress_for_null_but_not_empty_requirements() {
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "test-beacon");
        let copper = registry.register(ContentType::Item, "copper").unwrap();
        block.research_cost = Some(vec![ItemStack::new(copper, 90)]);
        let reference = blocks.declare(block, BlockClass::Block);
        let mut world = World::new(blocks, 1, 0);
        world.items.push(Item::new(copper, "copper", Color::WHITE));
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let mut context = RuntimeTechContext {
            world: &mut world,
            units: &mut units,
            weathers: &mut [],
            planets: &mut Planets { all: vec![] },
            presets: &mut SectorPresets {
                all: vec![],
                submissions: Default::default(),
            },
            settings: &mut Settings::new(),
            bundle: None,
        };
        context.set_setting_int("req-test-beacon-copper", 12);
        for (text, cost, finished) in [
            (
                r#"{"Root":1,"name":null,"requiresUnlock":null,"requirements":null}"#,
                vec![ItemStack::new(copper, 90)],
                vec![ItemStack::new(copper, 12)],
            ),
            (r#"{"root":true,"requirements":[]}"#, vec![], vec![]),
        ] {
            let mut tree = TechTree::new();
            let pending = PendingResearch {
                run: ContentLoadRun {
                    mod_name: "test".into(),
                    content_type: ContentType::Block,
                    file: "beacon.json".into(),
                },
                content: ContentValue::Block(reference.clone()),
                value: parse_document(text).unwrap(),
            };
            let node = pending.declare(&mut tree, &mut context, &registry).unwrap();
            node.finish(&mut tree, &mut context, &registry).unwrap();
            assert_eq!(tree.roots, [node.node]);
            assert_eq!(tree.get(node.node).name.as_deref(), Some("test-beacon"));
            assert!(!tree.get(node.node).requires_unlock);
            assert_eq!(tree.get(node.node).requirements, cost);
            assert_eq!(tree.get(node.node).finished_requirements, finished);
        }
    }
}
