// Source: core/src/mindustry/mod/ContentParser.java (readFields research/postreads)
use super::{
    mods::ContentLoadRun,
    patch_fields::{Field, string},
};
use crate::{
    content::{ContentRegistry, TechNode, TechNodeId, TechTree, TechTreeContext},
    ctype::{ContentKey, ContentType, ContentValue},
    game::Objective,
    io::json_reader::Jval,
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
            Jval::Object(_) => property(&self.value, "parent")
                .filter(|value| !matches!(value, Jval::Null))
                .map(string)
                .transpose()?,
            _ => return Err("Research must be a parent name or an object".into()),
        };
        let mut requirements = Vec::new();
        let custom_requirements = property(&self.value, "requirements").is_some();
        if let Some(value) = property(&self.value, "requirements") {
            let mut lookup = registry.clone();
            lookup.set_current_mod(Some(self.run.mod_name.clone()));
            Field::ItemStacks(&mut requirements).assign(value, &lookup)?;
        }
        if let Some(previous) = tree
            .all
            .iter()
            .copied()
            .find(|&node| tree.get(node).content == self.content)
        {
            tree.remove(previous);
        }
        let node = tree.add_node(None, self.content.clone(), requirements, context);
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
                let objective = parse_objective(objective, prefix, registry)?;
                tree.get_mut(self.node).objectives.push(objective);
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
            let content = tree.get(self.node).content.clone();
            let finished_requirements =
                TechNode::finished_requirements_for(&content, &requirements, context);
            let mut node = tree.get_mut(self.node);
            node.finished_requirements = finished_requirements;
            node.requirements = requirements;
        }
        if let Some(planet) = property(value, "planet") {
            tree.get_mut(self.node).planet = Some(find(
                ContentType::Planet,
                &string(planet)?,
                prefix,
                registry,
            )?);
        }
        let mut root = false;
        if let Some(value) = property(value, "root") {
            Field::Bool(&mut root).assign(value, registry)?;
        }
        if root {
            let name = match property(value, "name") {
                Some(value) => string(value)?,
                None => context.content(&self.pending.content).name.clone(),
            };
            let mut requires_unlock = false;
            if let Some(value) = property(value, "requiresUnlock") {
                Field::Bool(&mut requires_unlock).assign(value, registry)?;
            }
            tree.get_mut(self.node).name = Some(name);
            tree.get_mut(self.node).requires_unlock = requires_unlock;
            tree.roots.push(self.node);
        } else if let Some(parent_name) = &self.parent {
            let mod_name = format!("{prefix}-{parent_name}");
            let renamed = crate::io::save_file_reader::map_fallback(parent_name);
            let parent = tree.all.iter().copied().find(|&id| {
                let content = tree.get(id).content.clone();
                let name = &context.content(&content).name;
                name == parent_name || name == &mod_name || name == renamed
            });
            if let Some(parent) = parent {
                if !tree.get(parent).children.contains(&self.node) {
                    tree.get_mut(parent).children.push(self.node);
                }
                let planet = tree.get(parent).planet;
                // The source reparents an already-created rootless node here;
                // it does not rerun constructor depth/multiplier inheritance.
                let mut node = tree.get_mut(self.node);
                node.parent = Some(parent);
                node.planet = planet;
            } else {
                warnings.push(format!("Content '{parent_name}' isn't in the tech tree, but '{}' requires it to be researched.", context.content(&self.pending.content).name));
            }
        } else {
            warnings.push(format!(
                "{} is not a root node, and does not have a `parent: ` property. Ignoring.",
                context.content(&self.pending.content).name
            ));
        }
        Ok(warnings)
    }
}

fn property<'a>(value: &'a Jval, name: &str) -> Option<&'a Jval> {
    match value {
        Jval::Object(fields) => fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value),
        _ => None,
    }
}
fn find(
    kind: ContentType,
    name: &str,
    prefix: &str,
    registry: &ContentRegistry,
) -> Result<crate::ContentId, String> {
    registry
        .id(kind, name)
        .or_else(|| registry.id(kind, &format!("{prefix}-{name}")))
        .ok_or_else(|| format!("Unknown {kind} content '{name}'"))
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
        if let Some(id) = registry
            .id(kind, name)
            .or_else(|| registry.id(kind, &format!("{prefix}-{name}")))
        {
            return Ok(if kind == ContentType::Block {
                ContentValue::Block(registry.block_reference(id))
            } else if kind == ContentType::Weather {
                ContentValue::Weather(registry.weather_reference(id))
            } else if kind == ContentType::Team {
                ContentValue::TeamEntry(registry.team_entry_reference(id))
            } else if kind == ContentType::Unit {
                ContentValue::Unit(registry.unit_reference(id))
            } else {
                ContentValue::Other(ContentKey { content_type: kind, id })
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
        return Ok(Objective::Research {
            content: find_unlockable(name, prefix, registry, &ContentType::ALL)?,
        });
    }
    let Jval::Object(_) = value else {
        return Err("Objective must be a content name or an object".into());
    };
    let class = property(value, "type")
        .map(string)
        .transpose()?
        .unwrap_or_else(|| "SectorComplete".into());
    let field = |name| {
        property(value, name)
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
        "SectorComplete" | "sectorComplete" => Objective::SectorComplete {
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
