// Source: core/src/mindustry/ui/dialogs/ResearchDialog.java
use crate::{
    ContentId,
    arc::{events::EventListener, graphics::Color, math::Interp, settings::Settings},
    content::{
        ContentRegistry, Planets, SectorPresets, TechNode,
        runtime_context::{RuntimeTechSaveContext, UnlockableRef, unlockable_content_name},
        tech_tree::{TechNodeId, TechTree},
    },
    core::{Logic, simulation_events::SimulationEvents},
    ctype::{ContentValue, RuntimeUnlockContext},
    entities::application_tasks::ApplicationTask,
    game::{
        ObjectiveContext,
        event_type::{ResearchEvent, UnlockEvent},
    },
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    type_::{ItemSeq, Sector, SectorId},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE, lerp_color, rgba},
        fonts::{ContentIcons, icon_code},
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
pub use crate::content::runtime_context::unlockable_content_value as campaign_content;

impl CampaignView<'_> {
    pub fn content(&self, content: &ContentValue) -> UnlockableRef<'_> {
        campaign_content(
            &self.logic.world,
            &self.logic.units,
            &self.logic.weather.definitions,
            self.planets,
            self.presets,
            content,
        )
    }
    pub fn sector(&self, key: SectorId) -> &Sector {
        &self.planets.all[key.planet as usize].sectors[key.id as usize]
    }
    /// UnlockableContent.unlocked: the planet dialog includes local unlocks even as a client.
    pub fn unlocked_local(&self, content: &ContentValue) -> bool {
        self.content(content).unlocked_rules(
            self.logic.network_client,
            &self.logic.state.rules.researched,
        )
    }
    /// UnlockableContent.unlockedHost: research costs and objectives follow the host.
    pub fn unlocked(&self, content: &ContentValue) -> bool {
        self.content(content).unlocked_now_host_rules(
            true,
            self.logic.network_client,
            &self.logic.state.rules.researched,
        )
    }
    pub fn live_core(&self) -> Option<&crate::world::modules::ItemModule> {
        self.logic
            .state
            .teams
            .get(self.logic.state.rules.default_team)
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
            self.logic.world.items.len(),
            self.live_core(),
        )
    }
    pub fn research_inventory(&self, root: TechNodeId) -> Vec<(SectorId, ItemSeq)> {
        let node = self.tree.get(root);
        let mut roots: Vec<_> = self
            .planets
            .all
            .iter()
            .filter(|planet| planet.tech_tree == Some(root) || node.planet == Some(planet.id))
            .collect();
        // ResearchDialog.rebuildItems uses Serpulo for a root with no associated planet.
        if roots.is_empty() {
            roots.push(&self.planets.all[Planets::SERPULO as usize]);
        }
        roots
            .into_iter()
            .flat_map(|planet| planet.sectors.iter())
            .filter(|sector| {
                sector.has_base(&self.logic.state)
                    && !sector.is_frozen(&self.logic.state, self.logic.network_client)
            })
            .map(|sector| (sector.key, self.sector_items(sector)))
            .collect()
    }
    pub fn research_items(&self, root: TechNodeId) -> ItemSeq {
        self.inventory_total(&self.research_inventory(root))
    }
    fn inventory_total(&self, sectors: &[(SectorId, ItemSeq)]) -> ItemSeq {
        let mut result = ItemSeq::new(self.logic.world.items.len());
        for (_, inventory) in sectors {
            inventory.each(|item, amount| result.add(item, amount.max(0)));
        }
        result
    }
    pub fn node_selectable(&self, node: TechNodeId) -> bool {
        let node = self.tree.get(node);
        self.unlocked(&node.content)
            || node
                .objectives
                .iter()
                .all(|objective| objective.complete(self))
    }
    fn progress_text(&self, node: &TechNode) -> Option<String> {
        if !node
            .finished_requirements
            .iter()
            .any(|stack| stack.amount > 0)
        {
            return None;
        }
        let mut total = 0.0_f32;
        let mut used = 0.0_f32;
        for (required, finished) in node.requirements.iter().zip(&node.finished_requirements) {
            total += self.logic.world.items[required.item as usize].cost * required.amount as f32;
            used += self.logic.world.items[finished.item as usize].cost * finished.amount as f32;
        }
        let percent = ((used / total * 100.0) as i32).min(99);
        Some(
            self.bundle
                .format("research.progress", &[&percent.to_string()]),
        )
    }
}
impl ObjectiveContext for CampaignView<'_> {
    fn unlocked_host(&self, content: &ContentValue) -> bool {
        self.unlocked(content)
    }
    fn research_parent(&self, content: &ContentValue) -> Option<ContentValue> {
        self.content(content)
            .tech_node
            .and_then(|node| self.tree.get(node).parent)
            .map(|parent| self.tree.get(parent).content.clone())
    }
    fn content_localized_name(&self, content: &ContentValue) -> String {
        self.content(content).localized_name.clone()
    }
    fn content_name(&self, content: &ContentValue) -> &str {
        unlockable_content_name(
            &self.logic.world,
            &self.logic.units,
            &self.logic.weather.definitions,
            &self.planets.all,
            &self.presets.all,
            content,
        )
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
            .iter()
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
    pub used_requirements: Vec<bool>,
}

/// Executes the original proportional withdrawal against canonical sectors and the live core.
/// Callers publish the returned events after this operation succeeds.
pub fn spend(
    root: TechNodeId,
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
        || view.unlocked(&tree.get(node_id).content)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Research is not available for this node",
        ));
    }
    // ResearchDialog.lastNode owns the inventory. Mod postreads can attach a
    // parent to an already constructed TechNode without assigning rootNode.
    let mut cache = view.research_inventory(root);
    let mut total = view.inventory_total(&cache);
    let current = logic
        .state
        .is_campaign()
        .then_some(logic.state.rules.sector)
        .flatten();
    let core_reference = logic
        .state
        .teams
        .get(logic.state.rules.default_team)
        .and_then(|team| team.core())
        .cloned();
    let core_capacity = core_reference.as_ref().map(|reference| {
        crate::game::sector_info::core_storage_capacity(&logic.world, &logic.units, reference)
    });
    let mut used_items = vec![false; logic.world.items.len()];
    let requirements = tree.get(node_id).requirements.clone();
    let mut used_requirements = vec![false; requirements.len()];
    for (index, requirement) in requirements.iter().enumerate() {
        let used = (requirement.amount - tree.get(node_id).finished_requirements[index].amount)
            .min(total.get(requirement.item))
            .max(0);
        if used == 0 {
            continue;
        }
        let current_amount = cache
            .iter()
            .find(|(key, _)| Some(*key) == current)
            .map_or(0, |(_, items)| items.get(requirement.item));
        let percentage = used as f64 / (total.get(requirement.item) - current_amount).max(1) as f64;
        let mut remaining = used;
        // Source visits inactive sectors first and the active sector last.
        for active in [false, true] {
            for (key, inventory) in &mut cache {
                if remaining == 0 || (Some(*key) == current) != active {
                    continue;
                }
                let available = inventory.get(requirement.item);
                if available <= 0 {
                    continue;
                }
                let take = remaining.min(available).min(if active {
                    remaining
                } else {
                    (percentage * available as f64).ceil() as i32
                });
                let planet = &mut planets.all[key.planet as usize];
                let sector = &mut planet.sectors[key.id as usize];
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
                        }
                        .resolve(reference, None)
                    })
                    .and_then(|core| core.items.as_mut())
                    .map(|items| (items, core_capacity.unwrap()));
                sector.remove_item(
                    requirement.item,
                    take,
                    &logic.state,
                    logic.network_client,
                    live,
                    &planet.unlockable.mappable.name,
                    settings,
                    registry,
                    &logic.world.blocks,
                )?;
                inventory.remove(requirement.item, take);
                remaining -= take;
                tree.get_mut(node_id).finished_requirements[index].amount += take;
            }
        }
        total.remove(requirement.item, used);
        used_requirements[index] = true;
        used_items[requirement.item as usize] = true;
    }
    let content_value = tree.get(node_id).content.clone();
    let complete = tree
        .get(node_id)
        .requirements
        .iter()
        .zip(&tree.get(node_id).finished_requirements)
        .all(|(required, finished)| finished.amount >= required.amount);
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
                unlocked_event: |content| unlocks.push(UnlockEvent { content }),
            });
            node = tree.get(id).parent;
        }
    }
    tree.get(node_id).save(&mut RuntimeTechSaveContext {
        world: &logic.world,
        units: &logic.units,
        weathers: &logic.weather.definitions,
        planets: &planets.all,
        presets: &presets.all,
        settings,
    });
    Ok(ResearchOutcome {
        unlocks,
        research: complete.then_some(ResearchEvent {
            content: content_value,
        }),
        used_items,
        used_requirements,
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
    preferred_root: Option<TechNodeId>,
    items: ItemSeq,
    requirement_shine: Option<(Vec<bool>, f32)>,
    nodes: Vec<ViewNode>,
    bounds: Bounds,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    drag_start: Option<[f32; 2]>,
    pinch: super::planet_dialog::CampaignPinch,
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
            preferred_root: None,
            items: ItemSeq::new(0),
            requirement_shine: None,
            nodes: Vec::new(),
            bounds: Bounds::default(),
            viewport: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            drag_start: None,
            pinch: Default::default(),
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
                context
                    .world
                    .app_tasks
                    .post(ApplicationTask::Runnable(Rc::new(move || ready.set(true))));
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
            if let Some((_, age)) = &mut self.requirement_shine {
                *age += delta_seconds;
                if *age >= 0.75 {
                    self.requirement_shine = None;
                }
            }
            for (distance, age) in &mut self.mobile_pans {
                let next = (*age + delta_seconds / 0.1).min(1.0);
                self.pan[0] -= *distance * (Interp::FADE.apply(next) - Interp::FADE.apply(*age));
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
            .or_else(|| view.logic.state.rules.sector.map(|sector| sector.planet))
            .and_then(|planet| view.planets.all[planet as usize].tech_tree);
        self.shown = true;
        self.pinch = Default::default();
        self.select_tree = false;
        self.reveal_mobile_info = None;
        self.last_node = self
            .preferred_root
            .or(self.last_node)
            .or(Some(view.tree.roots[0]));
        self.refresh(view, None);
    }
    pub fn refresh(&mut self, view: &CampaignView<'_>, outcome: Option<&ResearchOutcome>) {
        self.items = view.research_items(self.last_node.unwrap());
        self.item_display.rebuild(
            &view.logic.world.items,
            (!view.logic.network_client).then_some(&self.items),
            outcome.map(|payment| payment.used_items.as_slice()),
        );
        if outcome.is_none_or(|payment| payment.research.is_some()) {
            self.hover_node = None;
            self.rebuild_tree(view);
        }
        self.requirement_shine = outcome
            .filter(|payment| {
                self.hover_node.is_some() && payment.used_requirements.contains(&true)
            })
            .map(|payment| (payment.used_requirements.clone(), 0.0));
    }
    fn requirement_color(&self, index: Option<usize>, target: Color) -> Color {
        match &self.requirement_shine {
            Some((flags, age)) if index.is_none_or(|i| flags[i]) => {
                lerp_color(Pal::ACCENT, target, Interp::FADE.apply(*age / 0.75))
            }
            _ => target,
        }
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
                parent,
                visible,
                x: 0.0,
                y: 0.0,
            });
            if let Some(parent) = parent {
                tree.add_child(parent, layout_id);
            }
            for &child in &view.tree.get(id).children {
                add(
                    dialog,
                    tree,
                    view,
                    child,
                    Some(layout_id),
                    visible && view.unlocked(&view.tree.get(id).content),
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
    fn show_tech_select(&self, view: &CampaignView<'_>) -> bool {
        view.tree
            .roots
            .iter()
            .filter(|&&id| {
                let root = view.tree.get(id);
                !root.requires_unlock || view.unlocked(&root.content)
            })
            .nth(1)
            .is_some()
    }
    fn roots(&self, view: &CampaignView<'_>) -> Vec<TechNodeId> {
        view.tree
            .roots
            .iter()
            .copied()
            .filter(|id| {
                let root = view.tree.get(*id);
                !root.requires_unlock
                    || view.unlocked(&root.content)
                    || Some(*id) == self.preferred_root
            })
            .collect()
    }
    fn root_row(&self, index: usize) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 150.0 * self.scale,
            self.viewport[1] / 2.0 + 120.0 * self.scale - (index + 1) as f32 * 60.0 * self.scale,
            300.0 * self.scale,
            60.0 * self.scale,
        )
    }
    fn draw_root(
        &self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        id: TechNodeId,
        row: Bounds,
        color: Color,
    ) {
        let root = view.tree.get(id);
        let name = root.name.as_deref();
        let size = 32.0 * self.scale;
        let icon_bounds = Bounds::new(
            row.x + 12.0 * self.scale,
            row.y + (row.height - size) / 2.0,
            size,
            size,
        );
        if let Some(icon) = &root.icon {
            icon.draw(list, icon_bounds, self.scale, 1.0);
        } else if let Some(icon) = &view.content(&root.content).ui_icon {
            list.color = WHITE;
            list.sprite(
                &icon.name,
                icon_bounds.x + size / 2.0,
                icon_bounds.y + size / 2.0,
                size,
                size,
                0.0,
            );
        }
        list.color = color;
        list.text(
            view.bundle
                .get(&format!("techtree.{}", name.unwrap_or("null")))
                .or(name)
                .unwrap_or_default(),
            [row.x + row.width / 2.0, row.y + row.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    fn requirement_rows<'a>(
        &self,
        node: &'a TechNode,
    ) -> impl Iterator<Item = (usize, ContentId, i32)> + 'a {
        let debug = self.debug_show_requirements;
        node.requirements
            .iter()
            .zip(&node.finished_requirements)
            .enumerate()
            .filter_map(move |(index, (required, finished))| {
                let amount = if debug {
                    required.amount
                } else {
                    required.amount - finished.amount
                };
                (debug || amount > 0).then_some((index, required.item, amount))
            })
    }
    fn info_bounds(&self, view: &CampaignView<'_>, id: TechNodeId) -> Bounds {
        let node = self.nodes.iter().find(|node| node.id == id).unwrap();
        let n = self.node_bounds(node);
        let tech = view.tree.get(id);
        let unlocked = view.unlocked(&tech.content);
        let lines = if (unlocked && !self.debug_show_requirements) || view.logic.network_client {
            1
        } else if view.node_selectable(id) {
            self.requirement_rows(tech).count()
                + usize::from(
                    tech.finished_requirements
                        .iter()
                        .any(|stack| stack.amount > 0),
                )
        } else {
            tech.objectives
                .iter()
                .filter(|objective| !objective.complete(view))
                .count()
                + usize::from(!tech.objectives.is_empty())
        };
        let scale = self.scale * self.zoom;
        let height = (72.0
            + lines as f32 * 29.0
            + if self.mobile && !unlocked && !view.logic.network_client {
                44.0
            } else {
                0.0
            })
            * scale
            + self.description_height(id);
        Bounds::new(
            n.x + n.width,
            n.y + n.height - height,
            self.measured_info_width
                .filter(|(node, _)| *node == id)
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
        (self.mobile && !view.unlocked(&view.tree.get(id).content) && !view.logic.network_client)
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
        let bottom = self.research_button(view, id).map_or(
            info.y + 8.0 * scale + self.description_height(id),
            |button| button.y + button.height,
        );
        Bounds::new(
            info.x + 8.0 * scale,
            bottom,
            50.0 * scale,
            info.y + info.height - 8.0 * scale - bottom,
        )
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
        if !view.logic.network_client && self.item_display.header.contains(x, y) {
            return Some(Hit::Items);
        }
        if !view.logic.network_client && self.item_display.pane_hit(self.pointer) {
            return Some(Hit::ItemPane);
        }
        if let Some(id) = self.hover_node {
            let info = self.info_bounds(view, id);
            if info.contains(x, y) {
                if self
                    .research_button(view, id)
                    .is_some_and(|button| button.contains(x, y))
                {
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
    pub fn touch(
        &mut self,
        id: u64,
        phase: crate::input::TouchPhase,
        point: [f32; 2],
        time_ns: u64,
        accepts: bool,
    ) {
        if let Some((zoom, initial, distance)) =
            self.pinch.update(id, phase, point, time_ns, accepts && !self.select_tree, self.zoom)
        {
            self.zoom = (distance / initial * zoom).clamp(0.25, 1.0);
            self.clamp();
        }
        if self.pinch.active() || phase == crate::input::TouchPhase::Cancel {
            self.moved = true;
        }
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
                if self.pressed == Some(Hit::ItemPane) && !self.pinch.active() {
                    self.item_display.scroll.drag(self.pointer);
                }
                if let Some([start_x, start_y]) = self.drag_start && !self.pinch.active() {
                    // Arc's ElementGestureListener pans after leaving the tap rectangle.
                    self.moved |= (x - start_x).abs() >= 20.0 || (y - start_y).abs() >= 20.0;
                    if self.moved {
                        self.pan[0] += delta[0] / (self.scale * self.zoom);
                        self.pan[1] += delta[1] / (self.scale * self.zoom);
                        self.clamp();
                    }
                }
                if !self.mobile && self.drag_start.is_none() && !self.select_tree {
                    let previous = self.hover_node;
                    match self.hit(view) {
                        Some(Hit::Node(id)) => self.hover_node = Some(id),
                        _ if self
                            .hover_node
                            .is_some_and(|id| self.info_bounds(view, id).contains(x, y)) => {}
                        _ => self.hover_node = None,
                    }
                    if previous != self.hover_node {
                        self.requirement_shine = None;
                    }
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(view);
                if self.pressed == Some(Hit::ItemPane) {
                    self.item_display.scroll.press(self.pointer, true);
                }
                if self.mobile
                    && self.pressed.is_none()
                    && !self.select_tree
                    && !self.hover_node.is_some_and(|id| {
                        self.info_bounds(view, id)
                            .contains(self.pointer[0], self.pointer[1])
                    })
                {
                    self.hover_node = None;
                    self.requirement_shine = None;
                }
                self.drag_start = (!self.select_tree
                    && matches!(self.pressed, None | Some(Hit::Node(_))))
                .then_some(self.pointer);
                self.moved = false;
            }
            UiInput::PointerUp => {
                self.drag_start = None;
                if self.pressed == Some(Hit::ItemPane) {
                    self.item_display.scroll.release(self.pointer);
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
                        Some(Hit::RootSelect) => self.select_tree = true,
                        Some(Hit::Root(id)) => {
                            if self.last_node == Some(id) {
                                return None;
                            }
                            self.last_node = Some(id);
                            self.select_tree = false;
                            self.pan = [0.0, -200.0];
                            self.zoom = 1.0;
                            self.mobile_pans.clear();
                            self.refresh(view, None);
                        }
                        Some(Hit::Info(id)) => {
                            return Some(ResearchCommand::ContentInfo(
                                view.tree.get(id).content.clone(),
                            ));
                        }
                        Some(Hit::Node(id)) if self.mobile => {
                            self.hover_node = Some(id);
                            self.requirement_shine = None;
                            self.reveal_mobile_info = Some(id);
                        }
                        Some(Hit::Node(id) | Hit::Research(id))
                            if !view.logic.network_client
                                && !view.unlocked(&view.tree.get(id).content)
                                && view.node_selectable(id) =>
                        {
                            return Some(ResearchCommand::Spend(id));
                        }
                        Some(Hit::Items) => self.item_display.toggle(),
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } if !self.select_tree => {
                if self.hit(view) == Some(Hit::ItemPane) && self.item_display.wheel(amount) {
                    return None;
                }
                self.zoom = (self.zoom + amount / 10.0 * self.zoom).clamp(0.25, 1.0);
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
        icons: &ContentIcons,
        assets: &impl crate::ui::menu_builder::MenuAssetSource,
    ) {
        if !self.shown {
            return;
        }
        self.clamp();
        let items = &self.items;
        self.measured_description = self.hover_node.and_then(|id| {
            let content = view.content(&view.tree.get(id).content);
            (content.description.is_some()
                && content.inline_description
                && view.node_selectable(id))
            .then(|| content.display_description(|name| view.bundle.format("mod.display", &[name])))
            .flatten()
            .map(|description| {
                let scale = self.scale * self.zoom;
                (
                    id,
                    metrics.wrapped_height(&description, FontKind::Default, scale, 270.0 * scale)
                        + 12.0 * scale,
                )
            })
        });
        self.measured_info_width = self.hover_node.map(|id| {
            let node = view.tree.get(id);
            let selectable = view.node_selectable(id);
            let unlocked = view.unlocked(&node.content);
            let scale = self.scale * self.zoom;
            let width = |text: &str| metrics.width(text, FontKind::Default, scale);
            let content = view.content(&node.content);
            let mut body_width = width(if selectable {
                &content.localized_name
            } else {
                "[accent]???"
            });
            if (unlocked && !self.debug_show_requirements) || view.logic.network_client {
                body_width = body_width.max(width(view.bundle.resolve(if unlocked {
                    "@completed"
                } else {
                    "@locked"
                })));
            } else if selectable {
                if let Some(text) = view.progress_text(node) {
                    body_width = body_width.max(width(&text));
                }
                for (_, item_id, amount) in self.requirement_rows(node) {
                    let available = items.get(item_id).min(amount);
                    let item = &view.logic.world.items[item_id as usize];
                    body_width = body_width.max(
                        27.0 * scale
                            + width(&format!(
                                "{} {} / {}",
                                item.localized_name,
                                crate::ui::format::format_amount(available as i64, view.bundle),
                                crate::ui::format::format_amount(amount as i64, view.bundle)
                            )),
                    );
                }
            } else if !node.objectives.is_empty() {
                body_width = body_width.max(width(view.bundle.resolve("@complete")));
                for objective in node
                    .objectives
                    .iter()
                    .filter(|objective| !objective.complete(view))
                {
                    body_width = body_width.max(
                        width(&format!("> {}", objective.display(view, icons))) + 27.0 * scale,
                    );
                }
            }
            let mut panel_width = body_width + if selectable { 84.0 } else { 34.0 } * scale;
            if self.description_height(id) > 0.0 {
                panel_width = panel_width.max(294.0 * scale);
            }
            if self.mobile && !unlocked && !view.logic.network_client {
                panel_width =
                    panel_width.max(width(view.bundle.resolve("@research")) + 64.0 * scale);
            }
            (id, panel_width)
        });
        if let Some(id) = self
            .reveal_mobile_info
            .take()
            .filter(|id| self.hover_node == Some(*id))
        {
            let info = self.info_bounds(view, id);
            let right =
                (info.x + info.width - self.viewport[0] / 2.0) / self.zoom + self.viewport[0] / 2.0;
            if right > self.viewport[0] {
                self.mobile_pans
                    .push(((right - self.viewport[0]) / self.scale, 0.0));
            }
        }
        styles.drawables["black9"].draw(
            list,
            Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
            self.scale,
            1.0,
        );
        // Draw locked edges first, matching the two layers in View.drawChildren.
        for locked in [true, false] {
            list.color = if locked { Pal::GRAY } else { Pal::ACCENT };
            list.stroke = 4.0 * self.scale * self.zoom;
            for child in self.nodes.iter().filter(|child| child.visible) {
                let Some(parent) = child.parent else { continue };
                let node = &self.nodes[parent];
                if (!view.unlocked(&view.tree.get(node.id).content)
                    || !view.unlocked(&view.tree.get(child.id).content))
                    != locked
                {
                    continue;
                }
                let from = self.node_bounds(node);
                let a = [from.x + from.width / 2.0, from.y + from.height / 2.0];
                let to = self.node_bounds(child);
                let b = [to.x + to.width / 2.0, to.y + to.height / 2.0];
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
        let hover = (!self.mobile).then(|| self.hit(view)).flatten();
        for node in &self.nodes {
            if !node.visible {
                continue;
            }
            let tech = view.tree.get(node.id);
            let content = view.content(&tech.content);
            let bounds = self.node_bounds(node);
            let unlocked = view.unlocked(&tech.content);
            let selectable = view.node_selectable(node.id);
            list.color = WHITE;
            list.nine_patch(
                if hover == Some(Hit::Node(node.id)) {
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
                Pal::GRAY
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
                image_transform.set_affine(self.zoom, 0.0, bounds.x, 0.0, self.zoom, bounds.y);
                list.transform.mul(&image_transform);
                list.glyph_region_fit(
                    icon_code("lock").unwrap(),
                    FontKind::Icon,
                    [
                        14.0 * self.scale,
                        14.0 * self.scale,
                        32.0 * self.scale,
                        32.0 * self.scale,
                    ],
                );
                list.transform = parent_transform;
            }
        }
        if let Some(id) = self.hover_node {
            let b = self.info_bounds(view, id);
            let node = view.tree.get(id);
            let selectable = view.node_selectable(id);
            let unlocked = view.unlocked(&node.content);
            let scale = self.scale * self.zoom;
            let text_x = b.x + if selectable { 67.0 } else { 17.0 } * scale;
            let mut y = b.y + b.height - 56.0 * scale;
            list.color = WHITE;
            list.nine_patch("button", b.rect(), scale);
            let content = view.content(&node.content);
            list.text(
                if selectable {
                    &content.localized_name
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
                self.draw_info_icon(
                    list,
                    "info",
                    [
                        button.x + button.width / 2.0,
                        button.y + button.height / 2.0,
                    ],
                );
            }
            if (unlocked && !self.debug_show_requirements) || view.logic.network_client {
                if !unlocked {
                    list.color = crate::graphics::Pal::REMOVE;
                }
                list.text(
                    view.bundle
                        .resolve(if unlocked { "@completed" } else { "@locked" }),
                    [text_x, y],
                    scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            } else if selectable {
                if let Some(text) = view.progress_text(node) {
                    list.color = self.requirement_color(None, Color::LIGHT_GRAY);
                    list.text(
                        text,
                        [text_x, y],
                        scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    y -= 29.0 * scale;
                }
                for (index, item_id, amount) in self.requirement_rows(node) {
                    let item = &view.logic.world.items[item_id as usize];
                    let icon = item.ui_icon.as_ref().unwrap();
                    list.color = WHITE;
                    list.sprite(
                        &icon.name,
                        text_x + 12.0 * scale,
                        y,
                        24.0 * scale,
                        24.0 * scale,
                        0.0,
                    );
                    list.color = rgba(0xbfbfbfff);
                    list.text(
                        &item.localized_name,
                        [text_x + 27.0 * scale, y],
                        scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    let target = if items.has(item_id) {
                        Color::LIGHT_GRAY
                    } else {
                        Color::SCARLET
                    };
                    list.color = self.requirement_color(Some(index), target);
                    list.text(
                        format!(
                            " {} / {}",
                            crate::ui::format::format_amount(
                                items.get(item_id).min(amount) as i64,
                                view.bundle
                            ),
                            crate::ui::format::format_amount(amount as i64, view.bundle)
                        ),
                        [
                            text_x
                                + 27.0 * scale
                                + metrics.width(&item.localized_name, FontKind::Default, scale),
                            y,
                        ],
                        scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    y -= 29.0 * scale;
                }
            } else if !node.objectives.is_empty() {
                list.text(
                    view.bundle.resolve("@complete"),
                    [text_x, y],
                    scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                y -= 29.0 * scale;
                for objective in node
                    .objectives
                    .iter()
                    .filter(|objective| !objective.complete(view))
                {
                    let text = format!("> {}", objective.display(view, icons));
                    let width = metrics.width(&text, FontKind::Default, scale);
                    list.color = rgba(0xbfbfbfff);
                    list.text(
                        text,
                        [text_x, y],
                        scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.color = rgba(0xff341cff);
                    self.draw_info_icon(list, "cancel", [text_x + width + 15.0 * scale, y]);
                    y -= 29.0 * scale;
                }
            }
            if let Some((_, height)) = self.measured_description.filter(|(node, _)| *node == id) {
                list.color = rgba(0xbfbfbfff);
                list.text_wrapped(
                    content
                        .display_description(|name| view.bundle.format("mod.display", &[name]))
                        .unwrap(),
                    [b.x + 12.0 * scale, b.y + height - 6.0 * scale],
                    270.0 * scale,
                    scale,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
            }
            if let Some(button) = self.research_button(view, id) {
                list.color = WHITE;
                list.nine_patch(
                    if !selectable {
                        "button"
                    } else if self.pressed == Some(Hit::Research(id)) {
                        "button-down"
                    } else {
                        "button-over"
                    },
                    button.rect(),
                    scale,
                );
                list.color = if selectable { WHITE } else { Color::GRAY };
                let label = view.bundle.resolve("@research");
                let width = metrics.width(label, FontKind::Default, scale);
                let center = [
                    button.x + button.width / 2.0,
                    button.y + button.height / 2.0,
                ];
                self.draw_info_icon(
                    list,
                    "ok",
                    [center[0] - width / 2.0 - 16.0 * scale, center[1]],
                );
                list.text(
                    label,
                    [center[0] + 16.0 * scale, center[1]],
                    scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        let show_tech_select = self.show_tech_select(view);
        let item_margin = if self.viewport[1] > self.viewport[0] && show_tech_select {
            60.0 * self.scale
        } else {
            0.0
        };
        let bottom = self.footer(false).y + self.footer(false).height;
        let item_bounds = Bounds::new(
            0.0,
            bottom,
            self.viewport[0],
            self.viewport[1] - item_margin - bottom,
        );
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
            self.pointer,
            self.pressed == Some(Hit::Items),
        );
        if show_tech_select {
            let bounds = self.title();
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            self.draw_root(list, view, self.last_node.unwrap(), bounds, Pal::ACCENT);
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
                styles
                    .get("flatTogglet")
                    .drawable(if Some(*id) == self.last_node {
                        "checked"
                    } else {
                        "up"
                    })
                    .unwrap()
                    .draw(list, b, self.scale, 1.0);
                self.draw_root(list, view, *id, b, WHITE);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        content::{Items, runtime_context::RuntimeTechContext},
        core::ContentLoader,
        ctype::ContentType,
        game::Objective,
        type_::ItemStack,
    };

    #[test]
    fn reparented_node_spends_from_the_displayed_tree_and_shines_per_stack() {
        let mut loader = ContentLoader::new();
        let base = loader.create_base_content().unwrap();
        let mut logic = Logic::new(
            base.world,
            base.statuses,
            loader.registry.count(ContentType::Unit),
        );
        let mut planets = base.planets;
        let mut presets = SectorPresets {
            all: vec![],
            submissions: Default::default(),
        };
        let mut settings = Settings::new();
        let mut bundle = Bundle::default();
        bundle.put("requirement.research", "Research {0}");
        bundle.put("requirement.produce", "Produce {0}");
        let icons = ContentIcons::load_headless(
            "57344=silicon|item-silicon-ui\n57345=copper|item-copper-ui",
        )
        .unwrap();
        logic.world.items[Items::SILICON as usize].localized_name = "Silicon".into();
        logic.world.items[Items::COPPER as usize].localized_name = "Copper".into();
        for planet in [Planets::EREKIR, Planets::SERPULO] {
            let sector = &mut planets.all[planet as usize].sectors[0];
            sector.save = Some(1);
            sector.info.waves = false;
            sector.info.storage_capacity = 100;
            sector.info.items.add(Items::COPPER, 8);
        }
        let copper = logic.world.items[Items::COPPER as usize].content_value();
        let silicon = logic.world.items[Items::SILICON as usize].content_value();
        let mut context = RuntimeTechContext {
            world: &mut logic.world,
            units: &mut logic.units,
            weathers: &mut [],
            planets: &mut planets,
            presets: &mut presets,
            settings: &mut settings,
            bundle: None,
        };
        let mut tree = TechTree::new();
        let root = tree.node_root(&mut context, "custom", copper, false, |_, _| {});
        let node = tree.add_node(
            None,
            silicon,
            ItemStack::with(&[(Items::COPPER, 5), (Items::COPPER, 5), (Items::LEAD, 2)]),
            &mut context,
        );
        // ContentParser's postread links the child without constructing it again.
        tree.get_mut(node).parent = Some(root);
        tree.get_mut(root).children.push(node);
        tree.get_mut(node).finished_requirements[1].amount = 5;
        planets.all[Planets::EREKIR as usize].tech_tree = Some(root);
        let view = CampaignView {
            logic: &logic,
            planets: &planets,
            presets: &presets,
            tree: &tree,
            bundle: &bundle,
        };
        let research = Objective::Research {
            content: tree.get(node).content.clone(),
        };
        let produce = |id| {
            Objective::Produce {
                content: tree.get(id).content.clone(),
            }
            .display(&view, &icons)
        };
        assert_eq!(research.display(&view, &icons), "Research \u{e000} Silicon");
        assert_eq!(produce(node), "Produce ???");
        assert_eq!(produce(root), "Produce \u{e001} Copper");
        let mut dialog = ResearchDialog::default();
        dialog.resize(1280.0, 800.0, 1.0);
        dialog.show(&view, Some(Planets::EREKIR));
        let bounds = dialog.node_bounds(&dialog.nodes[1]);
        let x = bounds.x + bounds.width / 2.0;
        let y = bounds.y + bounds.height / 2.0;
        dialog.input(UiInput::PointerMoved { x, y }, &view);
        dialog.input(UiInput::PointerDown, &view);
        dialog.input(UiInput::PointerMoved { x: x + 4.0, y }, &view);
        assert_eq!(
            dialog.input(UiInput::PointerUp, &view),
            Some(ResearchCommand::Spend(node))
        );
        let payment = spend(
            dialog.last_node.unwrap(),
            node,
            &mut tree,
            &mut logic,
            &mut planets,
            &presets,
            &mut settings,
            &loader.registry,
            &bundle,
        )
        .unwrap();
        assert!(payment.research.is_none());
        assert!(payment.used_items[Items::COPPER as usize]);
        assert_eq!(payment.used_requirements, [true, false, false]);
        assert_eq!(settings.get_int("req-silicon-copper"), 5);
        let remaining = |planet: ContentId| {
            planets.all[planet as usize].sectors[0]
                .info
                .items
                .get(Items::COPPER)
        };
        assert_eq!(remaining(Planets::EREKIR), 3);
        assert_eq!(remaining(Planets::SERPULO), 8);
        let view = CampaignView {
            logic: &logic,
            planets: &planets,
            presets: &presets,
            tree: &tree,
            bundle: &bundle,
        };
        dialog.refresh(&view, Some(&payment));
        assert_eq!(dialog.item_display.rows[0].shine_age, Some(0.0));
        assert_eq!(
            dialog.requirement_color(None, Color::LIGHT_GRAY),
            Pal::ACCENT
        );
        assert_eq!(
            dialog.requirement_color(Some(2), Color::SCARLET),
            Color::SCARLET
        );
        dialog.update(0.75);
        assert_eq!(
            dialog.requirement_color(None, Color::LIGHT_GRAY),
            Color::LIGHT_GRAY
        );

        logic.network_client = true;
        let view = CampaignView {
            logic: &logic,
            planets: &planets,
            presets: &presets,
            tree: &tree,
            bundle: &bundle,
        };
        let mut client_dialog = ResearchDialog {
            mobile: true,
            ..Default::default()
        };
        client_dialog.resize(1280.0, 800.0, 1.0);
        client_dialog.show(&view, Some(Planets::EREKIR));
        let bounds = client_dialog.node_bounds(&client_dialog.nodes[1]);
        let pointer = [
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ];
        client_dialog.input(
            UiInput::PointerMoved {
                x: pointer[0],
                y: pointer[1],
            },
            &view,
        );
        client_dialog.input(UiInput::PointerDown, &view);
        assert_eq!(client_dialog.input(UiInput::PointerUp, &view), None);
        assert_eq!(client_dialog.hover_node, Some(node));
        assert_eq!(client_dialog.reveal_mobile_info, Some(node));
        assert!(client_dialog.research_button(&view, node).is_none());
    }
}
