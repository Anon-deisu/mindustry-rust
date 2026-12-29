// Source: core/src/mindustry/ui/fragments/HudFragment.java
// addBlockSelection, rebuildBlockSelection, editorMain and its mobile spacer.
use super::HudFragment;
use crate::{
    ContentId, TeamId,
    arc::{
        graphics::Color,
        scene::ui::{text_field::TextFieldCommand, tooltip::TooltipTarget},
        settings::{SettingValue, Settings},
        structs::ObjectSet,
        util::Time,
    },
    content::{Blocks, Planets},
    core::World,
    ctype::ContentRef,
    game::Team,
    graphics::draw::{DrawList, FontKind},
    io::type_io::Object,
    ui::{
        Bundle, Styles, UiInput,
        dialogs::{
            color_picker::ColorPicker,
            map_editor_dialog::block_selection::{BlockSelection, Config, SelectionInput},
        },
        element::{Bounds, TextMetrics, WHITE, alpha},
        fonts::icon_code,
        icon_draw,
        menu_builder::MenuAssetSource,
    },
    world::{BlockClass, meta::BuildVisibility},
};
use std::{io, rc::Rc};

const FAVORITES: &str = "editor-block-favorites";
const SHOWN: &str = "editor-blocks-shown";

// Arc Json.writeValue(ObjectSet) writes an object, not a bare array.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct SavedFavorites {
    values: Vec<String>,
}

pub enum EditorBlockAction {
    Team(TeamId),
    Favorite(bool),
    Text(Vec<TextFieldCommand>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Header {
    Team(TeamId),
    Expand,
}

#[derive(Default)]
pub struct EditorBlocks {
    favorites: ObjectSet<String>,
    last_favorited: Option<(ContentRef, f32)>,
    last_tap: Option<(ContentRef, i64)>,
    planet: Option<ContentId>,
    selection: BlockSelection,
    bounds: Bounds,
    header: Bounds,
    pressed: Option<Header>,
    expanded: bool,
    pub color_picker: ColorPicker,
    color_block: Option<ContentRef>,
}

fn remove_tool(id: ContentId) -> bool {
    matches!(id, Blocks::REMOVE_WALL | Blocks::REMOVE_ORE)
}

impl EditorBlocks {
    pub(crate) fn load_favorites(&mut self, settings: &Settings) {
        let saved = settings.get_json(FAVORITES, SavedFavorites::default);
        self.favorites.clear();
        for name in saved.values {
            self.favorites.add(name);
        }
        self.selection.invalidate();
    }

    pub(super) fn reset_world(&mut self) {
        self.bounds = Bounds::default();
        self.header = Bounds::default();
        self.pressed = None;
        self.last_tap = None;
        self.last_favorited = None;
        self.color_picker.shown = false;
        self.color_block = None;
        self.selection.unfocus();
        self.selection.cancel_pointer();
        self.selection.invalidate();
    }

    pub(super) fn cancel_pointer(&mut self) {
        self.pressed = None;
        self.selection.cancel_pointer();
    }

    fn toggle_favorite(
        &mut self,
        block: &ContentRef,
        world: &World,
        settings: &mut Settings,
    ) -> io::Result<EditorBlockAction> {
        let name = &world.resolve_block(block).name;
        let added = !self.favorites.remove(name);
        if added {
            self.favorites.add(name.clone());
            self.last_favorited = Some((block.clone(), 0.0));
        }
        settings.put_json(
            FAVORITES,
            &SavedFavorites {
                values: self.favorites.to_seq(),
            },
        )?;
        self.selection.request_rebuild();
        self.last_tap = None;
        Ok(EditorBlockAction::Favorite(added))
    }

    fn rebuild(&mut self, world: &World, planet: ContentId, assets: &impl MenuAssetSource) {
        if self.planet != Some(planet) {
            self.planet = Some(planet);
            // The pane update listener rebuilds with "" without editing the search field.
            self.selection.clear_filter();
        }
        if !self.selection.needs_rebuild() {
            return;
        }
        let search = self.selection.filter();
        let mut blocks: Vec<_> = world
            .blocks
            .iter()
            .filter(|block| {
                (block.in_editor
                    || matches!(
                        world.blocks.class(&block.reference()),
                        BlockClass::RemoveWall | BlockClass::RemoveOre
                    ))
                    && block.is_on_planet(Some(planet), Planets::SUN)
                    && !matches!(block.build_visibility, BuildVisibility::DebugOnly)
                    && block
                        .ui_icon
                        .as_ref()
                        .is_some_and(|region| assets.is_found(region))
                    && (remove_tool(block.id)
                        || search.is_empty()
                        || block.localized_name.to_lowercase().contains(search))
            })
            .collect();
        blocks.sort_by_cached_key(|block| {
            // The two remove tools compare before every other entry. In source order
            // removeOre is visited second and compares below removeWall.
            let priority = match block.id {
                Blocks::REMOVE_ORE => 0,
                Blocks::REMOVE_WALL => 1,
                _ => 2,
            };
            (
                priority,
                !self.favorites.contains(&block.name),
                block.synthetic(),
                block.is_overlay(),
                block.id,
            )
        });
        self.selection.replace_blocks(blocks);
        self.last_tap = None;
    }

    fn buttons(&self) -> impl Iterator<Item = (Header, Bounds)> {
        let row = self.header;
        Team::base_teams()
            .iter()
            .map(|team| Header::Team(team.id))
            .chain([Header::Expand])
            .enumerate()
            .map(move |(index, button)| {
                (
                    button,
                    Bounds::new(
                        row.x + index as f32 * row.height,
                        row.y,
                        row.height,
                        row.height,
                    ),
                )
            })
    }

    fn button_at(&self, [x, y]: [f32; 2]) -> Option<Header> {
        self.buttons()
            .find(|(_, bounds)| bounds.contains(x, y))
            .map(|(button, _)| button)
    }

    pub fn has_mouse(&self, [x, y]: [f32; 2]) -> bool {
        self.bounds.contains(x, y)
    }

    pub fn has_scroll_focus(&self, point: [f32; 2]) -> bool {
        self.expanded && self.selection.grid_contains(point)
    }

    pub fn clickable_at(&self, point: [f32; 2]) -> bool {
        self.button_at(point).is_some() || self.expanded && self.selection.button_at(point)
    }

    pub fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        if self.expanded {
            self.selection.tooltip_targets()
        } else {
            Vec::new()
        }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.expanded || self.color_picker.shown {
            return None;
        }
        self.selection.focused_text_field_id()
    }

    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.selection.cancel_native_repeat(id);
    }

    pub fn input_color_picker(&mut self, event: UiInput, world: &mut World) {
        let color = self.color_picker.input(event);
        if !self.color_picker.shown {
            let block = self.color_block.take().unwrap();
            if let Some(color) = color {
                world.resolve_block_mut(&block).last_config =
                    Some(Rc::new(Object::Integer(color.rgba() as i32)));
            }
        }
    }

    pub fn input(
        &mut self,
        event: &UiInput,
        pointer: [f32; 2],
        mobile: bool,
        selected: &mut Option<ContentRef>,
        world: &mut World,
        settings: &mut Settings,
        metrics: &impl TextMetrics,
    ) -> io::Result<Option<EditorBlockAction>> {
        let button = self.button_at(pointer);
        if matches!(event, UiInput::PointerDown) && button.is_some() {
            self.selection.unfocus();
            self.pressed = button;
            return Ok(Some(EditorBlockAction::Text(Vec::new())));
        }
        if matches!(event, UiInput::PointerUp)
            && let Some(down) = self.pressed.take()
        {
            if button == Some(down) {
                match down {
                    Header::Team(team) => return Ok(Some(EditorBlockAction::Team(team))),
                    Header::Expand => {
                        self.expanded = !settings.get_bool(SHOWN);
                        settings.put(SHOWN, SettingValue::Bool(self.expanded));
                    }
                }
            }
            return Ok(Some(EditorBlockAction::Text(Vec::new())));
        }
        if !self.expanded {
            return Ok(None);
        }
        let response = self
            .selection
            .input(event, pointer, world, selected.as_ref(), metrics)?;
        let Some(response) = response else {
            return Ok(None);
        };
        match response {
            SelectionInput::Color => {
                let block = selected.as_ref().unwrap();
                self.color_picker
                    .show(Config::color(world.resolve_block(block)), false);
                self.color_block = Some(block.clone());
            }
            SelectionInput::Select { block, right } => {
                let mut favorite = right;
                if mobile && !right {
                    let now = Time::nanos();
                    favorite = self
                        .last_tap
                        .as_ref()
                        .is_some_and(|(last, time)| last == &block && now - *time <= 400_000_000);
                    self.last_tap = Some((block.clone(), now));
                }
                if !right || !remove_tool(block.id()) {
                    *selected = Some(block.clone());
                }
                if favorite && !remove_tool(block.id()) {
                    return self.toggle_favorite(&block, world, settings).map(Some);
                }
            }
            SelectionInput::Commands(commands) => {
                return Ok(Some(EditorBlockAction::Text(commands)));
            }
        }
        Ok(Some(EditorBlockAction::Text(Vec::new())))
    }

    fn draw_header(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        player_team: TeamId,
        [x, y]: [f32; 2],
        scale: f32,
    ) {
        for (button, b) in self.buttons() {
            let down = self.pressed == Some(button);
            let over = b.contains(x, y);
            match button {
                Header::Team(team) => {
                    let state = if down {
                        "down"
                    } else if team == player_team {
                        "checked"
                    } else if over {
                        "over"
                    } else {
                        "up"
                    };
                    styles
                        .get("clearNoneTogglei")
                        .drawable(state)
                        .unwrap()
                        .draw(list, b, scale, 1.0);
                    list.color = Team::get(team as i32).color;
                    list.rect(
                        b.x + 6.0 * scale,
                        b.y + 6.0 * scale,
                        33.0 * scale,
                        33.0 * scale,
                    );
                }
                Header::Expand => {
                    list.color = styles
                        .get("emptyi")
                        .color(if down {
                            "imageDownColor"
                        } else if over {
                            "imageOverColor"
                        } else {
                            "imageUpColor"
                        })
                        .unwrap();
                    let icon = if self.expanded { "upOpen" } else { "downOpen" };
                    icon_draw::centered(
                        list,
                        icon_code(icon).unwrap(),
                        [b.x + b.width / 2.0, b.y + b.height / 2.0],
                    );
                }
            }
        }
    }
}

impl HudFragment {
    pub fn draw_editor_blocks(
        &mut self,
        list: &mut DrawList,
        world: &World,
        planet: ContentId,
        player_team: TeamId,
        selected: Option<&ContentRef>,
        pointer: [f32; 2],
        mobile_controls: Option<(bool, bool)>,
        settings: &Settings,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.scale;
        let top = if self.mobile {
            self.mobile_bar().y - 4.0 * s
        } else {
            self.height - self.margin_top
        };
        let panel = &mut self.editor_blocks;
        panel.expanded = settings.get_bool(SHOWN);
        let spacer = match mobile_controls {
            Some(_) if self.height > self.width => self.height / 2.0,
            Some((true, _)) => 156.0 * s,
            Some((false, true)) => 50.0 * s,
            _ => 0.0,
        };
        let width = 329.0 * s;
        let [left, right, upper, lower] = assets.drawable_padding("button-edge-4");
        let inner_width = width - (left + right) * s;
        let header_y = top - (upper + 45.0) * s;
        let x = self.margin_left + left * s;
        panel.header = Bounds::new(x, header_y, 315.0 * s, 45.0 * s);
        let mut bottom = header_y;
        if panel.expanded {
            panel.rebuild(world, planet, assets);
            let y = self.margin_bottom + spacer + lower * s;
            bottom = panel.selection.layout(
                world,
                selected,
                Bounds::new(x, y, inner_width, header_y - y),
                self.mobile,
                s,
                true,
                styles,
                metrics,
                assets,
            );
        }
        bottom -= lower * s;
        panel.bounds = Bounds::new(self.margin_left, bottom, width, top - bottom);
        list.color = WHITE;
        list.nine_patch("button-edge-4", panel.bounds.rect(), s);
        panel.draw_header(list, styles, player_team, pointer, s);
        if panel.expanded {
            let star = icon_code("star").unwrap();
            let size = assets.glyph_min_size(star, FontKind::Icon);
            panel.selection.draw(
                list,
                world,
                selected,
                pointer,
                bundle,
                styles,
                metrics,
                assets,
                |list, block, b| {
                    if panel.favorites.contains(&block.name) {
                        let progress = panel
                            .last_favorited
                            .as_ref()
                            .filter(|(last, _)| last.object_id() == block.object_id())
                            .map_or(1.0, |(_, elapsed)| *elapsed / 0.2);
                        let side = size * 0.7 * progress;
                        list.color = alpha(Color::GOLD, progress);
                        list.glyph_region_fit(
                            star,
                            FontKind::Icon,
                            [
                                b.x + b.width - 13.0 * s - side / 2.0,
                                b.y + b.height - 13.0 * s - side / 2.0,
                                side,
                                side,
                            ],
                        );
                    }
                },
            );
            if let Some((_, elapsed)) = &mut panel.last_favorited {
                *elapsed += self.delta / 60.0;
                if *elapsed >= 0.2 {
                    panel.last_favorited = None;
                }
            }
        }
        list.reset();
    }
}
