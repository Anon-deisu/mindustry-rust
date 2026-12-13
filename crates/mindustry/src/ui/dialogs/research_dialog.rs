// Source: core/src/mindustry/ui/dialogs/ResearchDialog.java
use crate::{
    ContentId,
    arc::{
        events::EventListener, graphics::Color, settings::Settings,
        scene::ui::{
            scroll_pane::{DrawableMetrics, ScrollPane},
            text_field::TextFieldInput,
        },
        structs::{JavaHash, ObjectMap},
    },
    content::{
        ContentRegistry, Planets, SectorPresets,
        tech_tree::{TechNode, TechNodeId, TechNodeRef, TechTree},
    },
    core::{Logic, World, simulation_events::SimulationEvents},
    ctype::{ContentType, ContentValue, RuntimeUnlockContext, UnlockableContent},
    entities::{UnitWorld, application_tasks::ApplicationTask},
    game::{Objective, ObjectiveContext, event_type::UnlockEvent},
    graphics::draw::{DrawList, FontKind, align},
    input::Key,
    type_::{ItemRef, ItemSeq, ItemStore, Sector, SectorId, SectorRef},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, lerp_color, rgba},
        fonts::{ContentIconSource, icon_code},
        menu_builder::{MenuAssetSource, PaneGesture, pane_bounds},
        layout::{
            branch_tree_layout::{BranchTreeLayout, TreeLocation},
            tree_layout::{Tree, TreeLayout, TreeNode},
        },
    },
};
use std::{cell::Cell, io, rc::Rc, time::Instant};

/// A borrow of application-owned campaign state, shared by the planet and research dialogs.
pub struct CampaignView<'a> {
    pub logic: &'a Logic,
    pub planets: &'a Planets,
    pub presets: &'a SectorPresets,
    pub tree: &'a TechTree,
    pub bundle: &'a Bundle,
}
pub fn campaign_content<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    weathers: &'a [crate::type_::Weather],
    planets: &'a Planets,
    presets: &'a SectorPresets,
    content: &ContentValue,
) -> &'a UnlockableContent {
    let key = match content {
        ContentValue::Item(reference) => return &world.items.resolve(reference).unlockable,
        ContentValue::Liquid(reference) => return &world.liquids.resolve(reference).unlockable,
        ContentValue::Status(reference) => return &units.status_effects.resolve(reference).unlockable,
        ContentValue::Block(reference) => return &world.resolve_block(reference).content,
        ContentValue::Weather(reference) => return &crate::type_::Weather::resolve(weathers, reference).unlockable,
        ContentValue::TeamEntry(reference) => return &world.team_entries.resolve(reference).unlockable,
        ContentValue::Unit(reference) => return &units.resolve_unit_type(reference).unlockable,
        ContentValue::Other(key) => key,
    };
    match key.content_type {
        ContentType::Item => &world.items[key.id as usize].unlockable,
        ContentType::Liquid => &world.liquids[key.id as usize].unlockable,
        ContentType::Status => &units.status_effects[key.id as usize].unlockable,
        ContentType::Weather => &weathers[key.id as usize].unlockable,
        ContentType::Sector => &presets.all[key.id as usize].unlockable,
        ContentType::Planet => &planets.all[key.id as usize].unlockable,
        _ => panic!("Campaign tree content is not unlockable: {key:?}"),
    }
}
impl CampaignView<'_> {
    pub fn content(&self, content: &ContentValue) -> &UnlockableContent {
        campaign_content(
            &self.logic.world,
            &self.logic.units,
            &self.logic.weather.definitions,
            self.planets,
            self.presets,
            content,
        )
    }
    pub fn sector(&self, key: SectorId) -> std::cell::Ref<'_, Sector> {
        self.planets.all[key.planet as usize].sectors[key.id as usize].borrow()
    }
    pub fn unlocked(&self, content: &ContentValue) -> bool {
        self.content(content).unlocked_now_host_rules(
            true,
            self.logic.network_client,
            &self.logic.state.rules.borrow().researched,
        )
    }
    pub fn live_core(&self) -> Option<&crate::world::modules::ItemModule> {
        self.logic
            .state
            .teams
            .get(self.logic.player_team)
            .and_then(|team| team.core())
            .map(|reference| {
                self.logic
                    .world
                    .resolve_building_ref(&self.logic.units, reference, None)
            })
            .and_then(|core| core.items.as_ref())
    }
    pub fn sector_items(&self, sector: &Sector) -> ItemSeq {
        sector.items(
            &self.logic.state,
            self.logic.network_client,
            &self.logic.world.items,
            self.live_core(),
        )
    }
    fn research_inventory(&self, root: TechNodeId) -> ResearchInventory {
        let node_planet = self.tree.get(root).planet;
        let mut roots: Vec<_> = self
            .planets
            .all
            .iter()
            .filter(|planet| planet.tech_tree == Some(root) || node_planet == Some(planet.id()))
            .collect();
        // ResearchDialog.rebuildItems uses Serpulo for a root with no associated planet.
        if roots.is_empty() {
            roots.push(&self.planets.all[Planets::SERPULO as usize]);
        }
        let logic = self.logic;
        let live_core = research_core(logic)
            .and_then(|core| logic.world.resolve_building_ref(&logic.units, core, None).items.as_ref());
        let mut cache = ObjectMap::new();
        let mut total = ItemSeq::new(logic.world.items.len());
        for planet in roots {
            for reference in &planet.sectors {
                let sector = reference.borrow();
                if sector.has_base(&logic.state) && !sector.is_frozen(&logic.state, logic.network_client) {
                    let items = sector.items(&logic.state, logic.network_client, &logic.world.items, live_core);
                    items.each(&logic.world.items, |item, amount| {
                        total.add(logic.world.items.resolve(&item).id(), amount.max(0));
                    });
                    cache.put(reference.clone(), items);
                }
            }
        }
        ResearchInventory { cache, total }
    }
    pub fn node_unlocked(&self, node: TechNodeId) -> bool {
        let content = self.tree.get(node).content.clone();
        self.unlocked(&content)
    }
    pub fn node_selectable(&self, node: TechNodeId) -> bool {
        if self.node_unlocked(node) {
            return true;
        }
        let count = self.tree.get(node).objectives.len();
        (0..count).all(|index| {
            let objective = self.tree.get(node).objectives[index].clone();
            objective.complete(self)
        })
    }
    fn can_research(&self, node: TechNodeId) -> bool {
        // Both click paths require a locked node. View.canSpend accepts that
        // node even when every unfinished stack is temporarily out of stock.
        !self.logic.network_client && !self.node_unlocked(node) && self.node_selectable(node)
    }
}
impl ObjectiveContext for CampaignView<'_> {
    fn unlocked_host(&self, content: &ContentValue) -> bool {
        self.unlocked(content)
    }
    fn research_parent(&self, content: &ContentValue) -> Option<ContentValue> {
        self.content(content)
            .tech_node
            .as_ref()
            .and_then(|node| node.borrow().parent)
            .map(|parent| self.tree.get(parent).content.clone())
    }
    fn content_localized_name(&self, content: &ContentValue) -> &str {
        &self.content(content).localized_name
    }
    fn content_name(&self, content: &ContentValue) -> &str {
        &self.content(content).name
    }
    fn sector_has_save(&self, preset: ContentId) -> bool {
        self.sector(self.presets.all[preset as usize].sector.unwrap())
            .has_save()
    }
    fn sector_captured(&self, preset: ContentId) -> bool {
        self.sector(self.presets.all[preset as usize].sector.unwrap())
            .is_captured(&self.logic.state, self.logic.network_client)
    }
    fn sector_has_base(&self, preset: ContentId) -> bool {
        self.sector(self.presets.all[preset as usize].sector.unwrap())
            .has_base(&self.logic.state)
    }
    fn planet_has_base(&self, planet: ContentId) -> bool {
        self.planets.all[planet as usize]
            .sectors
            .iter().map(crate::type_::SectorRef::borrow)
            .any(|sector| sector.has_base(&self.logic.state))
    }
    fn sector_localized_name(&self, preset: ContentId) -> &str {
        &self.presets.all[preset as usize].localized_name
    }
    fn planet_localized_name(&self, planet: ContentId) -> &str {
        &self.planets.all[planet as usize].localized_name
    }
    fn sector_name(&self, preset: ContentId) -> &str {
        &self.presets.all[preset as usize].name
    }
    fn planet_name(&self, planet: ContentId) -> &str {
        &self.planets.all[planet as usize].name
    }
    fn format(&self, key: &str, argument: &str) -> String {
        self.bundle.format(key, &[argument])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ResearchCommand {
    Spend(TechNodeId),
    Database,
    ContentInfo(ContentValue),
    Closed,
}
pub struct ResearchOutcome {
    pub complete: bool,
    pub used_items: Vec<bool>,
    shine: Vec<bool>,
}

/// Publish each unlock before reading the next parent. Listeners may change the tree.
pub fn unlock_node(
    node: &TechNodeRef,
    logic: &Logic,
    planets: &Planets,
    presets: &SectorPresets,
    settings: &mut Settings,
) -> Option<UnlockEvent> {
    let content = campaign_content(
        &logic.world,
        &logic.units,
        &logic.weather.definitions,
        planets,
        presets,
        &node.borrow().content,
    );
    let mut event = None;
    content.unlock(&mut RuntimeUnlockContext {
        state: &logic.state,
        network_client: logic.network_client,
        settings,
        unlocked_event: |content| event = Some(UnlockEvent::new(content)),
    });
    event
}

// Sector.items and Sector.addItems both use rules.defaultTeam, not the local player.
fn research_core(logic: &Logic) -> Option<&crate::world::BuildingRef> {
    logic.state.teams.get(logic.state.rules.borrow().default_team)?.core()
}

impl JavaHash for SectorRef {
    fn java_hash_code(&self) -> i32 { self.allocation_id() as i32 }
}

// ResearchDialog.rebuildItems retains both balances until the tree is opened or switched.
struct ResearchInventory {
    cache: ObjectMap<SectorRef, ItemSeq>,
    total: ItemSeq,
}
impl ResearchInventory {
    fn remove(
        &mut self,
        item: ContentId,
        amount: i32,
        current: Option<&SectorRef>,
        mut withdraw: impl FnMut(&SectorRef, i32) -> io::Result<()>,
    ) -> io::Result<()> {
        let local = current.and_then(|sector| self.cache.get(sector)).map_or(0, |seq| seq.get(item));
        let percentage = amount as f64 / self.total.get(item).wrapping_sub(local).max(1) as f64;
        let mut remaining = amount;
        // Arc table order matters when rounding up exhausts the remainder before the last sector.
        let mut entries = self.cache.entries();
        while remaining > 0 && entries.has_next() {
            let entry = entries.next_entry_mut();
            if Some(entry.key) == current {
                continue;
            }
            let seq = entry.value.unwrap();
            let available = seq.get(item);
            if available <= 0 {
                continue;
            }
            let take = remaining.min(available).min((percentage * available as f64).ceil() as i32);
            withdraw(entry.key, take)?;
            seq.remove(item, take);
            remaining -= take;
        }
        if let Some(sector) = current.filter(|_| remaining > 0) {
            if let Some(seq) = self.cache.get_mut(sector) {
                let take = seq.get(item).min(remaining);
                withdraw(sector, take)?;
                seq.remove(item, take);
            }
        }
        self.total.remove(item, amount);
        Ok(())
    }
}

/// Executes the original proportional withdrawal against canonical sectors and the live core.
pub fn spend(
    dialog: &mut ResearchDialog,
    node_id: TechNodeId,
    tree: &TechTree,
    logic: &mut Logic,
    planets: &Planets,
    presets: &SectorPresets,
    settings: &mut Settings,
    registry: &ContentRegistry,
    bundle: &Bundle,
) -> io::Result<ResearchOutcome> {
    let view = CampaignView {
        logic,
        planets,
        presets,
        tree,
        bundle,
    };
    if !view.can_research(node_id) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Research is not available for this node",
        ));
    }
    let inventory = dialog.inventory.as_mut().unwrap();
    let current = logic.state.rules.borrow().sector
        .map(|key| planets.all[key.planet as usize].sector_ref(key.id));
    let core = research_core(logic).map(|reference| {
        let capacity = crate::game::sector_info::core_storage_capacity(&logic.world, &logic.units, reference);
        (reference.clone(), capacity)
    });
    let requirements = tree.get(node_id).requirements.clone();
    let mut complete = true;
    let mut shine = vec![false; requirements.len()];
    let mut used_items = vec![false; logic.world.items.len()];
    for (index, requirement) in requirements.iter().enumerate() {
        let item_reference = requirement.borrow().item.as_ref().unwrap().clone();
        let item_id = item_reference.id();
        let finished = tree.get(node_id).finished_requirements.get(index).unwrap();
        let used = requirement.amount().wrapping_sub(finished.amount())
            .min(inventory.total.get(item_id)).max(0);
        if used > 0 {
            inventory.remove(item_id, used, current.as_ref(), |sector, take| {
                let planet = &planets.all[sector.key().planet as usize];
                let live = core.as_ref().filter(|_| Some(sector) == current.as_ref())
                    .and_then(|(reference, capacity)| {
                        crate::world::building_ref::BuildingRefPartsMut {
                            buildings: &mut logic.world.buildings,
                            retired_buildings: &mut logic.world.retired_buildings,
                            payloads: &mut logic.world.payloads.states,
                            units: &mut logic.units.units,
                            block_units: &mut logic.units.block_units,
                            retired_units: &mut logic.units.retired_units,
                        }.resolve(reference, None).items.as_mut().map(|items| (items, *capacity))
                    });
                sector.borrow_mut().remove_item(
                    &item_reference,
                    take,
                    &logic.state,
                    logic.network_client,
                    live,
                    &planet.unlockable.mappable.name,
                    settings,
                    registry,
                    &logic.world.blocks,
                    &logic.world.items,
                )
            })?;
            let completed = finished.amount().wrapping_add(used);
            finished.borrow_mut().amount = completed;
            shine[index] = true;
            used_items[item_id as usize] = true;
        }
        // A later stack may share the same finished ItemStack through the script API.
        complete &= finished.amount() >= requirement.amount();
    }
    Ok(ResearchOutcome { complete, used_items, shine })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Database,
    RootSelect,
    Root(TechNodeId),
    Node(TechNodeId),
    Info(TechNodeId),
    Research(TechNodeId),
    Items,
    ItemPane,
}
struct ViewNode {
    id: TechNodeId,
    parent: Option<usize>,
    visible: bool,
    selectable: bool,
    x: f32,
    y: f32,
}

// View.rebuild captures the remaining amounts and progress together. Inventory
// labels still read the dialog's ItemSeq, including items absent from ItemsDisplay.
struct RequirementRow {
    index: usize,
    item: ItemRef,
    amount: i32,
}
#[derive(Default)]
struct NodePanel {
    selectable: bool,
    unlocked: bool,
    objectives: Vec<Objective>,
    progress: Option<i32>,
    rows: Vec<RequirementRow>,
}
impl NodePanel {
    fn rebuild_requirements(&mut self, node: &TechNode, items: &ItemStore, debug: bool) {
        let has_progress = node.finished_requirements.iter().any(|stack| stack.amount() > 0);
        let (mut sum, mut used) = (0.0_f32, 0.0_f32);
        self.rows.clear();
        for (index, required) in node.requirements.iter().enumerate() {
            let finished = node.finished_requirements.get(index).unwrap();
            let required = required.borrow();
            let finished = finished.borrow();
            let item = required.item.as_ref().unwrap();
            if has_progress {
                sum += items.resolve(item).cost * required.amount as f32;
                used += items.resolve(finished.item.as_ref().unwrap()).cost * finished.amount as f32;
            }
            if debug || required.amount > finished.amount {
                self.rows.push(RequirementRow {
                    index,
                    item: item.clone(),
                    amount: if debug { required.amount } else { required.amount.wrapping_sub(finished.amount) },
                });
            }
        }
        self.progress = has_progress.then(|| ((used / sum * 100.0) as i32).min(99));
    }
}

pub struct ResearchDialog {
    pub shown: bool,
    pub mobile: bool,
    pub debug_show_requirements: bool,
    pub last_node: Option<TechNodeId>,
    pub hover_node: Option<TechNodeId>,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub select_tree: bool,
    pub item_display: crate::ui::items_display::ItemsDisplay,
    inventory: Option<ResearchInventory>,
    item_header: Bounds,
    preferred_root: Option<TechNodeId>,
    panel: NodePanel,
    requirement_shine: Option<(TechNodeId, Vec<bool>, f32)>,
    nodes: Vec<ViewNode>,
    bounds: Bounds,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    // Scene.mouseOverElement survives View.rebuild clearing the info table.
    mouse_over_node: Option<(TechNodeId, bool)>,
    pressed: Option<Hit>,
    drag_origin: Option<(Key, [f32; 2])>,
    item_drag: bool,
    root_pane: ScrollPane,
    root_bounds: Bounds,
    root_padding: [f32; 4],
    root_gesture: Option<PaneGesture>,
    root_checked: bool,
    selector_bottom: f32,
    moved: bool,
    measured_description: Option<(TechNodeId, f32)>,
    measured_info_width: Option<(TechNodeId, f32)>,
    reveal_mobile_info: Option<TechNodeId>,
    mobile_pans: Vec<(f32, f32)>,
    needs_rebuild: Rc<Cell<bool>>,
    rebuild_ready: Rc<Cell<bool>>,
}
impl Default for ResearchDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            debug_show_requirements: false,
            last_node: None,
            hover_node: None,
            zoom: 1.0,
            pan: [0.0, -200.0],
            select_tree: false,
            item_display: Default::default(),
            inventory: None,
            item_header: Bounds::default(),
            preferred_root: None,
            panel: NodePanel::default(),
            requirement_shine: None,
            nodes: Vec::new(),
            bounds: Bounds::default(),
            viewport: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            mouse_over_node: None,
            pressed: None,
            drag_origin: None,
            item_drag: false,
            root_pane: ScrollPane::default(),
            root_bounds: Bounds::default(),
            root_padding: [0.0; 4],
            root_gesture: None,
            root_checked: true,
            selector_bottom: 0.0,
            moved: false,
            measured_description: None,
            measured_info_width: None,
            reveal_mobile_info: None,
            mobile_pans: Vec::new(),
            needs_rebuild: Rc::new(Cell::new(false)),
            rebuild_ready: Rc::new(Cell::new(false)),
        }
    }
}
impl ResearchDialog {
    pub fn unlock_listener(&self) -> EventListener<SimulationEvents, UnlockEvent> {
        let needs_rebuild = self.needs_rebuild.clone();
        let rebuild_ready = self.rebuild_ready.clone();
        EventListener::<SimulationEvents, UnlockEvent>::new(move |_, context, _| {
            if context.net.client() && !needs_rebuild.replace(true) {
                let ready = rebuild_ready.clone();
                context.world.app_tasks.post(ApplicationTask::Runnable(Rc::new(move || ready.set(true))));
            }
            Ok(())
        })
    }
    pub fn apply_pending_unlock(&mut self, view: &CampaignView<'_>) {
        if self.rebuild_ready.replace(false) {
            self.needs_rebuild.set(false);
            self.rebuild_after_unlock(view);
        }
    }
    pub fn rebuild_after_unlock(&mut self, view: &CampaignView<'_>) {
        self.rebuild_tree(view);
        if self.shown {
            self.update_hover(view);
        }
    }
    pub fn update(&mut self, delta_seconds: f32) {
        if self.shown {
            self.item_display.update(delta_seconds);
            if self.select_tree {
                self.root_pane.act(delta_seconds);
            }
            if let Some((_, _, age)) = &mut self.requirement_shine {
                *age += delta_seconds;
            }
            for (distance, age) in &mut self.mobile_pans {
                let next = (*age + delta_seconds / 0.1).min(1.0);
                let fade = |a: f32| a * a * a * (a * (a * 6.0 - 15.0) + 10.0);
                self.pan[0] -= *distance * (fade(next) - fade(*age));
                *age = next;
            }
            self.mobile_pans.retain(|(_, age)| *age < 1.0);
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
    }
    pub fn resume_pointer(&mut self, pointer: [f32; 2]) {
        self.pointer = pointer;
        self.mouse_over_node = None;
    }
    fn cancel_press(&mut self) {
        self.drag_origin = None;
        self.item_drag = false;
        self.item_display.cancel_drag();
        self.pressed = None;
        self.moved = false;
        self.root_gesture = None;
        self.root_pane.panning = false;
        self.root_pane.cancel();
    }
    pub fn show(
        &mut self,
        view: &CampaignView<'_>,
        preferred_planet: Option<ContentId>,
        pointer: [f32; 2],
    ) {
        self.preferred_root = preferred_planet
            .or_else(|| {
                view.logic.state.is_campaign()
                    .then(|| view.logic.state.rules.borrow().sector.map(|sector| sector.planet))
                    .flatten()
            })
            .and_then(|planet| view.planets.all[planet as usize].tech_tree);
        let root = self.preferred_root.or(self.last_node).unwrap_or(view.tree.roots[0]);
        self.shown = true;
        if !self.mobile {
            self.pointer = pointer;
        }
        self.select_tree = false;
        self.cancel_press();
        // shown() switches trees without resetting View pan/scale; only selector clicks reset them.
        self.switch_tree(view, root);
    }
    fn switch_tree(&mut self, view: &CampaignView<'_>, root: TechNodeId) {
        self.last_node = Some(root);
        self.inventory = Some(view.research_inventory(root));
        self.mouse_over_node = None;
        self.rebuild_tree(view);
    }
    pub fn finish_spend(&mut self, view: &CampaignView<'_>, node: TechNodeId, outcome: ResearchOutcome) {
        // View.spend runs scene.act after node.save, then rebuilds the current hover.
        self.update_hover(view);
        if let Some(id) = self.hover_node {
            self.show_info(view, id);
            if id == node {
                self.requirement_shine = Some((id, outcome.shine, 0.0));
            }
        }
        self.refresh_items(view.logic, Some(&outcome.used_items));
    }
    fn refresh_items(&mut self, logic: &Logic, shine: Option<&[bool]>) {
        // A client unlock can run checkNodes before the dialog first opens.
        let items = self.inventory.as_ref().map(|inventory| &inventory.total);
        self.item_display.rebuild(&logic.world.items, items, shine);
        self.item_display.visible = !logic.network_client && items.is_some();
    }
    fn rebuild_tree(&mut self, view: &CampaignView<'_>) {
        let root = *self.last_node.get_or_insert(view.tree.roots[0]);
        self.nodes.clear();
        let mut tree = Tree::default();
        fn add(
            dialog: &mut ResearchDialog,
            tree: &mut Tree,
            view: &CampaignView<'_>,
            id: TechNodeId,
            parent: Option<usize>,
            parent_unlocked: bool,
        ) -> usize {
            let size = 60.0 * dialog.scale;
            let layout_id = tree.add(TreeNode::new(size, size));
            // checkNodes first exposes the children of an unlocked node, then
            // exposes an already researched child if its parent is visible.
            let unlocked = view.node_unlocked(id);
            let visible = parent.is_none_or(|p| dialog.nodes[p].visible && (parent_unlocked || unlocked));
            dialog.nodes.push(ViewNode {
                id,
                parent,
                visible,
                selectable: view.node_selectable(id),
                x: 0.0,
                y: 0.0,
            });
            if let Some(parent) = parent {
                tree.add_child(parent, layout_id);
            }
            let count = view.tree.get(id).children.len();
            for index in 0..count {
                let child = view.tree.get(id).children[index];
                add(
                    dialog,
                    tree,
                    view,
                    child,
                    Some(layout_id),
                    unlocked,
                );
            }
            layout_id
        }
        let root_layout = add(self, &mut tree, view, root, None, true);
        self.refresh_items(view.logic, None);
        self.clear_info();
        let children = tree.nodes[root_layout].children.clone();
        let half = children.len().div_ceil(2);
        tree.nodes[root_layout].children = children[..half].to_vec();
        let mut layout = BranchTreeLayout::default();
        layout.gap_between_levels = 20.0;
        layout.gap_between_nodes = 20.0;
        layout.layout(&mut tree, root_layout);
        let last_y = tree.nodes[root_layout].y;
        if half < children.len() {
            tree.nodes[root_layout].children = children[half..].to_vec();
            let mut layout = BranchTreeLayout::default();
            layout.gap_between_levels = 20.0;
            layout.gap_between_nodes = 20.0;
            layout.root_location = TreeLocation::Bottom;
            layout.layout(&mut tree, root_layout);
            fn shift(tree: &mut Tree, id: usize, amount: f32) {
                tree.nodes[id].y += amount;
                for child in tree.nodes[id].children.clone() {
                    shift(tree, child, amount);
                }
            }
            let shift_by = tree.nodes[root_layout].y - last_y;
            for &child in &children[..half] {
                shift(&mut tree, child, shift_by);
            }
        }
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
        let half_size = 30.0 * self.scale;
        for (node, layout) in self.nodes.iter_mut().zip(&tree.nodes) {
            node.x = layout.x;
            node.y = layout.y;
            if node.visible {
                min_x = min_x.min(node.x - half_size);
                min_y = min_y.min(node.y - half_size);
                max_x = max_x.max(node.x + half_size);
                max_y = max_y.max(node.y + half_size);
            }
        }
        self.bounds = Bounds::new(min_x, min_y + 90.0 * self.scale, max_x - min_x, max_y - min_y);
        self.clamp();
    }
    // Dialog pads cont, buttons and their children by 3. ResearchDialog moves
    // its title into the stack, leaving only the footer outside the zoomed View.
    fn view_bounds(&self) -> Bounds {
        let pad = 6.0 * self.scale;
        let bottom = (8.0 + 64.0) * self.scale + 3.0 * pad;
        Bounds::new(pad, bottom, self.viewport[0] - 2.0 * pad, self.viewport[1] - pad - bottom)
    }
    fn clamp(&mut self) {
        let view = self.view_bounds();
        let pad = 60.0 * self.scale;
        let x = self.bounds.x + view.width / 2.0;
        let y = self.bounds.y + view.height / 2.0;
        self.pan[0] = (self.pan[0] + x).clamp(pad - self.bounds.width, self.viewport[0] - pad) - x;
        self.pan[1] = (self.pan[1] + y).clamp(pad - self.bounds.height, self.viewport[1] - pad) - y;
    }
    fn node_center(&self, node: &ViewNode) -> [f32; 2] {
        let view = self.view_bounds();
        [
            view.x + view.width / 2.0 + (node.x + self.pan[0]) * self.zoom,
            view.y + view.height / 2.0 + (node.y + self.pan[1]) * self.zoom,
        ]
    }
    fn node_bounds(&self, node: &ViewNode) -> Bounds {
        let [x, y] = self.node_center(node);
        let size = 60.0 * self.scale * self.zoom;
        let offset = (self.viewport[1] % 2.0) / 2.0 * self.zoom;
        Bounds::new(x - size / 2.0, y - size / 2.0 + offset, size, size)
    }
    fn footer(&self, right: bool) -> Bounds {
        let s = self.scale;
        let left = if right { 3.0 } else { -213.0 };
        Bounds::new(
            self.viewport[0] / 2.0 + left * s,
            14.0 * s,
            210.0 * s,
            64.0 * s,
        )
    }
    fn title(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 150.0 * self.scale,
            self.viewport[1] - 66.0 * self.scale,
            300.0 * self.scale,
            60.0 * self.scale,
        )
    }
    fn roots(&self, view: &CampaignView<'_>) -> Vec<TechNodeId> {
        view.tree
            .roots
            .iter()
            .copied()
            .filter(|id| {
                let requires_unlock = view.tree.get(*id).requires_unlock;
                !requires_unlock || view.node_unlocked(*id) || Some(*id) == self.preferred_root
            })
            .collect()
    }
    fn show_tech_select(&self, view: &CampaignView<'_>) -> bool {
        view.tree.roots.iter().filter(|id| {
            !view.tree.get(**id).requires_unlock || view.node_unlocked(**id)
        }).count() > 1
    }
    fn shows_requirements(&self, view: &CampaignView<'_>) -> bool {
        !view.logic.network_client && (!self.panel.unlocked || self.debug_show_requirements)
    }
    fn clear_info(&mut self) {
        self.hover_node = None;
        self.reveal_mobile_info = None;
        self.measured_description = None;
        self.measured_info_width = None;
        self.requirement_shine = None;
        self.panel = NodePanel::default();
    }
    fn show_info(&mut self, view: &CampaignView<'_>, id: TechNodeId) {
        self.clear_info();
        self.hover_node = Some(id);
        self.panel.unlocked = view.node_unlocked(id);
        self.panel.selectable = view.node_selectable(id);
        if self.shows_requirements(view) {
            let node = view.tree.get(id);
            if self.panel.selectable {
                self.panel.rebuild_requirements(&node, &view.logic.world.items, self.debug_show_requirements);
            } else {
                self.panel.objectives = node.objectives.iter()
                    .filter(|objective| !objective.complete(view)).cloned().collect();
            }
        }
    }
    fn requirement_label(&self, row: &RequirementRow, bundle: &Bundle) -> (String, bool) {
        let items = &self.inventory.as_ref().unwrap().total;
        let item = row.item.id();
        let label = format!(" {} / {}",
            crate::ui::format::format_amount(items.get(item).min(row.amount) as i64, bundle),
            crate::ui::format::format_amount(row.amount as i64, bundle));
        (label, items.has(item))
    }
    fn requirement_color(&self, id: TechNodeId, index: Option<usize>, target: Color) -> Color {
        if let Some((_, flags, age)) = self.requirement_shine.as_ref().filter(|(node, _, _)| *node == id) {
            let shiny = index.map_or_else(|| flags.iter().any(|flag| *flag), |index| flags[index]);
            if shiny {
                let p = (*age / 0.75).clamp(0.0, 1.0);
                let fade = p * p * p * (p * (p * 6.0 - 15.0) + 10.0);
                return lerp_color(rgba(0xffd37fff), target, fade);
            }
        }
        target
    }
    fn selector_back(&self) -> Bounds {
        let s = self.scale;
        Bounds::new(self.viewport[0] / 2.0 - 105.0 * s, self.selector_bottom + 6.0 * s, 210.0 * s, 64.0 * s)
    }
    fn layout_roots(
        &mut self,
        count: usize,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) -> Bounds {
        let s = self.scale;
        let [left, right, top, bottom] = assets.drawable_padding("window-empty").map(|v| v * s);
        self.selector_bottom = bottom;
        let title_height = metrics.line_height(FontKind::Default, s);
        let title = Bounds::new(left, self.viewport[1] - top - title_height,
            self.viewport[0] - left - right, title_height);
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * s,
                min_height: region.height * s,
                ..Default::default()
            }
        };
        let track = metric("scroll");
        let knob = metric("scroll-knob-vertical-black");
        self.root_pane.style.v_scroll = Some(track);
        self.root_pane.style.v_knob = Some(knob);
        self.root_padding = assets.drawable_padding("button").map(|v| v * s);
        let [l, r, t, b] = self.root_padding;
        let pref = [300.0 * s + l + r, count as f32 * 60.0 * s + t + b];
        let available = (title.y - bottom - (11.0 + 76.0 + 12.0) * s).max(0.0);
        let height = pref[1].min(available);
        let bar = if pref[1] > height { track.min_width.max(knob.min_width) } else { 0.0 };
        let width = (pref[0] + bar).min((title.width - 12.0 * s).max(0.0));
        self.root_bounds = Bounds::new(
            title.x + (title.width - width) / 2.0,
            bottom + 82.0 * s + (available - height) / 2.0,
            width, height,
        );
        self.root_pane.layout(width, height, pref);
        self.root_pane.prepare_draw();
        title
    }
    fn root_widget(&self) -> Bounds {
        let [dx, dy] = self.root_pane.widget_position();
        let [width, height] = self.root_pane.widget_size;
        Bounds::new(self.root_bounds.x + dx, self.root_bounds.y + dy, width, height)
    }
    fn root_row(&self, index: usize) -> Bounds {
        let widget = self.root_widget();
        let height = 60.0 * self.scale;
        Bounds::new(
            widget.x + self.root_padding[0],
            widget.y + widget.height - self.root_padding[2] - (index + 1) as f32 * height,
            300.0 * self.scale, height,
        )
    }
    fn info_bounds(&self, view: &CampaignView<'_>, id: TechNodeId) -> Bounds {
        let node = self.nodes.iter().find(|node| node.id == id).unwrap();
        let n = self.node_bounds(node);
        let lines = if !self.shows_requirements(view) {
            1
        } else if self.panel.selectable {
            self.panel.rows.len() + usize::from(self.panel.progress.is_some())
        } else {
            1 + self.panel.objectives.len()
        };
        let scale = self.scale * self.zoom;
        let height = (72.0 + lines as f32 * 29.0
            + if self.mobile && !self.panel.unlocked && !view.logic.network_client { 44.0 } else { 0.0 })
            * scale + self.description_height(id);
        Bounds::new(
            n.x + n.width,
            n.y + n.height - height,
            self.measured_info_width.filter(|(node, _)| *node == id)
                .map_or(300.0 * scale, |(_, width)| width),
            height,
        )
    }
    fn description_height(&self, id: TechNodeId) -> f32 {
        self.measured_description
            .filter(|(node, _)| *node == id)
            .map_or(0.0, |(_, height)| height)
    }
    fn research_button(&self, view: &CampaignView<'_>, id: TechNodeId) -> Option<Bounds> {
        (self.mobile && !self.panel.unlocked && !view.logic.network_client)
            .then(|| {
                let info = self.info_bounds(view, id);
                let scale = self.scale * self.zoom;
                Bounds::new(
                    info.x + 8.0 * scale,
                    info.y + 8.0 * scale + self.description_height(id),
                    info.width - 16.0 * scale,
                    44.0 * scale,
                )
            })
    }
    fn info_button(&self, view: &CampaignView<'_>, id: TechNodeId) -> Bounds {
        let info = self.info_bounds(view, id);
        let scale = self.scale * self.zoom;
        let bottom = self.research_button(view, id)
            .map_or(info.y + 8.0 * scale + self.description_height(id), |button| button.y + button.height);
        Bounds::new(info.x + 8.0 * scale, bottom, 50.0 * scale,
            info.y + info.height - 8.0 * scale - bottom)
    }
    fn draw_info_icon(&self, list: &mut DrawList, name: &str, center: [f32; 2]) {
        let parent_transform = list.transform;
        let mut image_transform = crate::arc::math::Mat::new();
        image_transform.set_affine(self.zoom, 0.0, center[0], 0.0, self.zoom, center[1]);
        list.transform.mul(&image_transform);
        crate::ui::icon_draw::centered(list, icon_code(name).unwrap(), [0.0, 0.0]);
        list.transform = parent_transform;
    }
    fn hit(&self, view: &CampaignView<'_>) -> Option<Hit> {
        self.hit_at(view, self.pointer)
    }
    fn hit_at(&self, view: &CampaignView<'_>, [x, y]: [f32; 2]) -> Option<Hit> {
        if self.select_tree {
            if self.selector_back().contains(x, y) {
                return Some(Hit::Back);
            }
            let roots = self.roots(view);
            let pane = pane_bounds(self.root_bounds, self.root_pane.widget_area);
            if !pane.contains(x, y) {
                return None;
            }
            return roots.iter()
                .enumerate()
                .find(|(i, _)| self.root_row(*i).contains(x, y))
                .map(|(_, id)| Hit::Root(*id));
        }
        if self.footer(false).contains(x, y) {
            return Some(Hit::Back);
        }
        if self.footer(true).contains(x, y) {
            return Some(Hit::Database);
        }
        if self.show_tech_select(view) && self.title().contains(x, y) {
            return Some(Hit::RootSelect);
        }
        if !view.logic.network_client {
            if self.item_header.contains(x, y) {
                return Some(Hit::Items);
            }
            if self.item_display.contains_rows(x, y) {
                return Some(Hit::ItemPane);
            }
        }
        if let Some(id) = self.hover_node {
            let info = self.info_bounds(view, id);
            if info.contains(x, y) {
                if self.research_button(view, id).is_some_and(|button| button.contains(x, y)) {
                    return Some(Hit::Research(id));
                }
                if self.panel.selectable && self.info_button(view, id).contains(x, y) {
                    return Some(Hit::Info(id));
                }
                return None;
            }
        }
        self.nodes
            .iter()
            .find(|node| node.visible && self.node_bounds(node).contains(x, y))
            .map(|node| Hit::Node(node.id))
    }
    pub fn hand_cursor_at(&self, view: &CampaignView<'_>, pointer: [f32; 2]) -> bool {
        if !self.shown || self.mobile {
            return false;
        }
        match self.hit_at(view, pointer) {
            Some(Hit::Back | Hit::Database | Hit::RootSelect | Hit::Items) => true,
            Some(Hit::Node(_)) => !view.logic.network_client,
            Some(Hit::Info(_)) => self.panel.selectable,
            _ => false,
        }
    }
    fn update_hover(&mut self, view: &CampaignView<'_>) {
        if self.mobile || self.drag_origin.is_some() || self.select_tree {
            return;
        }
        let [x, y] = self.pointer;
        let hit = self.hit(view);
        if let Some(Hit::Node(id)) = hit {
            // Arc sends enter only on a change of actor, including the ImageButton's child Image.
            let bounds = self.node_bounds(self.nodes.iter().find(|node| node.id == id).unwrap());
            let scale = self.scale * self.zoom;
            let image = Bounds::new(bounds.x + 14.0 * scale, bounds.y + 14.0 * scale,
                32.0 * scale, 32.0 * scale);
            let actor = (id, image.contains(x, y));
            if self.mouse_over_node.replace(actor) != Some(actor) && self.hover_node != Some(id) {
                self.show_info(view, id);
            }
            return;
        }
        self.mouse_over_node = None;
        match hit {
            Some(Hit::Info(_)) => {}
            None if self.hover_node.is_some_and(|id| self.info_bounds(view, id).contains(x, y)) => {}
            _ => self.clear_info(),
        }
    }
    /// The tree selector is a separate child dialog with its own keyboard focus.
    pub fn close_from_binding(&mut self) -> Option<ResearchCommand> {
        if self.select_tree { return None; }
        self.cancel_press();
        self.shown = false;
        Some(ResearchCommand::Closed)
    }
    pub fn input(&mut self, event: UiInput, view: &CampaignView<'_>) -> Option<ResearchCommand> {
        match event {
            UiInput::TextField(TextFieldInput::NativeFocusLost) => self.cancel_press(),
            UiInput::KeyEscape | UiInput::KeyBindingEvent(Key::Back) => {
                self.cancel_press();
                if self.select_tree {
                    self.select_tree = false;
                } else {
                    self.shown = false;
                    return Some(ResearchCommand::Closed);
                }
            }
            UiInput::PointerMoved { x, y } => {
                let delta = [x - self.pointer[0], y - self.pointer[1]];
                self.pointer = [x, y];
                if self.select_tree {
                    if let Some(gesture) = &mut self.root_gesture {
                        if let Some([dx, dy]) = gesture.dragged(
                            self.pointer, 0, Instant::now(), self.root_pane.half_tap_square_size,
                        ) {
                            self.root_pane.panning = true;
                            if self.root_pane.pan(dx, dy) {
                                self.pressed = None;
                            }
                        }
                    } else {
                        self.root_pane.pointer_dragged(x - self.root_bounds.x, y - self.root_bounds.y, 0);
                    }
                    return None;
                }
                if let Some((_, origin)) = self.drag_origin {
                    // ElementGestureListener uses a 20-pixel half tap square, not per-event speed.
                    self.moved |= (x - origin[0]).abs() >= 20.0 || (y - origin[1]).abs() >= 20.0;
                    if self.item_drag {
                        if self.item_display.pointer_moved(self.pointer) {
                            self.pressed = None;
                        }
                    } else if self.moved {
                            self.pan[0] += delta[0] / self.zoom;
                            self.pan[1] += delta[1] / self.zoom;
                            self.clamp();
                    }
                }
                self.update_hover(view);
            }
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown => {
                if self.drag_origin.is_some() {
                    return None;
                }
                let button = match event {
                    UiInput::PointerRightDown => Key::MouseRight,
                    UiInput::PointerMiddleDown => Key::MouseMiddle,
                    _ => Key::MouseLeft,
                };
                self.drag_origin = Some((button, self.pointer));
                self.moved = false;
                self.pressed = if button == Key::MouseLeft { self.hit(view) } else { None };
                self.item_drag = self.hit(view) == Some(Hit::ItemPane);
                if self.item_drag {
                    self.item_display.pointer_down(button, self.pointer);
                }
                if self.select_tree {
                    let [x, y] = self.pointer;
                    if self.root_bounds.contains(x, y) {
                        if self.root_pane.pointer_down(
                            x - self.root_bounds.x, y - self.root_bounds.y, 0, button == Key::MouseLeft,
                        ) {
                            self.pressed = None;
                        } else if self.root_pane.scroll[0] || self.root_pane.scroll[1] {
                            self.root_pane.gesture_touch_down();
                            self.root_gesture = Some(PaneGesture::new(0, self.pointer, 0, Instant::now()));
                        }
                    }
                    return None;
                }
                if self.mobile && self.pressed.is_none()
                    && !self.hover_node.is_some_and(|id| {
                        self.info_bounds(view, id).contains(self.pointer[0], self.pointer[1])
                    })
                {
                    self.clear_info();
                }
            }
            UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp => {
                let button = match event {
                    UiInput::PointerRightUp => Key::MouseRight,
                    UiInput::PointerMiddleUp => Key::MouseMiddle,
                    _ => Key::MouseLeft,
                };
                if self.drag_origin?.0 != button {
                    return None;
                }
                self.drag_origin = None;
                if self.item_display.pointer_up(button, self.pointer) {
                    self.pressed = None;
                }
                self.item_drag = false;
                if self.select_tree {
                    self.root_pane.pointer_up(0);
                    if let Some(mut gesture) = self.root_gesture.take() {
                        if gesture.up(self.pointer, 0, Instant::now(), &mut self.root_pane) {
                            self.pressed = None;
                        }
                    }
                } else {
                    self.update_hover(view);
                }
                if button != Key::MouseLeft {
                    return None;
                }
                let hit = self.hit(view);
                if self.pressed.take() == hit && !self.moved {
                    match hit {
                        Some(Hit::Back) => {
                            if self.select_tree {
                                self.select_tree = false;
                            } else {
                                self.shown = false;
                                return Some(ResearchCommand::Closed);
                            }
                        }
                        Some(Hit::Database) => {
                            self.shown = false;
                            return Some(ResearchCommand::Database);
                        }
                        Some(Hit::RootSelect) => {
                            self.select_tree = true;
                            self.clear_info();
                            self.root_pane = ScrollPane::default();
                            self.root_checked = true;
                        }
                        Some(Hit::Root(id)) => {
                            if self.last_node == Some(id) {
                                self.root_checked = !self.root_checked;
                                return None;
                            }
                            self.select_tree = false;
                            self.pan = [0.0, -200.0];
                            self.zoom = 1.0;
                            self.mobile_pans.clear();
                            self.switch_tree(view, id);
                        }
                        Some(Hit::Info(id)) => {
                            return Some(ResearchCommand::ContentInfo(view.tree.get(id).content.clone()));
                        }
                        Some(Hit::Node(id)) if self.mobile && !view.logic.network_client => {
                            self.show_info(view, id);
                            self.reveal_mobile_info = Some(id);
                        }
                        Some(Hit::Node(id) | Hit::Research(id)) if view.can_research(id) => {
                            return Some(ResearchCommand::Spend(id));
                        }
                        Some(Hit::Items) => self.item_display.toggle(),
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } => {
                if self.select_tree {
                    self.root_pane.wheel(0.0, amount);
                    return None;
                }
                if self.hit(view) == Some(Hit::ItemPane) && self.item_display.scroll_rows(amount) {
                    return None;
                }
                self.zoom = (self.zoom - amount / 10.0 * self.zoom).clamp(0.25, 1.0);
                self.clamp();
                self.update_hover(view);
            }
            _ => {}
        }
        None
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        styles: &Styles,
        metrics: &impl TextMetrics,
        content_icons: &dyn ContentIconSource,
        assets: &impl MenuAssetSource,
    ) {
        if !self.shown {
            return;
        }
        self.clamp();
        // Scene.act also sees newly visible buttons under a stationary mouse.
        self.update_hover(view);
        self.measured_description = self.hover_node.and_then(|id| {
            let content = view.content(&view.tree.get(id).content);
            (content.description.is_some() && content.inline_description && self.panel.selectable)
                .then(|| content.display_description(|name| view.bundle.format("mod.display", &[name])))
                .flatten()
                .map(|description| {
                    let scale = self.scale * self.zoom;
                    (
                        id,
                        metrics.wrapped_height(
                            &description,
                            FontKind::Default,
                            scale,
                            270.0 * scale,
                        ) + 12.0 * scale,
                    )
                })
        });
        self.measured_info_width = self.hover_node.map(|id| {
            let selectable = self.panel.selectable;
            let unlocked = self.panel.unlocked;
            let scale = self.scale * self.zoom;
            let width = |text: &str| metrics.width(text, FontKind::Default, scale);
            let label = if selectable {
                view.content(&view.tree.get(id).content).localized_name.as_str()
            } else { "[accent]???" };
            let mut body_width = width(label);
            if !self.shows_requirements(view) {
                body_width = body_width.max(width(view.bundle.resolve(
                    if unlocked { "@completed" } else { "@locked" })));
            } else if selectable {
                if let Some(progress) = self.panel.progress {
                    body_width = body_width.max(width(&view.bundle.format("research.progress", &[&progress.to_string()])));
                }
                for row in &self.panel.rows {
                    let item = view.logic.world.items.resolve(&row.item);
                    let (label, _) = self.requirement_label(row, view.bundle);
                    body_width = body_width.max(27.0 * scale + width(&item.localized_name) + width(&label));
                }
            } else {
                body_width = body_width.max(width(view.bundle.resolve("@complete")));
                for objective in &self.panel.objectives {
                    body_width = body_width.max(width(&format!("> {}", objective.display(view, content_icons))) + 27.0 * scale);
                }
            }
            let mut panel_width = body_width + if selectable { 84.0 } else { 34.0 } * scale;
            if self.description_height(id) > 0.0 {
                panel_width = panel_width.max(294.0 * scale);
            }
            if self.mobile && !unlocked && !view.logic.network_client {
                panel_width = panel_width.max(width(view.bundle.resolve("@research")) + 64.0 * scale);
            }
            (id, panel_width)
        });
        if let Some(id) = self.reveal_mobile_info.take().filter(|id| self.hover_node == Some(*id)) {
            let info = self.info_bounds(view, id);
            let right = (info.x + info.width - self.viewport[0] / 2.0) / self.zoom
                + self.viewport[0] / 2.0;
            if right > self.viewport[0] {
                self.mobile_pans.push((right - self.viewport[0], 0.0));
            }
        }
        self.draw_background(list, styles);
        // View.drawChildren sorts locked branches behind completed ones.
        for completed in [false, true] {
            list.color = if completed { rgba(0xffd37fff) } else { rgba(0x454545ff) };
            list.stroke = 4.0 * self.scale * self.zoom;
            for child in self.nodes.iter().filter(|child| child.visible) {
                let Some(parent) = child.parent else { continue };
                let node = &self.nodes[parent];
                if (view.node_unlocked(node.id) && view.node_unlocked(child.id)) != completed {
                    continue;
                }
                let a = self.node_center(node);
                let b = self.node_center(child);
                if ((node.y - child.y).abs() - (node.x - child.x).abs()).abs() <= 1.0
                    && (node.x - child.x).abs() + (node.y - child.y).abs() <= 180.0 * self.scale
                {
                    list.line(a, b);
                } else {
                    list.line(a, [b[0], a[1]]);
                    list.line([b[0], a[1]], b);
                }
            }
        }
        let over = self.hit(view);
        for node in &self.nodes {
            if !node.visible {
                continue;
            }
            let content = view.content(&view.tree.get(node.id).content);
            let bounds = self.node_bounds(node);
            let unlocked = view.node_unlocked(node.id);
            let selectable = view.node_selectable(node.id);
            list.color = WHITE;
            list.nine_patch(
                if over == Some(Hit::Node(node.id)) {
                    "button-down"
                } else if unlocked {
                    "button-over"
                } else if !selectable {
                    "button-red"
                } else {
                    "button"
                },
                bounds.rect(),
                self.scale * self.zoom,
            );
            list.color = if unlocked {
                WHITE
            } else if node.selectable {
                Color::GRAY
            } else {
                rgba(0x454545ff)
            };
            if node.selectable {
                if let Some(icon) = &content.ui_icon {
                    let fit = (32.0 * self.scale * self.zoom / icon.width)
                        .min(32.0 * self.scale * self.zoom / icon.height);
                    list.sprite(
                        &icon.name,
                        bounds.x + bounds.width / 2.0,
                        bounds.y + bounds.height / 2.0,
                        icon.width * fit,
                        icon.height * fit,
                        0.0,
                    );
                }
            } else {
                // Research's ImageButton owns a normal TextureRegionDrawable:
                // Icon.lock.getRegion() is fit to its 32-unit Image, before the
                // parent View zoom transform is applied.
                let parent_transform = list.transform;
                let mut image_transform = crate::arc::math::Mat::new();
                image_transform.set_affine(
                    self.zoom,
                    0.0,
                    bounds.x,
                    0.0,
                    self.zoom,
                    bounds.y,
                );
                list.transform.mul(&image_transform);
                list.glyph_region_fit(
                    icon_code("lock").unwrap(),
                    FontKind::Icon,
                    [14.0 * self.scale, 14.0 * self.scale, 32.0 * self.scale, 32.0 * self.scale],
                );
                list.transform = parent_transform;
            }
        }
        // The info table is a child of View, behind the stacked item pane and title.
        self.draw_node_info(list, view, styles, metrics, content_icons, over);
        let item_margin = if self.viewport[1] > self.viewport[0] && self.show_tech_select(view) {
            60.0 * self.scale
        } else {
            0.0
        };
        let item_bounds = Bounds::new(
            0.0,
            self.viewport[1] - 350.0 * self.scale - item_margin,
            250.0 * self.scale,
            350.0 * self.scale,
        );
        self.item_header = crate::ui::items_display::ItemsDisplay::header_bounds(item_bounds, metrics, self.scale);
        self.item_display.visible = !view.logic.network_client;
        self.item_display.draw(
            list,
            item_bounds,
            &view.logic.world.items,
            view.bundle,
            styles,
            metrics,
            assets,
            self.scale,
            1.0,
        );
        if self.show_tech_select(view) {
            let bounds = self.title();
            let state = self.button_state(Hit::RootSelect, over);
            styles.get("defaultt").drawable(state).unwrap().draw(list, bounds, self.scale, 1.0);
            self.draw_root_label(list, view, self.last_node.unwrap(), bounds, true);
        }
        let over = over.filter(|_| !self.select_tree);
        for (hit, icon, label) in [(Hit::Back, "left", "@back"), (Hit::Database, "book", "@database")] {
            self.draw_footer(list, styles, assets, self.footer(hit == Hit::Database),
                self.button_state(hit, over), icon, view.bundle.resolve(label));
        }
        self.draw_tree_selector(list, view, styles, metrics, assets);
    }
    fn button_state(&self, hit: Hit, over: Option<Hit>) -> &'static str {
        if over != Some(hit) { "up" }
        else if self.pressed == Some(hit) { "down" }
        else { "over" }
    }
    fn draw_background(&self, list: &mut DrawList, styles: &Styles) {
        let bounds = Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]);
        let style = styles.get("defaultDialog");
        for layer in ["stageBackground", "background"] {
            style.drawable(layer).unwrap().draw(list, bounds, self.scale, 1.0);
        }
    }
    fn draw_footer(
        &self, list: &mut DrawList, styles: &Styles, assets: &impl MenuAssetSource,
        bounds: Bounds, state: &str, icon: &str, label: &str,
    ) {
        let s = self.scale;
        let style = styles.get("defaultt");
        style.drawable(state).unwrap().draw(list, bounds, s, 1.0);
        let [left, right, top, bottom] = assets.drawable_padding("button").map(|v| v * s);
        let glyph = icon_code(icon).unwrap();
        let icon_size = assets.glyph_min_size(glyph, FontKind::Icon);
        let x = bounds.x + left;
        let y = bounds.y + (bounds.height + bottom - top) / 2.0;
        list.color = WHITE;
        crate::ui::icon_draw::centered(list, glyph, [x + icon_size / 2.0, y]);
        let width = bounds.width - left - right - icon_size;
        list.text_wrapped(label, [x + icon_size + width / 2.0, y], width, s, align::CENTER, FontKind::Default);
    }
    fn draw_node_info(
        &self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        styles: &Styles,
        metrics: &impl TextMetrics,
        content_icons: &dyn ContentIconSource,
        over: Option<Hit>,
    ) {
        if let Some(id) = self.hover_node {
            let b = self.info_bounds(view, id);
            let selectable = self.panel.selectable;
            let unlocked = self.panel.unlocked;
            let scale = self.scale * self.zoom;
            let text_x = b.x + if selectable { 67.0 } else { 17.0 } * scale;
            let mut y = b.y + b.height - 56.0 * scale;
            list.color = WHITE;
            list.nine_patch("button", b.rect(), scale);
            list.text(
                if selectable {
                    &view.content(&view.tree.get(id).content).localized_name
                } else {
                    "[accent]???"
                },
                [text_x, b.y + b.height - 24.0 * scale],
                scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            if selectable {
                let button = self.info_button(view, id);
                let state = self.button_state(Hit::Info(id), over);
                styles.get("flati").drawable(state).unwrap().draw(list, button, scale, 1.0);
                list.color = WHITE;
                self.draw_info_icon(list, "info", [button.x + button.width / 2.0, button.y + button.height / 2.0]);
            }
            if !self.shows_requirements(view) {
                if !unlocked {
                    list.color = crate::graphics::Pal::REMOVE;
                }
                list.text(
                    view.bundle.resolve(if unlocked { "@completed" } else { "@locked" }),
                    [text_x, y],
                    scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            } else if selectable {
                if let Some(progress) = self.panel.progress {
                    list.color = self.requirement_color(id, None, rgba(0xbfbfbfff));
                    list.text(
                        view.bundle.format("research.progress", &[&progress.to_string()]),
                        [text_x, y], scale, 0.0, align::LEFT, FontKind::Default,
                    );
                    y -= 29.0 * scale;
                }
                for row in &self.panel.rows {
                    let item = view.logic.world.items.resolve(&row.item);
                    let icon = item.ui_icon.as_ref().unwrap();
                    list.color = WHITE;
                    list.sprite(&icon.name, text_x + 12.0 * scale, y, 24.0 * scale, 24.0 * scale, 0.0);
                    list.color = rgba(0xbfbfbfff);
                    list.text(&item.localized_name, [text_x + 27.0 * scale, y], scale,
                        0.0, align::LEFT, FontKind::Default);
                    let (label, has_item) = self.requirement_label(row, view.bundle);
                    list.color = self.requirement_color(id, Some(row.index),
                        if has_item { Color::LIGHT_GRAY } else { Color::SCARLET });
                    list.text(
                        label,
                        [text_x + 27.0 * scale + metrics.width(&item.localized_name, FontKind::Default, scale), y],
                        scale, 0.0, align::LEFT, FontKind::Default,
                    );
                    y -= 29.0 * scale;
                }
            } else {
                list.text(view.bundle.resolve("@complete"), [text_x, y], scale, 0.0, align::LEFT, FontKind::Default);
                y -= 29.0 * scale;
                for objective in &self.panel.objectives {
                    let text = format!("> {}", objective.display(view, content_icons));
                    let width = metrics.width(&text, FontKind::Default, scale);
                    list.color = rgba(0xbfbfbfff);
                    list.text(text, [text_x, y], scale, 0.0, align::LEFT, FontKind::Default);
                    list.color = rgba(0xff341cff);
                    self.draw_info_icon(list, "cancel", [text_x + width + 15.0 * scale, y]);
                    y -= 29.0 * scale;
                }
            }
            if let Some((_, height)) = self.measured_description.filter(|(node, _)| *node == id) {
                list.color = rgba(0xbfbfbfff);
                let content = view.content(&view.tree.get(id).content);
                list.text_wrapped(
                    content.display_description(|name| view.bundle.format("mod.display", &[name])).unwrap(),
                    [b.x + 12.0 * scale, b.y + height - 6.0 * scale],
                    270.0 * scale, scale, align::TOP | align::LEFT, FontKind::Default,
                );
            }
            if let Some(button) = self.research_button(view, id) {
                let enabled = view.can_research(id);
                list.color = WHITE;
                list.nine_patch(
                    if !enabled { "button" }
                    else if self.pressed == Some(Hit::Research(id)) { "button-down" }
                    else { "button-over" }, button.rect(), scale,
                );
                list.color = if enabled { WHITE } else { Color::GRAY };
                let label = view.bundle.resolve("@research");
                let width = metrics.width(label, FontKind::Default, scale);
                let center = [button.x + button.width / 2.0, button.y + button.height / 2.0];
                self.draw_info_icon(list, "ok", [center[0] - width / 2.0 - 16.0 * scale, center[1]]);
                list.text(label, [center[0] + 16.0 * scale, center[1]], scale, 0.0,
                    align::CENTER, FontKind::Default);
            }
        }
    }
    fn draw_root_label(
        &self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        id: TechNodeId,
        bounds: Bounds,
        title: bool,
    ) {
        let node = view.tree.get(id);
        let name = node.name.as_deref().unwrap();
        let y = bounds.y + bounds.height / 2.0;
        let size = 32.0 * self.scale;
        let icon = Bounds::new(bounds.x + 12.0 * self.scale, y - size / 2.0, size, size);
        if let Some(drawable) = &node.icon {
            drawable.draw(list, icon, self.scale, 1.0);
        } else {
            let region = view.content(&node.content).ui_icon.as_ref().unwrap();
            list.color = WHITE;
            list.sprite(&region.name, icon.x + size / 2.0, y, size, size, 0.0);
        }
        list.color = if title { rgba(0xffd37fff) } else { WHITE };
        list.text(
            view.bundle.get(&format!("techtree.{name}")).unwrap_or(name),
            [bounds.x + bounds.width / 2.0 + if title { 4.0 * self.scale } else { size / 2.0 }, y],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    fn draw_tree_selector(
        &mut self, list: &mut DrawList, view: &CampaignView<'_>, styles: &Styles,
        metrics: &impl TextMetrics, assets: &impl MenuAssetSource,
    ) {
        if self.select_tree {
            let roots = self.roots(view);
            let title = self.layout_roots(roots.len(), metrics, assets);
            let hover = self.hit(view);
            self.draw_background(list, styles);
            list.color = styles.get("defaultDialog").color("titleFontColor").unwrap();
            list.text(
                view.bundle.resolve("@techtree.select"),
                [title.x + title.width / 2.0, title.y + title.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            let pad = 4.0 * self.scale;
            list.rect(title.x + pad, title.y - 7.0 * self.scale, title.width - 2.0 * pad, 3.0 * self.scale);
            let area = pane_bounds(self.root_bounds, self.root_pane.widget_area);
            list.push_clip(area.rect());
            list.color = WHITE;
            list.nine_patch("button", self.root_widget().rect(), self.scale);
            for (i, &id) in roots.iter().enumerate() {
                let b = self.root_row(i);
                let over = hover == Some(Hit::Root(id));
                let state = if over && self.pressed == Some(Hit::Root(id)) {
                    "down"
                } else if self.root_checked && Some(id) == self.last_node {
                    "checked"
                } else if over {
                    "over"
                } else {
                    "up"
                };
                styles.get("flatTogglet").drawable(state).unwrap().draw(list, b, self.scale, 1.0);
                self.draw_root_label(list, view, id, b, false);
            }
            list.pop_clip();
            if self.root_pane.scroll[1] {
                let style = styles.get("defaultPane");
                for (key, rect) in [
                    ("vScroll", self.root_pane.v_scroll_bounds),
                    ("vScrollKnob", self.root_pane.v_knob_bounds),
                ] {
                    style.drawable(key).unwrap().draw(list,
                        pane_bounds(self.root_bounds, rect), self.scale, self.root_pane.draw_alpha());
                }
            }
            self.draw_footer(list, styles, assets, self.selector_back(),
                self.button_state(Hit::Back, hover), "left", view.bundle.resolve("@back"));
        }
    }
}
