// Source: core/src/mindustry/ui/dialogs/ResearchDialog.java
use crate::{
    ContentId,
    arc::{
        events::EventListener, graphics::Color, settings::Settings,
        scene::ui::scroll_pane::ScrollPane,
        structs::{JavaHash, ObjectMap},
    },
    content::{
        ContentRegistry, Planets, SectorPresets,
        tech_tree::{TechNodeId, TechNodeRef, TechTree},
    },
    core::{Logic, World, simulation_events::SimulationEvents},
    ctype::{ContentType, ContentValue, RuntimeUnlockContext, UnlockableContent},
    entities::{UnitWorld, application_tasks::ApplicationTask},
    game::{ObjectiveContext, event_type::UnlockEvent},
    graphics::draw::{DrawList, FontKind, align},
    type_::{ItemSeq, Sector, SectorId, SectorRef},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE, lerp_color, rgba},
        fonts::{ContentIconSource, icon_code},
        layout::{
            branch_tree_layout::{BranchTreeLayout, TreeLocation},
            tree_layout::{Tree, TreeLayout, TreeNode},
        },
    },
};
use std::{cell::Cell, io, rc::Rc};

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
        let percentage = amount as f64 / (self.total.get(item) - local).max(1) as f64;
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
    if logic.network_client
        || !view.node_selectable(node_id)
        || view.node_unlocked(node_id)
    {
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
    let mut used_items = vec![false; logic.world.items.len()];
    let requirements = tree.get(node_id).requirements.clone();
    for (index, requirement) in requirements.iter().enumerate() {
        let item_reference = requirement.borrow().item.as_ref().unwrap().clone();
        let item_id = logic.world.items.resolve(&item_reference).id();
        let finished = tree.get(node_id).finished_requirements.get(index).unwrap();
        let used = (requirement.amount() - finished.amount()).min(inventory.total.get(item_id)).max(0);
        if used == 0 {
            continue;
        }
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
        finished.borrow_mut().amount += used;
        used_items[item_id as usize] = true;
    }
    let complete = tree
        .get(node_id)
        .requirements
        .iter()
        .zip(&tree.get(node_id).finished_requirements)
        .all(|(required, finished)| finished.amount() >= required.amount());
    Ok(ResearchOutcome { complete, used_items })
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
    x: f32,
    y: f32,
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
    pending_requirements: Option<(TechNodeId, Vec<i32>)>,
    requirement_shine: Option<(TechNodeId, Vec<bool>, f32)>,
    nodes: Vec<ViewNode>,
    bounds: Bounds,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    drag_origin: Option<[f32; 2]>,
    root_pane: ScrollPane,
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
            pending_requirements: None,
            requirement_shine: None,
            nodes: Vec::new(),
            bounds: Bounds::default(),
            viewport: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            drag_origin: None,
            root_pane: ScrollPane::default(),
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
        self.hover_node = None;
        self.reveal_mobile_info = None;
        self.rebuild_tree(view);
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
    pub fn show(&mut self, view: &CampaignView<'_>, preferred_planet: Option<ContentId>) {
        self.preferred_root = preferred_planet
            .or_else(|| {
                view.logic.state.is_campaign()
                    .then(|| view.logic.state.rules.borrow().sector.map(|sector| sector.planet))
                    .flatten()
            })
            .and_then(|planet| view.planets.all[planet as usize].tech_tree);
        let root = self.preferred_root.or(self.last_node).unwrap_or(view.tree.roots[0]);
        self.shown = true;
        self.select_tree = false;
        self.drag_origin = None;
        self.pressed = None;
        self.moved = false;
        self.hover_node = None;
        self.reveal_mobile_info = None;
        // shown() switches trees without resetting View pan/scale; only selector clicks reset them.
        self.pending_requirements = None;
        self.requirement_shine = None;
        self.switch_tree(view, root);
    }
    fn switch_tree(&mut self, view: &CampaignView<'_>, root: TechNodeId) {
        self.last_node = Some(root);
        self.inventory = Some(view.research_inventory(root));
        self.rebuild_tree(view);
        self.refresh(view.logic, view.tree, None);
    }
    pub fn refresh(&mut self, logic: &Logic, tree: &TechTree, shine: Option<&[bool]>) {
        self.requirement_shine = self.pending_requirements.take().and_then(|(id, before)| {
            // The existing command handler refreshes after spending. Compare actual canonical
            // stack progress, not item flags: duplicate item requirements can spend differently.
            (shine.is_some() && self.hover_node == Some(id)).then(|| {
                let node = tree.get(id);
                let flags = before.iter().enumerate().map(|(index, amount)| {
                    node.finished_requirements.get(index).unwrap().amount() > *amount
                }).collect();
                (id, flags, 0.0)
            })
        });
        let items = &self.inventory.as_ref().unwrap().total;
        self.item_display.rebuild(
            &logic.world.items,
            (!logic.network_client).then_some(items),
            shine,
        );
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
    fn shows_requirements(&self, view: &CampaignView<'_>, id: TechNodeId) -> bool {
        !view.node_unlocked(id) || (self.debug_show_requirements && !view.logic.network_client)
    }
    fn requirement_label(&self, item: &crate::type_::ItemRef, amount: i32, bundle: &Bundle) -> (String, bool) {
        // ResearchDialog.rebuildItems supplies one inventory to both panels. The
        // global list omits zero balances, and keeps its rows even when collapsed.
        let available = self.item_display.rows.iter()
            .find(|row| &row.item == item)
            .map_or(0, |row| row.amount);
        let label = format!(" {} / {}",
            crate::ui::format::format_amount(available.min(amount) as i64, bundle),
            crate::ui::format::format_amount(amount as i64, bundle));
        (label, available > 0)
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
        Bounds::new(self.viewport[0] / 2.0 - 105.0 * s, 6.0 * s, 210.0 * s, 64.0 * s)
    }
    fn root_list(&self, count: usize) -> Bounds {
        let s = self.scale;
        let back = self.selector_back();
        let bottom = back.y + back.height + 12.0 * s;
        let height = (count as f32 * 60.0 * s).min(self.viewport[1] - 2.0 * bottom);
        Bounds::new(
            self.viewport[0] / 2.0 - 150.0 * s,
            (self.viewport[1] - height) / 2.0,
            300.0 * s,
            height,
        )
    }
    fn root_row(&self, pane: Bounds, index: usize) -> Bounds {
        let height = 60.0 * self.scale;
        Bounds::new(
            pane.x, pane.y + pane.height - (index + 1) as f32 * height + self.root_pane.visual_scroll(1),
            pane.width, height,
        )
    }
    fn info_bounds(&self, view: &CampaignView<'_>, id: TechNodeId) -> Bounds {
        let node = self.nodes.iter().find(|node| node.id == id).unwrap();
        let n = self.node_bounds(node);
        let unlocked = view.node_unlocked(id);
        let lines = if !self.shows_requirements(view, id) || view.logic.network_client {
            1
        } else if view.node_selectable(id) {
            let tech = view.tree.get(id);
            tech.requirements
                .iter()
                .zip(&tech.finished_requirements)
                .filter(|(required, finished)| self.debug_show_requirements || required.amount() > finished.amount())
                .count()
                + usize::from(tech.finished_requirements.iter().any(|stack| stack.amount() > 0))
        } else {
            let count = view.tree.get(id).objectives.len();
            (0..count)
                .filter(|&index| {
                    let objective = view.tree.get(id).objectives[index].clone();
                    !objective.complete(view)
                })
                .count()
                + usize::from(count != 0)
        };
        let scale = self.scale * self.zoom;
        let height = (72.0 + lines as f32 * 29.0
            + if self.mobile && !unlocked && !view.logic.network_client { 44.0 } else { 0.0 })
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
        (self.mobile && !view.node_unlocked(id) && !view.logic.network_client)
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
        let [x, y] = self.pointer;
        if self.select_tree {
            if self.selector_back().contains(x, y) {
                return Some(Hit::Back);
            }
            let roots = self.roots(view);
            let pane = self.root_list(roots.len());
            if !pane.contains(x, y) {
                return None;
            }
            return roots.iter()
                .enumerate()
                .find(|(i, _)| self.root_row(pane, *i).contains(x, y))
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
                if view.node_selectable(id) && self.info_button(view, id).contains(x, y) {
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
    fn update_hover(&mut self, view: &CampaignView<'_>) {
        if self.mobile || self.drag_origin.is_some() || self.select_tree {
            return;
        }
        let previous = self.hover_node;
        let [x, y] = self.pointer;
        match self.hit(view) {
            Some(Hit::Node(id)) => self.hover_node = Some(id),
            Some(Hit::Info(_)) => {}
            None if previous.is_some_and(|id| self.info_bounds(view, id).contains(x, y)) => {}
            _ => self.hover_node = None,
        }
        if self.hover_node != previous {
            self.requirement_shine = None;
        }
    }
    /// The tree selector is a separate child dialog with its own keyboard focus.
    pub fn close_from_binding(&mut self) -> Option<ResearchCommand> {
        if self.select_tree { return None; }
        self.shown = false;
        Some(ResearchCommand::Closed)
    }
    pub fn input(&mut self, event: UiInput, view: &CampaignView<'_>) -> Option<ResearchCommand> {
        match event {
            UiInput::KeyEscape => {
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
                if let Some(origin) = self.drag_origin {
                    // ElementGestureListener uses a 20-pixel half tap square, not per-event speed.
                    self.moved |= (x - origin[0]).abs() >= 20.0 || (y - origin[1]).abs() >= 20.0;
                    if self.moved {
                        self.pan[0] += delta[0] / self.zoom;
                        self.pan[1] += delta[1] / self.zoom;
                        self.clamp();
                    }
                }
                self.update_hover(view);
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(view);
                if self.mobile && self.pressed.is_none() && !self.select_tree
                    && !self.hover_node.is_some_and(|id| {
                        self.info_bounds(view, id).contains(self.pointer[0], self.pointer[1])
                    })
                {
                    self.hover_node = None;
                }
                self.drag_origin = (!self.select_tree
                    && (self.pressed.is_none() || matches!(self.pressed, Some(Hit::Node(_)))))
                    .then_some(self.pointer);
                self.moved = false;
            }
            UiInput::PointerUp => {
                self.drag_origin = None;
                if self.moved {
                    self.update_hover(view);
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
                            self.hover_node = None;
                            self.root_pane = ScrollPane::default();
                        }
                        Some(Hit::Root(id)) => {
                            if self.last_node == Some(id) {
                                return None;
                            }
                            self.select_tree = false;
                            self.hover_node = None;
                            self.pan = [0.0, -200.0];
                            self.zoom = 1.0;
                            self.mobile_pans.clear();
                            self.switch_tree(view, id);
                        }
                        Some(Hit::Info(id)) => {
                            return Some(ResearchCommand::ContentInfo(view.tree.get(id).content.clone()));
                        }
                        Some(Hit::Node(id)) if self.mobile && !view.logic.network_client => {
                            self.hover_node = Some(id);
                            self.requirement_shine = None;
                            self.reveal_mobile_info = Some(id);
                        }
                        Some(Hit::Node(id) | Hit::Research(id))
                            if !view.logic.network_client
                                && !view.node_unlocked(id)
                                && view.node_selectable(id) =>
                        {
                            self.pending_requirements = Some((id,
                                view.tree.get(id).finished_requirements.iter()
                                    .map(|stack| stack.amount()).collect()));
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
        metrics: &impl crate::ui::element::TextMetrics,
        content_icons: &dyn ContentIconSource,
    ) {
        if !self.shown {
            return;
        }
        self.clamp();
        self.measured_description = self.hover_node.and_then(|id| {
            let content = view.content(&view.tree.get(id).content);
            (content.description.is_some() && content.inline_description && view.node_selectable(id))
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
            let selectable = view.node_selectable(id);
            let unlocked = view.node_unlocked(id);
            let scale = self.scale * self.zoom;
            let width = |text: &str| metrics.width(text, FontKind::Default, scale);
            let label = if selectable {
                view.content(&view.tree.get(id).content).localized_name.as_str()
            } else { "[accent]???" };
            let mut body_width = width(label);
            if !self.shows_requirements(view, id) || view.logic.network_client {
                body_width = body_width.max(width(view.bundle.resolve(
                    if unlocked { "@completed" } else { "@locked" })));
            } else if selectable {
                let progress = {
                    let node = view.tree.get(id);
                    node.finished_requirements.iter().any(|stack| stack.amount() > 0).then(|| {
                        let mut sum = 0.0_f32;
                        let mut used = 0.0_f32;
                        for (required, finished) in node.requirements.iter().zip(&node.finished_requirements) {
                            sum += view.logic.world.items.resolve(required.borrow().item.as_ref().unwrap()).cost * required.amount() as f32;
                            used += view.logic.world.items.resolve(finished.borrow().item.as_ref().unwrap()).cost * finished.amount() as f32;
                        }
                        ((used / sum * 100.0) as i32).min(99)
                    })
                };
                if let Some(progress) = progress {
                    body_width = body_width.max(width(&view.bundle.format("research.progress", &[&progress.to_string()])));
                }
                let count = {
                    let node = view.tree.get(id);
                    node.requirements.len()
                };
                for index in 0..count {
                    let (required, finished) = {
                        let node = view.tree.get(id);
                        (node.requirements.get(index).unwrap(), node.finished_requirements.get(index).unwrap())
                    };
                    if required.amount() <= finished.amount() && !self.debug_show_requirements {
                        continue;
                    }
                    let amount = if self.debug_show_requirements {
                        required.amount()
                    } else {
                        required.amount() - finished.amount()
                    };
                    let item_ref = required.borrow().item.as_ref().unwrap().clone();
                    let item = view.logic.world.items.resolve(&item_ref);
                    let (label, _) = self.requirement_label(&item_ref, amount, view.bundle);
                    body_width = body_width.max(27.0 * scale + width(&item.localized_name) + width(&label));
                }
            } else {
                let count = view.tree.get(id).objectives.len();
                if count != 0 {
                    body_width = body_width.max(width(view.bundle.resolve("@complete")));
                }
                for index in 0..count {
                    let objective = view.tree.get(id).objectives[index].clone();
                    if !objective.complete(view) {
                        body_width = body_width.max(width(&format!("> {}", objective.display(view, content_icons))) + 27.0 * scale);
                    }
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
        styles.drawables["black9"].draw(
            list,
            Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
            self.scale,
            1.0,
        );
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
            } else if selectable {
                Color::GRAY
            } else {
                rgba(0x454545ff)
            };
            if selectable {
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
        self.draw_node_info(list, view, metrics, content_icons);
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
        self.item_display.draw(
            list,
            item_bounds,
            &view.logic.world.items,
            view.bundle,
            styles,
            metrics,
            self.scale,
            1.0,
        );
        if self.show_tech_select(view) {
            let bounds = self.title();
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            self.draw_root_label(list, view, self.last_node.unwrap(), bounds, true);
        }
        for (right, label) in [(false, "@back"), (true, "@database")] {
            let b = self.footer(right);
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, b, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                view.bundle.resolve(label),
                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        self.draw_tree_selector(list, view, styles);
    }
    fn draw_node_info(
        &self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        metrics: &impl crate::ui::element::TextMetrics,
        content_icons: &dyn ContentIconSource,
    ) {
        if let Some(id) = self.hover_node {
            let b = self.info_bounds(view, id);
            let selectable = view.node_selectable(id);
            let unlocked = view.node_unlocked(id);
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
                self.draw_info_icon(list, "info", [button.x + button.width / 2.0, button.y + button.height / 2.0]);
            }
            if !self.shows_requirements(view, id) || view.logic.network_client {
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
                let progress = {
                    let node = view.tree.get(id);
                    node.finished_requirements.iter().any(|stack| stack.amount() > 0).then(|| {
                        let mut sum = 0.0_f32;
                        let mut used = 0.0_f32;
                        for (required, finished) in node.requirements.iter().zip(&node.finished_requirements) {
                            sum += view.logic.world.items.resolve(required.borrow().item.as_ref().unwrap()).cost * required.amount() as f32;
                            used += view.logic.world.items.resolve(finished.borrow().item.as_ref().unwrap()).cost * finished.amount() as f32;
                        }
                        ((used / sum * 100.0) as i32).min(99)
                    })
                };
                if let Some(progress) = progress {
                    list.color = self.requirement_color(id, None, rgba(0xbfbfbfff));
                    list.text(
                        view.bundle.format("research.progress", &[&progress.to_string()]),
                        [text_x, y], scale, 0.0, align::LEFT, FontKind::Default,
                    );
                    y -= 29.0 * scale;
                }
                let count = {
                    let node = view.tree.get(id);
                    node.requirements.len()
                };
                for index in 0..count {
                    let (required, finished) = {
                        let node = view.tree.get(id);
                        (node.requirements.get(index).unwrap(), node.finished_requirements.get(index).unwrap())
                    };
                    if required.amount() <= finished.amount() && !self.debug_show_requirements {
                        continue;
                    }
                    let amount = if self.debug_show_requirements {
                        required.amount()
                    } else {
                        required.amount() - finished.amount()
                    };
                    let item_ref = required.borrow().item.as_ref().unwrap().clone();
                    let item = view.logic.world.items.resolve(&item_ref);
                    let icon = item.ui_icon.as_ref().unwrap();
                    list.color = WHITE;
                    list.sprite(&icon.name, text_x + 12.0 * scale, y, 24.0 * scale, 24.0 * scale, 0.0);
                    list.color = rgba(0xbfbfbfff);
                    list.text(&item.localized_name, [text_x + 27.0 * scale, y], scale,
                        0.0, align::LEFT, FontKind::Default);
                    let (label, has_item) = self.requirement_label(&item_ref, amount, view.bundle);
                    list.color = self.requirement_color(id, Some(index),
                        if has_item { rgba(0xbfbfbfff) } else { rgba(0xff341cff) });
                    list.text(
                        label,
                        [text_x + 27.0 * scale + metrics.width(&item.localized_name, FontKind::Default, scale), y],
                        scale, 0.0, align::LEFT, FontKind::Default,
                    );
                    y -= 29.0 * scale;
                }
            } else {
                let count = view.tree.get(id).objectives.len();
                if count != 0 {
                    list.text(view.bundle.resolve("@complete"), [text_x, y], scale, 0.0, align::LEFT, FontKind::Default);
                    y -= 29.0 * scale;
                }
                for index in 0..count {
                    let objective = view.tree.get(id).objectives[index].clone();
                    if objective.complete(view) {
                        continue;
                    }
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
                list.color = WHITE;
                list.nine_patch(
                    if !selectable { "button" }
                    else if self.pressed == Some(Hit::Research(id)) { "button-down" }
                    else { "button-over" }, button.rect(), scale,
                );
                list.color = if selectable { WHITE } else { rgba(0x888888ff) };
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
    fn draw_tree_selector(&mut self, list: &mut DrawList, view: &CampaignView<'_>, styles: &Styles) {
        if self.select_tree {
            styles.drawables["black9"].draw(
                list,
                Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
                self.scale,
                1.0,
            );
            list.color = WHITE;
            list.text(
                view.bundle.resolve("@techtree.select"),
                [self.viewport[0] / 2.0, self.viewport[1] - 36.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            let roots = self.roots(view);
            let pane = self.root_list(roots.len());
            let pad = 12.0 * self.scale;
            list.nine_patch("button", [pane.x - pad, pane.y - pad, pane.width + 2.0 * pad, pane.height + 2.0 * pad], self.scale);
            self.root_pane.layout(pane.width, pane.height, [pane.width, roots.len() as f32 * 60.0 * self.scale]);
            list.push_clip(pane.rect());
            for (i, &id) in roots.iter().enumerate() {
                let b = self.root_row(pane, i);
                let state = if self.pressed == Some(Hit::Root(id)) {
                    "down"
                } else if Some(id) == self.last_node {
                    "checked"
                } else if b.contains(self.pointer[0], self.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles.get("flatTogglet").drawable(state).unwrap().draw(list, b, self.scale, 1.0);
                self.draw_root_label(list, view, id, b, false);
            }
            list.pop_clip();
            let back = self.selector_back();
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, back, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                view.bundle.resolve("@back"),
                [back.x + back.width / 2.0, back.y + back.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
    }
}
