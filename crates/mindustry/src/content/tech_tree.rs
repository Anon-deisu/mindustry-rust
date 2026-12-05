// Source: core/src/mindustry/content/TechTree.java
use crate::{
    ContentId,
    ctype::{ContentKey, ContentType, ContentValue, UnlockableContent},
    game::Objective,
    type_::ItemStack,
    ui::styles::Drawable,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

pub type TechNodeId = usize;
pub type ResearchCostMultipliers = Rc<RefCell<HashMap<ContentId, f32>>>;

/// Access to the authoritative content and settings owners; no duplicate progression state is kept here.
pub trait TechTreeContext {
    /// Binds only a new current-loader declaration; retained nodes use their ContentValue directly.
    fn bind_content(&self, key: ContentKey) -> ContentValue;
    fn content(&self, content: &ContentValue) -> &UnlockableContent;
    fn content_mut(&mut self, content: &ContentValue) -> &mut UnlockableContent;
    fn research_requirements(&mut self, content: &ContentValue) -> Vec<ItemStack>;
    fn dependencies(&mut self, content: &ContentValue) -> Vec<ContentValue>;
    fn item_name(&self, item: ContentId) -> &str;
    fn setting_int(&self, key: &str) -> Option<i32>;
    fn set_setting_int(&mut self, key: &str, value: i32);
    fn localized(&self, key: &str) -> Option<&str>;
}

/// Saving finished requirements reads content and mutates only Settings.
pub trait TechNodeSaveContext {
    fn save_content_name(&self, content: &ContentValue) -> &str;
    fn save_item_name(&self, item: ContentId) -> &str;
    fn save_setting_int(&self, key: &str) -> Option<i32>;
    fn save_set_setting_int(&mut self, key: &str, value: i32);
}

impl<T: TechTreeContext + ?Sized> TechNodeSaveContext for T {
    fn save_content_name(&self, content: &ContentValue) -> &str {
        &self.content(content).name
    }
    fn save_item_name(&self, item: ContentId) -> &str {
        self.item_name(item)
    }
    fn save_setting_int(&self, key: &str) -> Option<i32> {
        self.setting_int(key)
    }
    fn save_set_setting_int(&mut self, key: &str, value: i32) {
        self.set_setting_int(key, value);
    }
}

#[derive(Clone, Debug)]
pub struct TechNode {
    pub depth: i32,
    pub icon: Option<Drawable>,
    pub name: Option<String>,
    pub requires_unlock: bool,
    pub parent: Option<TechNodeId>,
    pub root_node: Option<TechNodeId>,
    pub research_cost_multipliers: ResearchCostMultipliers,
    pub content: ContentValue,
    pub requirements: Vec<ItemStack>,
    pub finished_requirements: Vec<ItemStack>,
    pub objectives: Vec<Objective>,
    pub children: Vec<TechNodeId>,
    pub planet: Option<ContentId>,
}
impl TechNode {
    pub fn setup_requirements(
        &mut self,
        requirements: Vec<ItemStack>,
        context: &dyn TechTreeContext,
    ) {
        let name = &context.content(&self.content).name;
        self.finished_requirements = requirements
            .iter()
            .map(|requirement| {
                let key = format!("req-{name}-{}", context.item_name(requirement.item));
                ItemStack::new(requirement.item, context.setting_int(&key).unwrap_or(0))
            })
            .collect();
        self.requirements = requirements;
    }
    pub fn save<C: TechNodeSaveContext + ?Sized>(&self, context: &mut C) {
        let name = context.save_content_name(&self.content).to_owned();
        for stack in &self.finished_requirements {
            let key = format!("req-{name}-{}", context.save_item_name(stack.item));
            if context.save_setting_int(&key).unwrap_or(0) != stack.amount {
                context.save_set_setting_int(&key, stack.amount);
            }
        }
    }
    pub fn reset(&mut self, context: &mut dyn TechTreeContext) {
        for stack in &mut self.finished_requirements {
            stack.amount = 0;
        }
        self.save(context);
    }
    pub fn localized_name(&self, context: &dyn TechTreeContext) -> Option<String> {
        let key = format!("techtree.{}", self.name.as_deref().unwrap_or("null"));
        context
            .localized(&key)
            .map(str::to_owned)
            .or_else(|| self.name.clone())
    }
    pub fn icon(&self, context: &dyn TechTreeContext) -> Option<Drawable> {
        self.icon.clone().or_else(|| {
            context
                .content(&self.content)
                .ui_icon
                .clone()
                .map(Drawable::Region)
        })
    }
}

/// Arena identities retain Java object identity even after a node is removed from `all`.
#[derive(Clone, Debug, Default)]
pub struct TechTree {
    context: Option<TechNodeId>,
    nodes: Vec<TechNode>,
    pub all: Vec<TechNodeId>,
    pub roots: Vec<TechNodeId>,
}
impl TechTree {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn context(&self) -> Option<TechNodeId> {
        self.context
    }
    pub fn get(&self, node: TechNodeId) -> &TechNode {
        &self.nodes[node]
    }
    pub fn get_mut(&mut self, node: TechNodeId) -> &mut TechNode {
        &mut self.nodes[node]
    }
    pub fn add_node(
        &mut self,
        parent: Option<TechNodeId>,
        content: ContentValue,
        mut requirements: Vec<ItemStack>,
        context: &mut dyn TechTreeContext,
    ) -> TechNodeId {
        let id = self.nodes.len();
        let (depth, root_node, planet, multipliers) = if let Some(parent_id) = parent {
            let parent = &mut self.nodes[parent_id];
            parent.children.push(id);
            (
                parent.depth + 1,
                Some(parent.root_node.unwrap_or(parent_id)),
                parent.planet,
                parent.research_cost_multipliers.clone(),
            )
        } else {
            (0, None, None, Rc::new(RefCell::new(HashMap::new())))
        };
        {
            let multipliers = multipliers.borrow();
            if !multipliers.is_empty() {
                for requirement in &mut requirements {
                    requirement.amount = (requirement.amount as f32
                        * multipliers.get(&requirement.item).copied().unwrap_or(1.0))
                        as i32;
                }
            }
        }
        let mut node = TechNode {
            depth,
            icon: None,
            name: None,
            requires_unlock: false,
            parent,
            root_node,
            research_cost_multipliers: multipliers,
            content: content.clone(),
            requirements: Vec::new(),
            finished_requirements: Vec::new(),
            objectives: Vec::new(),
            children: Vec::new(),
            planet,
        };
        node.setup_requirements(requirements, context);
        let mut used = HashSet::new();
        for dependency in context.dependencies(&content) {
            if used.insert(dependency.clone()) {
                node.objectives.push(Objective::Research {
                    content: dependency,
                });
            }
        }
        let source_content = context.content_mut(&content);
        source_content.tech_node = Some(id);
        source_content.tech_nodes.push(id);
        self.nodes.push(node);
        self.all.push(id);
        id
    }
    pub fn node(
        &mut self,
        context: &mut dyn TechTreeContext,
        content: ContentValue,
        requirements: Vec<ItemStack>,
        objectives: Vec<Objective>,
        children: impl FnOnce(&mut Self, &mut dyn TechTreeContext),
    ) -> TechNodeId {
        let id = self.add_node(self.context, content, requirements, context);
        self.nodes[id].objectives.extend(objectives);
        if let Some(parent) = self.context {
            let parent_content = self.nodes[parent].content.key();
            if parent_content.content_type == ContentType::Sector && !self.nodes[id].objectives.iter().any(|objective|
                matches!(objective, Objective::SectorComplete { preset } if *preset == parent_content.id)) {
                self.nodes[id].objectives.insert(0, Objective::SectorComplete { preset: parent_content.id });
            }
        }
        let previous = self.context;
        self.context = Some(id);
        children(self, context);
        self.context = previous;
        id
    }
    pub fn node_default(
        &mut self,
        context: &mut dyn TechTreeContext,
        content: ContentValue,
        children: impl FnOnce(&mut Self, &mut dyn TechTreeContext),
    ) -> TechNodeId {
        let requirements = context.research_requirements(&content);
        self.node(context, content, requirements, Vec::new(), children)
    }
    pub fn node_objectives(
        &mut self,
        context: &mut dyn TechTreeContext,
        content: ContentValue,
        objectives: Vec<Objective>,
        children: impl FnOnce(&mut Self, &mut dyn TechTreeContext),
    ) -> TechNodeId {
        let requirements = context.research_requirements(&content);
        self.node(context, content, requirements, objectives, children)
    }
    pub fn node_root(
        &mut self,
        context: &mut dyn TechTreeContext,
        name: impl Into<String>,
        content: ContentValue,
        require_unlock: bool,
        children: impl FnOnce(&mut Self, &mut dyn TechTreeContext),
    ) -> TechNodeId {
        let id = self.node_default(context, content, children);
        self.nodes[id].name = Some(name.into());
        self.nodes[id].requires_unlock = require_unlock;
        self.roots.push(id);
        id
    }
    pub fn node_produce(
        &mut self,
        context: &mut dyn TechTreeContext,
        content: ContentValue,
        mut objectives: Vec<Objective>,
        children: impl FnOnce(&mut Self, &mut dyn TechTreeContext),
    ) -> TechNodeId {
        objectives.push(Objective::Produce { content: content.clone() });
        let requirements = context.research_requirements(&content);
        self.node(context, content, requirements, objectives, children)
    }
    pub fn each(&self, node: TechNodeId, visitor: &mut impl FnMut(&TechNode)) {
        visitor(&self.nodes[node]);
        for &child in &self.nodes[node].children {
            self.each(child, visitor);
        }
    }
    pub fn add_database_tab(
        &self,
        node: TechNodeId,
        tab: ContentValue,
        context: &mut dyn TechTreeContext,
    ) {
        self.each(node, &mut |node| {
            context.content_mut(&node.content).database_tabs.insert(tab.clone());
        });
    }
    pub fn add_planet(
        &self,
        node: TechNodeId,
        planet: ContentId,
        context: &mut dyn TechTreeContext,
    ) {
        self.each(node, &mut |node| {
            context
                .content_mut(&node.content)
                .shown_planets
                .insert(planet);
        });
    }
    /// Source: Planet.init technology-root resolution and automatic content association.
    pub fn initialize_planet(
        &self,
        planet: ContentId,
        assigned_root: Option<TechNodeId>,
        auto_assign_planet: bool,
        context: &mut dyn TechTreeContext,
    ) -> Option<TechNodeId> {
        let root = assigned_root.or_else(|| {
            self.roots
                .iter()
                .copied()
                .find(|&node| self.nodes[node].planet == Some(planet))
        });
        if let Some(root) = root.filter(|_| auto_assign_planet) {
            self.add_database_tab(
                root,
                ContentValue::Other(ContentKey {
                    content_type: ContentType::Planet,
                    id: planet,
                }),
                context,
            );
            self.add_planet(root, planet, context);
        }
        root
    }
    pub fn remove(&mut self, node: TechNodeId) {
        self.all.retain(|&id| id != node);
        if let Some(parent) = self.nodes[node].parent {
            self.nodes[parent].children.retain(|&id| id != node);
        }
    }
}
