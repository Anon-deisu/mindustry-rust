// Source: core/src/mindustry/ui/dialogs/ResearchDialog.java
use crate::{
    ContentId,
    arc::{graphics::Color, events::EventListener, settings::{SettingValue, Settings}},
    content::{
        ContentRegistry, Planets, SectorPresets,
        tech_tree::{TechNodeId, TechNodeSaveContext, TechTree},
    },
    core::{Logic, World, simulation_events::SimulationEvents},
    ctype::{ContentType, ContentValue, RuntimeUnlockContext, UnlockableContent},
    entities::{UnitWorld, application_tasks::ApplicationTask},
    game::{
        ObjectiveContext,
        event_type::{ResearchEvent, UnlockEvent},
    },
    graphics::draw::{DrawList, FontKind, align},
    type_::{ItemSeq, Sector, SectorId},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE, lerp_color, rgba},
        fonts::icon_code,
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
    pub fn research_inventory(&self, root: TechNodeId) -> Vec<(SectorId, ItemSeq)> {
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
        roots
            .into_iter()
            .flat_map(|planet| planet.sectors.iter().map(crate::type_::SectorRef::borrow))
            .filter(|sector| {
                sector.has_base(&self.logic.state)
                    && !sector.is_frozen(&self.logic.state, self.logic.network_client)
            })
            .map(|sector| (sector.key, self.sector_items(&sector)))
            .collect()
    }
    pub fn research_items(&self, root: TechNodeId) -> ItemSeq {
        let mut result = ItemSeq::new(self.logic.world.items.len());
        for (_, inventory) in self.research_inventory(root) {
            inventory.each(&self.logic.world.items, |item, amount| result.add(self.logic.world.items.resolve(&item).id(), amount.max(0)));
        }
        result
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
    fn content_display(&self, content: &ContentValue) -> String {
        self.content(content).localized_name.clone()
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
    pub unlocks: Vec<UnlockEvent>,
    pub research: Option<ResearchEvent>,
    pub used_items: Vec<bool>,
}

struct ResearchSaveContext<'a> {
    view: CampaignView<'a>,
    settings: &'a mut Settings,
}
impl TechNodeSaveContext for ResearchSaveContext<'_> {
    fn save_content_name(&self, content: &ContentValue) -> &str {
        &self.view.content(content).name
    }
    fn save_item_name(&self, item: ContentId) -> &str {
        &self.view.logic.world.items[item as usize].name
    }
    fn save_setting_int(&self, key: &str) -> Option<i32> {
        Some(self.settings.get_int_or(key, 0))
    }
    fn save_set_setting_int(&mut self, key: &str, value: i32) {
        self.settings.put(key, SettingValue::Int(value));
    }
}

/// Executes the original proportional withdrawal against canonical sectors and the live core.
/// Callers publish the returned events after this operation succeeds.
pub fn spend(
    node_id: TechNodeId,
    tree: &mut TechTree,
    logic: &mut Logic,
    planets: &mut Planets,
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
    let root = tree.get(node_id).root_node.unwrap_or(node_id);
    let mut cache = view.research_inventory(root);
    let mut total = view.research_items(root);
    let current = logic
        .state
        .is_campaign()
        .then_some(logic.state.rules.borrow().sector)
        .flatten();
    let core_reference = logic
        .state
        .teams
        .get(logic.player_team)
        .and_then(|team| team.core())
        .cloned();
    let core_capacity = core_reference.as_ref().map(|reference| {
        let state = logic
            .world
            .logistics
            .states
            .get_ref(reference)
            .or_else(|| {
                logic
                    .world
                    .building_ref_parts(&logic.units)
                    .find_payload(reference)
                    .and_then(|payload| payload.logistics.as_deref())
            })
            .expect("Registered core retains its canonical storage state");
        match state {
            crate::world::blocks::distribution::runtime::LogisticsState::Core(core) => {
                core.storage_capacity
            }
            _ => unreachable!("Registered core has canonical CoreBuild storage state"),
        }
    });
    let mut used_items = vec![false; logic.world.items.len()];
    let requirements = tree.get(node_id).requirements.clone();
    for (index, requirement) in requirements.iter().enumerate() {
        let item_reference = requirement.borrow().item.as_ref().unwrap().clone();
        let item_id = logic.world.items.resolve(&item_reference).id();
        let used = (requirement.amount() - tree.get(node_id).finished_requirements.get(index).unwrap().amount())
            .min(total.get(item_id))
            .max(0);
        let current_amount = cache
            .iter()
            .find(|(key, _)| Some(*key) == current)
            .map_or(0, |(_, items)| items.get(item_id));
        let percentage = used as f64 / (total.get(item_id) - current_amount).max(1) as f64;
        let mut remaining = used;
        // Source visits inactive sectors first and the active sector last.
        for active in [false, true] {
            for (key, inventory) in &mut cache {
                if remaining == 0 || (Some(*key) == current) != active {
                    continue;
                }
                let available = inventory.get(item_id);
                if available <= 0 {
                    continue;
                }
                let take = remaining.min(available).min(if active {
                    remaining
                } else {
                    (percentage * available as f64).ceil() as i32
                });
                let planet = &mut planets.all[key.planet as usize];
                let mut sector_borrow = planet.sectors[key.id as usize].borrow_mut();
                let sector = &mut *sector_borrow;
                let live = core_reference
                    .as_ref()
                    .map(|reference| {
                        crate::world::building_ref::BuildingRefPartsMut {
                            buildings: &mut logic.world.buildings,
                            retired_buildings: &mut logic.world.retired_buildings,
                            payloads: &mut logic.world.payloads.states,
                            units: &mut logic.units.units,
                            block_units: &mut logic.units.block_units,
                            retired_units: &mut logic.units.retired_units,
                        }.resolve(reference, None)
                    })
                    .and_then(|core| core.items.as_mut())
                    .map(|items| (items, core_capacity.unwrap()));
                sector.remove_item(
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
                )?;
                inventory.remove(item_id, take);
                remaining -= take;
                tree.get(node_id).finished_requirements.get(index).unwrap().borrow_mut().amount += take;
            }
        }
        total.remove(item_id, used);
        used_items[item_id as usize] |= used > 0;
    }
    let content_value = tree.get(node_id).content.clone();
    let complete = tree
        .get(node_id)
        .requirements
        .iter()
        .zip(&tree.get(node_id).finished_requirements)
        .all(|(required, finished)| finished.amount() >= required.amount());
    let mut unlocks = Vec::new();
    if complete {
        let mut node = Some(node_id);
        while let Some(id) = node {
            let content = campaign_content(
                &logic.world,
                &logic.units,
                &logic.weather.definitions,
                planets,
                presets,
                &tree.get(id).content,
            );
            content.unlock(&mut RuntimeUnlockContext {
                state: &logic.state,
                network_client: logic.network_client,
                settings,
                unlocked_event: |content| unlocks.push(UnlockEvent::new(content)),
            });
            node = tree.get(id).parent;
        }
    }
    tree.reference(node_id).save(&mut ResearchSaveContext {
        view: CampaignView { logic, planets, presets, tree, bundle },
        settings,
    });
    Ok(ResearchOutcome {
        unlocks,
        research: complete.then_some(ResearchEvent::new(content_value)),
        used_items,
    })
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
    dragging: bool,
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
            dragging: false,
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
            self.hover_node = None;
            self.reveal_mobile_info = None;
            self.rebuild_tree(view);
        }
    }
    pub fn update(&mut self, delta_seconds: f32) {
        if self.shown {
            self.item_display.update(delta_seconds);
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
        self.hover_node = None;
        self.reveal_mobile_info = None;
        // shown() switches trees without resetting View pan/scale; only selector clicks reset them.
        self.pending_requirements = None;
        self.requirement_shine = None;
        self.last_node = Some(root);
        self.refresh(view, None);
    }
    pub fn refresh(&mut self, view: &CampaignView<'_>, shine: Option<&[bool]>) {
        self.requirement_shine = self.pending_requirements.take().and_then(|(id, before)| {
            // The existing command handler refreshes after spending. Compare actual canonical
            // stack progress, not item flags: duplicate item requirements can spend differently.
            (shine.is_some() && self.hover_node == Some(id)).then(|| {
                let node = view.tree.get(id);
                let flags = before.iter().enumerate().map(|(index, amount)| {
                    node.finished_requirements.get(index).unwrap().amount() > *amount
                }).collect();
                (id, flags, 0.0)
            })
        });
        let root = self.last_node.unwrap();
        let items = view.research_items(root);
        self.item_display.rebuild(
            &view.logic.world.items,
            (!view.logic.network_client).then_some(&items),
            shine,
        );
        self.rebuild_tree(view);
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
            visible: bool,
        ) -> usize {
            let layout_id = tree.add(TreeNode::new(60.0, 60.0));
            dialog.nodes.push(ViewNode {
                id,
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
                    visible && view.node_unlocked(id),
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
        for (node, layout) in self.nodes.iter_mut().zip(&tree.nodes) {
            node.x = layout.x;
            node.y = layout.y;
            if node.visible {
                min_x = min_x.min(node.x - 30.0);
                min_y = min_y.min(node.y - 30.0);
                max_x = max_x.max(node.x + 30.0);
                max_y = max_y.max(node.y + 30.0);
            }
        }
        self.bounds = Bounds::new(min_x, min_y + 90.0, max_x - min_x, max_y - min_y);
        self.clamp();
    }
    fn clamp(&mut self) {
        let s = self.scale;
        self.pan[0] = self.pan[0].clamp(
            -self.bounds.width - self.bounds.x + 60.0 - self.viewport[0] / (2.0 * s),
            self.viewport[0] / (2.0 * s) - 60.0 - self.bounds.x,
        );
        self.pan[1] = self.pan[1].clamp(
            -self.bounds.height - self.bounds.y + 60.0 - self.viewport[1] / (2.0 * s),
            self.viewport[1] / (2.0 * s) - 60.0 - self.bounds.y,
        );
    }
    fn node_bounds(&self, node: &ViewNode) -> Bounds {
        let s = self.scale * self.zoom;
        Bounds::new(
            self.viewport[0] / 2.0 + (node.x + self.pan[0] - 30.0) * s,
            self.viewport[1] / 2.0 + (node.y + self.pan[1] - 30.0) * s,
            60.0 * s,
            60.0 * s,
        )
    }
    fn footer(&self, right: bool) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 + if right { 0.0 } else { -210.0 * self.scale },
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn title(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 150.0 * self.scale,
            self.viewport[1] - 60.0 * self.scale,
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
    fn root_row(&self, index: usize) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 150.0 * self.scale,
            self.viewport[1] / 2.0 + 120.0 * self.scale - (index + 1) as f32 * 60.0 * self.scale,
            300.0 * self.scale,
            60.0 * self.scale,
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
            if self.footer(false).contains(x, y) {
                return Some(Hit::Back);
            }
            return self
                .roots(view)
                .iter()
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
                if self.dragging {
                    self.pan[0] += delta[0] / (self.scale * self.zoom);
                    self.pan[1] += delta[1] / (self.scale * self.zoom);
                    self.moved |= delta[0].abs() + delta[1].abs() > 2.0;
                    self.clamp();
                }
                if !self.mobile && !self.dragging && !self.select_tree {
                    let previous = self.hover_node;
                    match self.hit(view) {
                        Some(Hit::Node(id)) => self.hover_node = Some(id),
                        Some(Hit::Items | Hit::ItemPane) => self.hover_node = None,
                        _ if self
                            .hover_node
                            .is_some_and(|id| self.info_bounds(view, id).contains(x, y)) => {}
                        _ => self.hover_node = None,
                    }
                    if self.hover_node != previous {
                        self.requirement_shine = None;
                    }
                }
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
                self.dragging =
                    self.pressed.is_none() || matches!(self.pressed, Some(Hit::Node(_)));
                self.moved = false;
            }
            UiInput::PointerUp => {
                self.dragging = false;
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
                        Some(Hit::RootSelect) => self.select_tree = true,
                        Some(Hit::Root(id)) => {
                            if self.last_node == Some(id) {
                                return None;
                            }
                            self.last_node = Some(id);
                            self.select_tree = false;
                            self.hover_node = None;
                            self.pan = [0.0, -200.0];
                            self.zoom = 1.0;
                            self.mobile_pans.clear();
                            self.refresh(view, None);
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
                if self.hit(view) == Some(Hit::ItemPane) && self.item_display.scroll_rows(amount) {
                    return None;
                }
                self.zoom = (self.zoom - amount / 10.0 * self.zoom).clamp(0.25, 1.0);
                self.clamp();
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
                        body_width = body_width.max(width(&format!("> {}", objective.display(view))) + 27.0 * scale);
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
                self.mobile_pans.push(((right - self.viewport[0]) / self.scale, 0.0));
            }
        }
        styles.drawables["black9"].draw(
            list,
            Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
            self.scale,
            1.0,
        );
        for node in &self.nodes {
            if !node.visible {
                continue;
            }
            let from = self.node_bounds(node);
            let a = [from.x + from.width / 2.0, from.y + from.height / 2.0];
            for child in self
                .nodes
                .iter()
                .filter(|child| child.visible && view.tree.get(child.id).parent == Some(node.id))
            {
                let to = self.node_bounds(child);
                let b = [to.x + to.width / 2.0, to.y + to.height / 2.0];
                list.color = if view.node_unlocked(node.id)
                    && view.node_unlocked(child.id)
                {
                    rgba(0xffd37fff)
                } else {
                    rgba(0x454545ff)
                };
                list.stroke = 4.0 * self.scale * self.zoom;
                if ((node.y - child.y).abs() - (node.x - child.x).abs()).abs() <= 1.0
                    && (node.x - child.x).abs() + (node.y - child.y).abs() <= 180.0
                {
                    list.line(a, b);
                } else {
                    list.line(a, [b[0], a[1]]);
                    list.line([b[0], a[1]], b);
                }
            }
        }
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
                if unlocked {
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
                rgba(0x888888ff)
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
        self.draw_node_info(list, view, metrics);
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
            let root = view.tree.get(self.last_node.unwrap());
            let name = root.name.as_deref().unwrap();
            list.color = rgba(0xffd37fff);
            list.text(
                view.bundle.resolve(&format!("@techtree.{name}")),
                [self.viewport[0] / 2.0, bounds.y + bounds.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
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
                    let text = format!("> {}", objective.display(view));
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
    fn draw_tree_selector(&self, list: &mut DrawList, view: &CampaignView<'_>, styles: &Styles) {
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
            for (i, id) in self.roots(view).iter().enumerate() {
                let b = self.root_row(i);
                let root = view.tree.get(*id);
                styles
                    .get("flatTogglet")
                    .drawable(if Some(*id) == self.last_node {
                        "checked"
                    } else {
                        "up"
                    })
                    .unwrap()
                    .draw(list, b, self.scale, 1.0);
                list.color = WHITE;
                list.text(
                    view.bundle
                        .resolve(&format!("@techtree.{}", root.name.as_deref().unwrap())),
                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            let back = self.footer(false);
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
