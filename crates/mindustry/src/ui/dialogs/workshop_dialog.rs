// Source: desktop/src/mindustry/desktop/steam/SWorkshop.java
// Source: core/src/mindustry/ui/dialogs/BaseDialog.java
use super::{
    base_dialog::{BaseDialogLayout, DialogFade, draw_dialog_button},
    network_widgets::DialogFrame,
};
use crate::{
    arc::scene::ui::{
        text_area::TextArea,
        text_field::{TextFieldCommand, TextFieldStyle},
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        menu_builder::MenuAssetSource,
    },
};

pub enum WorkshopCommand {
    Close,
    Agreement,
    Publish,
    View(u64),
    Edit,
    Cancel,
    ToggleDescription,
    Submit {
        changelog: String,
        description: bool,
    },
}

struct Update {
    field: TextArea,
    description: bool,
    fade: DialogFade,
}

pub struct WorkshopDialog {
    listing: Option<u64>,
    frame: DialogFrame,
    fade: DialogFade,
    update: Option<Update>,
    buttons: Vec<(usize, Bounds, bool)>,
}

impl WorkshopDialog {
    pub fn new(listing: Option<u64>) -> Self {
        Self {
            listing,
            frame: DialogFrame::default(),
            fade: DialogFade::Queued,
            update: None,
            buttons: Vec::new(),
        }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        let update = self.update.as_ref()?;
        update.field.focused().then(|| update.field.instance_id())
    }

    pub fn cancel_native_repeat(&mut self, id: u64) {
        if let Some(update) = &mut self.update {
            update.field.cancel_native_repeat(id);
        }
    }

    pub fn input(
        &mut self,
        event: UiInput,
        metrics: &impl TextMetrics,
    ) -> (Option<WorkshopCommand>, Vec<UiAction>) {
        let mut actions = Vec::new();
        if let Some(update) = &mut self.update {
            for command in update.field.input(&event, metrics).commands {
                match command {
                    TextFieldCommand::TraverseFocus { .. } => {
                        actions.push(UiAction::TextFieldCommand(
                            TextFieldCommand::OnscreenKeyboard(false),
                        ));
                    }
                    TextFieldCommand::Typed(_) => {}
                    command => actions.push(UiAction::TextFieldCommand(command)),
                }
            }
        }
        let hit = |frame: &DialogFrame| frame.hits(self.buttons.iter().copied());
        let mut command = None;
        match event {
            UiInput::KeyEscape if self.update.is_none() => command = Some(WorkshopCommand::Close),
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => self.frame.pressed = hit(&self.frame),
            UiInput::PointerUp => {
                if let Some(id) = self.frame.pressed.take()
                    && Some(id) == hit(&self.frame)
                {
                    command = Some(match id {
                        0 => WorkshopCommand::Close,
                        1 => WorkshopCommand::Agreement,
                        2 => WorkshopCommand::Publish,
                        3 => WorkshopCommand::View(self.listing.unwrap()),
                        4 => {
                            let mut field = TextArea::default();
                            field.max_length = 400;
                            self.update = Some(Update {
                                field,
                                description: false,
                                fade: DialogFade::Queued,
                            });
                            self.buttons.clear();
                            WorkshopCommand::Edit
                        }
                        5 => {
                            self.update = None;
                            self.buttons.clear();
                            WorkshopCommand::Cancel
                        }
                        6 => {
                            let update = self.update.as_mut().unwrap();
                            update.description = !update.description;
                            WorkshopCommand::ToggleDescription
                        }
                        7 => {
                            let update = self.update.as_ref().unwrap();
                            WorkshopCommand::Submit {
                                changelog: String::from_utf16_lossy(update.field.text_utf16())
                                    .replace('\r', "\n"),
                                description: update.description,
                            }
                        }
                        _ => unreachable!(),
                    });
                }
            }
            _ => {}
        }
        (command, actions)
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
        viewport: [f32; 2],
        scale: f32,
        delta_seconds: f32,
    ) {
        let [width, height] = viewport;
        self.frame.resize(width, height, scale);
        let stage = Bounds::new(0.0, 0.0, width, height);
        let style = styles.get("defaultDialog");
        let s = scale;
        let [left, right, top, bottom] = atlas.drawable_padding("window-empty").map(|v| v * s);
        let panel = |list: &mut DrawList, title: &str, w: f32, h: f32| {
            let title = bundle.resolve(title);
            let line = metrics.wrapped_height(title, FontKind::Default, s, f32::INFINITY);
            let inner_height = h + line + 93.0 * s;
            let bounds = Bounds::new(
                (width - w - left - right) / 2.0,
                (height - inner_height - top - bottom) / 2.0,
                w + left + right,
                inner_height + top + bottom,
            );
            style
                .drawable("stageBackground")
                .unwrap()
                .draw(list, stage, s, 1.0);
            style
                .drawable("background")
                .unwrap()
                .draw(list, bounds, s, 1.0);
            let inner = Bounds::new(bounds.x + left, bounds.y + bottom, w, inner_height);
            let layout = BaseDialogLayout::new(inner, Some(line), s);
            layout.draw_title(list, styles, title, metrics);
            layout
        };

        self.buttons.clear();
        self.fade.act(delta_seconds);
        let start = list.commands.len();
        let listing = self.listing.is_some();
        let (title, message) = if listing {
            ("@workshop.info", "@workshop.menu")
        } else {
            ("@confirm", "@publish.confirm")
        };
        let text = bundle.resolve(message);
        let text_width = if listing {
            metrics.width(text, FontKind::Default, s)
        } else {
            600.0 * s
        };
        let text_height = metrics.wrapped_height(text, FontKind::Default, s, text_width);
        let padding = if listing { 40.0 * s } else { 6.0 * s };
        let row_width = if listing { 648.0 * s } else { 608.0 * s };
        let layout = panel(
            list,
            title,
            (text_width + padding).max(row_width) + 6.0 * s,
            text_height + padding,
        );
        let cont = layout.cont;
        list.color = WHITE;
        list.text_wrapped(
            text,
            [(width - text_width) / 2.0, cont.y + cont.height / 2.0],
            text_width,
            s,
            align::LEFT,
            FontKind::Default,
        );
        let row = if listing {
            [
                (0, "@back", "left", 210.0),
                (3, "@view.workshop", "link", 210.0),
                (4, "@workshop.update", "up", 210.0),
            ]
        } else {
            [
                (0, "@back", "left", 210.0),
                (1, "@eula", "link", 210.0),
                (2, "@ok", "ok", 170.0),
            ]
        };
        let mut x = (width - row_width) / 2.0 + 3.0 * s;
        for (id, text, icon, w) in row {
            let bounds = Bounds::new(x, layout.close.y, w * s, 64.0 * s);
            draw_dialog_button(
                &self.frame,
                list,
                styles,
                bundle,
                metrics,
                atlas,
                id,
                bounds,
                text,
                Some(icon),
            );
            self.buttons.push((id, bounds, true));
            x += (w + 6.0) * s;
        }
        self.fade.apply(list, start);

        if let Some(update) = &mut self.update {
            self.buttons.clear();
            let start = list.commands.len();
            update.fade.act(delta_seconds);
            let title_height = metrics.line_height(FontKind::Default, s);
            let check_width =
                metrics.width(bundle.resolve("@updatedesc"), FontKind::Default, s) + 38.0 * s;
            let layout = panel(
                list,
                "@workshop.update",
                532.0 * s,
                226.0 * s + title_height,
            );
            let y = layout.cont.y + 14.0 * s;
            let check = Bounds::new((width - check_width) / 2.0, y, check_width, 32.0 * s);
            let area = Bounds::new(width / 2.0 - 250.0 * s, y + 39.0 * s, 500.0 * s, 160.0 * s);
            list.color = WHITE;
            list.text(
                bundle.resolve("@changelog"),
                [
                    width / 2.0 - 3.0 * s,
                    area.y + area.height + 6.0 * s + title_height / 2.0,
                ],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            update.field.scale = s;
            update.field.style = TextFieldStyle::from_style(styles.get("areaField"), atlas, s);
            update.field.set_bounds(area, metrics);
            update.field.draw(list, metrics, 1.0);
            self.frame.checkbox(
                list,
                bundle,
                styles,
                check,
                "@updatedesc",
                update.description,
                true,
            );
            self.buttons.push((6, check, true));
            for (id, label, offset) in [(7, "@ok", -124.0), (5, "@cancel", 4.0)] {
                let bounds = Bounds::new(
                    width / 2.0 + offset * s,
                    layout.close.y + s,
                    120.0 * s,
                    54.0 * s,
                );
                draw_dialog_button(
                    &self.frame,
                    list,
                    styles,
                    bundle,
                    metrics,
                    atlas,
                    id,
                    bounds,
                    label,
                    None,
                );
                self.buttons.push((id, bounds, true));
            }
            update.fade.apply(list, start);
        }
        list.reset();
    }
}
