// Source: core/src/mindustry/ui/fragments/BlockConfigFragment.java
//! Configuration actor lifecycle connected to the actual sorter/unloader runtimes and shared item picker.
//! Other block-specific buildConfiguration actors and non-uniform scene transforms remain pending.
use crate::ui::{
    Bundle, Styles, UiInput,
    item_selection::{ItemSelection, SelectableContent},
};
use crate::{
    ContentId, EntityId,
    core::World,
    ctype::UnlockContext,
    graphics::draw::DrawList,
    world::{TILE_SIZE, blocks::distribution::runtime::LogisticsState},
};

pub struct BlockConfigFragment {
    pub selected: Option<EntityId>,
    pub visible: bool,
    pub scale_x: f32,
    selector: Option<ItemSelection>,
    hiding: bool,
    elapsed: f32,
}
impl Default for BlockConfigFragment {
    fn default() -> Self {
        Self {
            selected: None,
            visible: false,
            scale_x: 1.0,
            selector: None,
            hiding: false,
            elapsed: 0.0,
        }
    }
}
impl BlockConfigFragment {
    fn holder(state: Option<&LogisticsState>) -> Option<Option<ContentId>> {
        match state {
            Some(LogisticsState::Sorter(state)) => Some(state.sort_item),
            Some(LogisticsState::DuctRouter(state)) => Some(state.sort_item),
            Some(LogisticsState::StackRouter(state)) => Some(state.router.sort_item),
            Some(LogisticsState::Unloader(state)) => Some(state.sort_item),
            Some(LogisticsState::DirectionalUnloader(state)) => Some(state.unload_item),
            _ => None,
        }
    }
    pub fn force_hide(&mut self) {
        self.visible = false;
        self.selected = None;
        self.selector = None;
        self.hiding = false;
    }
    pub fn is_shown(&self) -> bool {
        self.visible && self.selected.is_some()
    }
    pub fn hide_config(&mut self) {
        self.selected = None;
        self.hiding = true;
        self.elapsed = 0.0;
    }
    /// Returns false for block configuration actors not implemented here; no empty success panel is created.
    pub fn show_config(
        &mut self,
        world: &World,
        id: EntityId,
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> bool {
        let build = &world.buildings[&id];
        if Self::holder(world.logistics.states.get(&build.tile)).is_none() {
            return false;
        }
        let block = &world.blocks[build.block as usize];
        let use_defaults = matches!(
            world.logistics.states.get(&build.tile),
            Some(
                LogisticsState::DuctRouter(_)
                    | LogisticsState::StackRouter(_)
                    | LogisticsState::DirectionalUnloader(_)
            )
        );
        let mut selector = if use_defaults {
            ItemSelection::new(5, 4, true)
        } else {
            ItemSelection::new(
                block.selection_rows as usize,
                block.selection_columns as usize,
                true,
            )
        };
        let items: Vec<_> = world
            .items
            .iter()
            .map(|item| SelectableContent {
                content: &item.unlockable,
                hidden: item.hidden,
            })
            .collect();
        selector.rebuild(&items, unlocks, planet, sun);
        selector.scroll = block.select_scroll;
        self.selected = Some(id);
        self.visible = true;
        self.selector = Some(selector);
        self.hiding = false;
        self.elapsed = 0.0;
        self.scale_x = 0.0;
        true
    }
    pub fn update(
        &mut self,
        delta_seconds: f32,
        world: &World,
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
        scale: f32,
        margins: [f32; 2],
        world_to_screen: impl Fn(f32, f32) -> [f32; 2],
    ) {
        if !self.visible {
            return;
        }
        self.elapsed += delta_seconds;
        let progress = (self.elapsed / if self.hiding { 0.06 } else { 0.07 }).clamp(0.0, 1.0);
        let interpolation = 1.0 - (1.0 - progress).powi(3);
        self.scale_x = if self.hiding {
            1.0 - interpolation
        } else {
            interpolation
        };
        if self.hiding && progress >= 1.0 {
            self.visible = false;
            self.selector = None;
            return;
        }
        let Some(id) = self.selected else {
            return;
        };
        let Some(build) = world.buildings.get(&id) else {
            self.hide_config();
            return;
        };
        let block = &world.blocks[build.block as usize];
        if block.is_air()
            || build.dead
            || world
                .tile_at(build.tile)
                .is_none_or(|tile| tile.build != Some(id))
        {
            self.hide_config();
            return;
        }
        let position =
            world_to_screen(build.x, build.y - block.size as f32 * TILE_SIZE / 2.0 - 1.0);
        let selector = self.selector.as_mut().unwrap();
        let items: Vec<_> = world
            .items
            .iter()
            .map(|item| SelectableContent {
                content: &item.unlockable,
                hidden: item.hidden,
            })
            .collect();
        let count = selector.filtered(&items, unlocks, planet, sun).len();
        selector.set_bounds(
            position[0] - margins[0] - selector.columns as f32 * 20.0 * scale,
            position[1] - margins[1],
            scale,
            count,
        );
    }
    pub fn has_config_mouse(&self, point: [f32; 2]) -> bool {
        self.visible
            && self
                .selector
                .as_ref()
                .is_some_and(|selector| selector.bounds().contains(point[0], point[1]))
    }
    pub fn input(
        &mut self,
        event: UiInput,
        world: &mut World,
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> bool {
        let Some(id) = self.selected else {
            return false;
        };
        let build = &world.buildings[&id];
        let position = build.tile;
        let block = build.block;
        let Some(holder) = Self::holder(world.logistics.states.get(&position)) else {
            return false;
        };
        let items: Vec<_> = world
            .items
            .iter()
            .map(|item| SelectableContent {
                content: &item.unlockable,
                hidden: item.hidden,
            })
            .collect();
        let selector = self.selector.as_mut().unwrap();
        let change = selector.input(event, holder, &items, unlocks, planet, sun);
        world.blocks[block as usize].select_scroll = selector.scroll;
        if let Some(item) = change {
            let close = selector.close_select;
            let applied = world.configure_sorter(position, item);
            if close {
                self.hide_config();
            }
            return applied;
        }
        false
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        world: &World,
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        let Some(id) = self.selected else {
            return;
        };
        if !self.visible {
            return;
        }
        let build = &world.buildings[&id];
        let Some(holder) = Self::holder(world.logistics.states.get(&build.tile)) else {
            return;
        };
        let items: Vec<_> = world
            .items
            .iter()
            .map(|item| SelectableContent {
                content: &item.unlockable,
                hidden: item.hidden,
            })
            .collect();
        list.z = crate::graphics::Layer::MAX + 1.0;
        self.selector
            .as_ref()
            .unwrap()
            .draw(list, holder, &items, unlocks, planet, sun, bundle, styles);
    }
}
