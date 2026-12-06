// Source: core/src/mindustry/content/TechTree.java
use crate::{
    ContentId,
    ctype::{ContentKey, ContentRef, ContentType, ContentValue, UnlockableContent},
    game::Objective,
    type_::{ItemStack, ItemStackRef, ItemStackArrayRef},
    ui::styles::Drawable,
};
use std::{
    cell::{Ref, RefCell, RefMut},
    collections::{BTreeSet, HashMap, HashSet},
    hash::{Hash, Hasher},
    rc::Rc,
};

pub type TechNodeId = usize;
pub type ResearchCostMultipliers = Rc<RefCell<HashMap<ContentRef, f32>>>;

/// One original TechNode body; arena movement never changes its object identity.
#[derive(Clone, Debug)]
pub struct TechNodeRef {
    id: TechNodeId,
    body: Rc<RefCell<TechNode>>,
}
impl TechNodeRef {
    fn new(id: TechNodeId, node: TechNode) -> Self {
        Self { id, body: Rc::new(RefCell::new(node)) }
    }
    pub fn id(&self) -> TechNodeId { self.id }
    pub fn borrow(&self) -> Ref<'_, TechNode> { self.body.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, TechNode> { self.body.borrow_mut() }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.body) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.body) }
    /// Java Object's numeric identity hash is runtime-specific; this is the original allocation.
    pub fn identity_hash(&self) -> i32 { self.allocation_id() as i32 }
    pub fn save<C: TechNodeSaveContext + ?Sized>(&self, context: &mut C) {
        let content = self.borrow().content.clone();
        let name = context.save_content_name(&content).to_owned();
        // Java enhanced-for captures this array before callbacks can replace the field.
        let finished = self.borrow().finished_requirements.clone();
        for stack in &finished {
            let key = format!("req-{name}-{}", stack.item_name());
            if context.save_setting_int(&key).unwrap_or(0) != stack.amount() {
                context.save_set_setting_int(&key, stack.amount());
            }
        }
    }
    pub fn reset(&self, context: &mut dyn TechTreeContext) {
        for stack in &self.borrow().finished_requirements { stack.borrow_mut().amount = 0; }
        self.save(context);
    }
}
impl PartialEq for TechNodeRef {
    fn eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.body, &other.body) }
}
impl Eq for TechNodeRef {}
impl Hash for TechNodeRef {
    fn hash<H: Hasher>(&self, state: &mut H) { self.allocation_id().hash(state); }
}
impl crate::arc::structs::object_set::JavaHash for TechNodeRef {
    fn java_hash_code(&self) -> i32 { self.identity_hash() }
}


/// Access to the authoritative content and settings owners; no duplicate progression state is kept here.
pub trait TechTreeContext {
    /// Binds only a new current-loader declaration; retained nodes use their ContentValue directly.
    fn bind_content(&self, key: ContentKey) -> ContentValue;
    fn content(&self, content: &ContentValue) -> &UnlockableContent;
    fn content_mut(&mut self, content: &ContentValue) -> &mut UnlockableContent;
    fn research_requirements(&mut self, content: &ContentValue) -> ItemStackArrayRef;
    fn item_reference(&self, item: ContentId) -> ContentRef;
    fn copper_reference(&self) -> ContentRef;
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

#[derive(Debug)]
pub struct TechNode {
    pub depth: i32,
    pub icon: Option<Drawable>,
    pub name: Option<String>,
    pub requires_unlock: bool,
    pub parent: Option<TechNodeId>,
    pub root_node: Option<TechNodeId>,
    pub research_cost_multipliers: ResearchCostMultipliers,
    pub content: ContentValue,
    pub requirements: ItemStackArrayRef,
    pub finished_requirements: ItemStackArrayRef,
    pub objectives: Vec<Objective>,
    pub children: Vec<TechNodeId>,
    pub planet: Option<ContentId>,
}
impl TechNode {
    pub fn setup_requirements(
        &mut self,
        requirements: ItemStackArrayRef,
        context: &dyn TechTreeContext,
    ) {
        self.requirements = requirements;
        self.finished_requirements = ItemStackArrayRef::new(vec![None; self.requirements.len()]);
        let name = &context.content(&self.content).name;
        for index in 0..self.requirements.len() {
            let item = self.requirements.get(index).unwrap().borrow().item.as_ref().unwrap().clone();
            let key = format!("req-{name}-{}", item.declared_name());
            self.finished_requirements.set(index, Some(ItemStackRef::from_item(item, context.setting_int(&key).unwrap_or(0))));
        }
    }
    pub fn finished_requirements_for(
        content: &ContentValue,
        requirements: &ItemStackArrayRef,
        context: &dyn TechTreeContext,
    ) -> ItemStackArrayRef {
        let name = &context.content(content).name;
        ItemStackArrayRef::from_stacks(requirements.iter().map(|requirement| {
            let item = requirement.borrow().item.as_ref().unwrap().clone();
            let key = format!("req-{name}-{}", item.declared_name());
            ItemStackRef::from_item(item, context.setting_int(&key).unwrap_or(0))
        }).collect())
    }
    pub fn save<C: TechNodeSaveContext + ?Sized>(&self, context: &mut C) {
        let name = context.save_content_name(&self.content).to_owned();
        for stack in &self.finished_requirements {
            let key = format!("req-{name}-{}", stack.item_name());
            if context.save_setting_int(&key).unwrap_or(0) != stack.amount() {
                context.save_set_setting_int(&key, stack.amount());
            }
        }
    }
    pub fn reset(&mut self, context: &mut dyn TechTreeContext) {
        for stack in &self.finished_requirements {
            stack.borrow_mut().amount = 0;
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
    nodes: Vec<Option<TechNodeRef>>,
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
    pub fn original_ref(&self, node: TechNodeId) -> &TechNodeRef {
        self.nodes[node].as_ref().unwrap()
    }
    pub fn reference(&self, node: TechNodeId) -> TechNodeRef {
        self.original_ref(node).clone()
    }
    pub fn get(&self, node: TechNodeId) -> Ref<'_, TechNode> {
        self.original_ref(node).borrow()
    }
    pub fn get_mut(&mut self, node: TechNodeId) -> RefMut<'_, TechNode> {
        self.original_ref(node).borrow_mut()
    }
    /// Borrow the arena owners without increasing any node's reference count.
    pub fn allocated(&self) -> impl Iterator<Item = &TechNodeRef> {
        self.nodes.iter().flatten()
    }
    /// GC supplies the same live-allocation set used to sweep retained content.
    /// Slots become tombstones: IDs are never compacted or reused.
    pub fn sweep_retired(&mut self, reachable: &BTreeSet<usize>) {
        for slot in &mut self.nodes {
            if slot.as_ref().is_some_and(|node| !reachable.contains(&node.allocation_id())) {
                *slot = None;
            }
        }
    }
    pub fn add_node(
        &mut self,
        parent: Option<TechNodeId>,
        content: ContentValue,
        mut requirements: ItemStackArrayRef,
        context: &mut dyn TechTreeContext,
    ) -> TechNodeId {
        let id = self.nodes.len();
        let (depth, root_node, planet, multipliers) = if let Some(parent_id) = parent {
            let mut parent = self.get_mut(parent_id);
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
                // TechNode constructor copies stacks only when multipliers are nonempty.
                requirements = ItemStackRef::copy_all(&requirements, &context.copper_reference());
                for requirement in &requirements {
                    let mut stack = requirement.borrow_mut();
                    stack.amount = (stack.amount as f32
                        * multipliers.get(stack.item.as_ref().unwrap()).copied().unwrap_or(1.0)) as i32;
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
            requirements: ItemStackArrayRef::null(),
            finished_requirements: ItemStackArrayRef::null(),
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
        let node = TechNodeRef::new(id, node);
        let source_content = context.content_mut(&content);
        source_content.tech_node = Some(node.clone());
        source_content.tech_nodes.push(node.clone());
        self.nodes.push(Some(node));
        self.all.push(id);
        id
    }
    pub fn node_values(
        &mut self,
        context: &mut dyn TechTreeContext,
        content: ContentValue,
        requirements: Vec<ItemStack>,
        objectives: Vec<Objective>,
        children: impl FnOnce(&mut Self, &mut dyn TechTreeContext),
    ) -> TechNodeId {
        let requirements = ItemStackArrayRef::from_values(requirements, |item| context.item_reference(item));
        self.node(context, content, requirements, objectives, children)
    }
    pub fn node(
        &mut self,
        context: &mut dyn TechTreeContext,
        content: ContentValue,
        requirements: ItemStackArrayRef,
        objectives: Vec<Objective>,
        children: impl FnOnce(&mut Self, &mut dyn TechTreeContext),
    ) -> TechNodeId {
        let id = self.add_node(self.context, content, requirements, context);
        self.get_mut(id).objectives.extend(objectives);
        if let Some(parent) = self.context {
            let parent_content = self.get(parent).content.key();
            if parent_content.content_type == ContentType::Sector && !self.get(id).objectives.iter().any(|objective|
                matches!(objective, Objective::SectorComplete { preset } if *preset == parent_content.id)) {
                self.get_mut(id).objectives.insert(0, Objective::SectorComplete { preset: parent_content.id });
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
        self.get_mut(id).name = Some(name.into());
        self.get_mut(id).requires_unlock = require_unlock;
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
    pub fn each(&self, node: TechNodeId, visitor: &mut impl FnMut(&TechNodeRef)) {
        visitor(self.original_ref(node));
        let mut index = 0;
        loop {
            let child = self.get(node).children.get(index).copied();
            let Some(child) = child else { break; };
            self.each(child, visitor);
            index += 1;
        }
    }
    pub fn add_database_tab(
        &self,
        node: TechNodeId,
        tab: ContentValue,
        context: &mut dyn TechTreeContext,
    ) {
        self.each(node, &mut |node| {
            let content = node.borrow().content.clone();
            context.content_mut(&content).database_tabs.insert(tab.clone());
        });
    }
    pub fn add_planet(
        &self,
        node: TechNodeId,
        planet: ContentId,
        context: &mut dyn TechTreeContext,
    ) {
        self.each(node, &mut |node| {
            let content = node.borrow().content.clone();
            context
                .content_mut(&content)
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
                .find(|&node| self.get(node).planet == Some(planet))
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
        let parent = self.get(node).parent;
        if let Some(parent) = parent {
            self.get_mut(parent).children.retain(|&id| id != node);
        }
    }
}
