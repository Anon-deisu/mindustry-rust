// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/CampaignCompleteDialog.java
// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/BaseDialog.java
use super::network_widgets::DialogFrame;
use crate::{
    ContentId,
    arc::math::{Interp, Mat, interp::Interpolation},
    game::Saves,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    type_::Planet,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        format::format_time,
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CampaignCompleteCommand {
    /// The dialog has hidden; run the existing PausedDialog.runExitSave operation.
    ExitSave,
}

#[derive(Default)]
pub struct CampaignCompleteDialog {
    pub shown: bool,
    pub planet: Option<ContentId>,
    frame: DialogFrame,
    colored_name: String,
    playtime: String,
    elapsed_seconds: f32,
}

impl CampaignCompleteDialog {
    pub const SHOULD_PAUSE: bool = true;

    pub fn show(&mut self, planet: &Planet, saves: &Saves) {
        self.planet = Some(planet.id);
        self.colored_name = format!("[#{}]{}[]", planet.icon_color, planet.localized_name);
        // Preserve the source's sumf conversion and UI.formatTime input units.
        let playtime = planet
            .sectors
            .iter()
            .filter_map(|sector| sector.save)
            .map(|slot| saves.slot(slot).meta.as_ref().unwrap().time_played as f32)
            .sum::<f32>()
            / 1000.0;
        self.playtime = format_time(playtime);
        self.elapsed_seconds = 0.0;
        self.frame.pressed = None;
        self.shown = true;
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.frame.pressed = None;
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }

    /// Arc Scene actions receive seconds, independently of the game's paused state.
    pub fn update(&mut self, delta_seconds: f32) {
        let before = self.translation_y();
        self.elapsed_seconds += delta_seconds;
        self.frame.pointer[1] -= self.translation_y() - before;
    }

    fn translation_y(&self) -> f32 {
        -self.frame.height * (1.0 - Interp::POW5_OUT.apply((self.elapsed_seconds / 6.0).min(1.0)))
    }

    fn button(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            (self.frame.width - 420.0 * s) / 2.0 + index as f32 * 210.0 * s,
            8.0 * s,
            210.0 * s,
            64.0 * s,
        )
    }

    pub fn input(&mut self, event: UiInput) -> Vec<CampaignCompleteCommand> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y - self.translation_y()],
            UiInput::PointerDown => {
                self.frame.pressed = self
                    .frame
                    .hits([(0, self.button(0), true), (1, self.button(1), true)]);
            }
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                let hit = self
                    .frame
                    .hits([(0, self.button(0), true), (1, self.button(1), true)]);
                if let Some(id) = hit.filter(|id| Some(*id) == pressed) {
                    self.hide();
                    if id == 0 {
                        return vec![CampaignCompleteCommand::ExitSave];
                    }
                }
            }
            UiInput::KeyEscape => self.hide(),
            _ => {}
        }
        Vec::new()
    }

    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let start = list.commands.len();
        let s = self.frame.scale;
        let opacity = Interp::FADE.apply((self.elapsed_seconds / 1.1).min(1.0));
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                s,
                1.0,
            );
        let mut transform = Mat::new();
        transform.set_to_translation(0.0, self.translation_y());
        list.push_transform(transform);
        list.color = Pal::ACCENT;
        list.rect(
            20.0 * s,
            self.frame.height - 54.0 * s,
            self.frame.width - 40.0 * s,
            3.0 * s,
        );

        let complete = bundle.format("campaign.complete", &[&self.colored_name]);
        let playtime = bundle.format("campaign.playtime", &[&self.playtime]);
        let width = metrics
            .width(&complete, FontKind::Default, s)
            .max(metrics.width(&playtime, FontKind::Default, s))
            .min(self.frame.width - 24.0 * s);
        let complete_height = metrics.wrapped_height(&complete, FontKind::Default, s, width);
        let time_height = metrics.wrapped_height(&playtime, FontKind::Default, s, width);
        let top = (self.frame.height + 20.0 * s + complete_height + time_height) / 2.0;
        list.color = WHITE;
        list.text_wrapped(
            complete,
            [self.frame.width / 2.0, top],
            width,
            s,
            align::TOP | align::CENTER,
            FontKind::Default,
        );
        list.text_wrapped(
            playtime,
            [(self.frame.width - width) / 2.0, top - complete_height],
            width,
            s,
            align::TOP | align::LEFT,
            FontKind::Default,
        );
        for (index, (text, icon)) in [("@menu", "left"), ("@continue", "ok")]
            .into_iter()
            .enumerate()
        {
            let button = self.button(index);
            self.frame
                .button(list, bundle, styles, index, button, "", true);
            let label = bundle.resolve(text);
            let label_width = metrics.width(label, FontKind::Default, s);
            let center_x = button.x + button.width / 2.0;
            let center_y = button.y + button.height / 2.0;
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [center_x - label_width / 2.0 - 2.0 * s, center_y],
            );
            list.text(
                label,
                [center_x + 18.0 * s, center_y],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_transform();
        for command in &mut list.commands[start..] {
            command.color.a *= opacity;
        }
        list.reset();
    }
}
