// Source: core/src/mindustry/mod/ContentParser.java (readFields research/postreads)
use super::{
    mods::ContentLoadRun,
    patch_fields::{Field, string},
};
use crate::{
    content::{ContentRegistry, TechNodeId, TechTree, TechTreeContext},
    ctype::{ContentKey, ContentType, ContentValue},
    game::Objective,
    io::json_reader::Jval,
};

// Arc JsonValue.remove("research") takes the first matching child, including
// an explicit JSON null. Only the mod parser may register it on the tech tree.
pub(super) fn take_research(fields: &mut Vec<(String, Jval)>) -> Option<Jval> {
    let index = fields.iter().position(|(name, _)| name.eq_ignore_ascii_case("research"))?;
    Some(fields.remove(index).1)
}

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
        let mut requirements = crate::type_::ItemStackArrayRef::empty();
        let custom = property(&self.value, "requirements")
            .filter(|value| !matches!(value, Jval::Null));
        let custom_requirements = custom.is_some();
        if let Some(value) = custom {
            let mut lookup = registry.clone();
            lookup.set_current_mod(Some(self.run.mod_name.clone()));
            Field::ItemStackArray(&mut requirements).assign(value, &lookup)?;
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
            // ContentParser reads the entire Objective[] before appending it to the node.
            let parsed = objectives.iter()
                .map(|value| parse_objective(value, prefix, registry, &mut warnings))
                .collect::<Result<Vec<_>, _>>()?;
            tree.get_mut(self.node).objectives.extend(parsed);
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
            tree.get_mut(self.node).setup_requirements(requirements, context);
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
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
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
        // ContentLoader.getByName applies the mod rename table only to block lookups.
        let lookup = |candidate: &str| {
            let key = if kind == ContentType::Block {
                crate::io::save_file_reader::MOD_CONTENT_NAME_MAP.iter()
                    .find(|(old, _)| *old == candidate)
                    .map_or(candidate, |(_, new)| *new)
            } else {
                candidate
            };
            registry.id(kind, key)
        };
        if let Some(id) = lookup(name).or_else(|| lookup(&format!("{prefix}-{name}")))
        {
            return Ok(registry.value(ContentKey { content_type: kind, id }));
        }
    }
    Err(format!("Unknown objective content: {name}"))
}
fn parse_objective(
    value: &Jval,
    prefix: &str,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<Objective, String> {
    if let Jval::String(name) = value {
        return Ok(Objective::Research {
            content: find_unlockable(name, prefix, registry, &ContentType::ALL)?,
        });
    }
    let Jval::Object(fields) = value else {
        return Err("Objective must be a content name or an object".into());
    };
    let name = match property(value, "type") {
        Some(value @ (Jval::String(_) | Jval::Number(_) | Jval::Bool(_))) => string(value)?,
        _ => String::new(),
    };
    let class = if name.is_empty() {
        "SectorComplete"
    } else {
        let mut chars = name.chars();
        let simple = chars.next().unwrap().to_uppercase().collect::<String>() + chars.as_str();
        // Class.forName uses binary names for nested Java classes.
        let binary = name.strip_prefix("mindustry.game.Objectives$");
        match super::block_class_map::CLASSES.iter().find(|(key, full)| {
            *key == simple || (binary == Some(*key) && full.starts_with("mindustry.game.Objectives."))
        }) {
            Some((key, _)) => *key,
            None => {
                warnings.push(format!("No type '{name}' found, defaulting to type 'SectorComplete'"));
                "SectorComplete"
            }
        }
    };
    // ContentParser.readFields uses exact Java field names after removing "type".
    let field = |name: &str| {
        fields.iter().find(|(key, _)| key == name).map(|(_, value)| value)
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
    Ok(match class {
        "Research" => Objective::Research {
            content: find_unlockable(&field("content")?, prefix, registry, &unlockable_types)?,
        },
        "Produce" => Objective::Produce {
            content: find_unlockable(&field("content")?, prefix, registry, &unlockable_types)?,
        },
        "SectorComplete" => Objective::SectorComplete {
            preset: typed_reference(ContentType::Sector, &field("preset")?)?,
        },
        "OnSector" => Objective::OnSector {
            preset: typed_reference(ContentType::Sector, &field("preset")?)?,
        },
        "OnPlanet" => Objective::OnPlanet {
            planet: typed_reference(ContentType::Planet, &field("planet")?)?,
        },
        _ => {
            return Err(format!(
                "Objective class '{class}' has no typed constructor"
            ));
        }
    })
}
