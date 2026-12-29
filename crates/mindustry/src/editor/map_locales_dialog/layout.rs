// Source: core/src/mindustry/editor/MapLocalesDialog.java
use super::{Bounds, Field, Hit, MapLocalesDialog, Page, PropertyStatus, SettingsScroll};

impl MapLocalesDialog {
    pub(super) fn lang_pane(&self) -> Bounds {
        let s = self.frame.scale;
        let height = self.frame.height - 216.0 * s;
        let width = 300.0
            + if self.lang_height() > height {
                SettingsScroll::WIDTH
            } else {
                0.0
            };
        Bounds::new(6.0 * s, 146.0 * s, width * s, height)
    }

    pub(super) fn lang_height(&self) -> f32 {
        self.locale_names
            .iter()
            .filter(|(code, _)| self.model.locales.contains_key(code))
            .count() as f32
            * 50.0
            * self.frame.scale
    }

    pub(super) fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        let w = self.frame.width;
        let h = self.frame.height;
        match self.page {
            Page::Main => {
                let x = self.lang_pane().width + 22.0 * s;
                Bounds::new(x, 90.0 * s, w - x - 422.0 * s, h - 255.0 * s)
            }
            Page::AddLocale => {
                let width = (400.0 + SettingsScroll::WIDTH) * s;
                Bounds::new((w - width) / 2.0, 85.0 * s, width, h - 155.0 * s)
            }
            Page::View(_) | Page::Icons(..) => {
                Bounds::new(10.0 * s, 86.0 * s, w - 20.0 * s, h - 206.0 * s)
            }
            _ => Bounds::default(),
        }
    }

    pub(super) fn addition(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.frame.width - 412.0 * s,
            self.frame.height / 2.0 - 137.0 * s,
            412.0 * s,
            262.0 * s,
        )
    }

    fn search_bounds(&self) -> Bounds {
        let s = self.frame.scale;
        let p = self.pane();
        let left = match self.page {
            Page::Main => -102.5,
            Page::View(_) => -125.0,
            Page::Icons(..) => -142.5,
            _ => unreachable!(),
        };
        Bounds::new(
            p.x + p.width / 2.0 + left * s,
            self.frame.height - 106.0 * s,
            250.0 * s,
            40.0 * s,
        )
    }

    fn cols(&self) -> usize {
        let width = self.frame.width / self.frame.scale;
        match self.page {
            Page::Main => (((width - 410.0) / 400.0) as i32 - 1).max(1) as usize,
            _ => ((width - 100.0) / 400.0) as usize,
        }
        .max(1)
    }

    fn card_height(&self, index: usize) -> f32 {
        (if self.cards[index].expanded {
            190.0
        } else {
            50.0
        }) * self.frame.scale
    }

    pub(super) fn content_height(&self) -> f32 {
        let s = self.frame.scale;
        match self.page {
            Page::Icons(..) => self.icons.height(),
            Page::AddLocale => {
                self.locale_names
                    .iter()
                    .filter(|(code, _)| !self.model.locales.contains_key(code))
                    .count() as f32
                    * 50.0
                    * s
            }
            Page::Main | Page::View(_) => {
                let cols = self.cols();
                (0..cols)
                    .map(|col| {
                        (col..self.cards.len())
                            .step_by(cols)
                            .map(|i| self.card_height(i) + 10.0 * s)
                            .sum::<f32>()
                    })
                    .fold(0.0, f32::max)
            }
            _ => 0.0,
        }
    }

    // Properties are distributed round-robin across independent vertical tables.
    pub(super) fn card_bounds(&self) -> Vec<Bounds> {
        let s = self.frame.scale;
        let cols = self.cols();
        let p = self.pane();
        let height = self.content_height();
        let width = SettingsScroll::content_width(p, height, s);
        let column = (width / cols as f32).min(410.0 * s);
        let left = p.x + (width - column * cols as f32) / 2.0;
        let top = p.y + p.height + self.scroll.offset(p, height);
        let mut y = vec![top; cols];
        (0..self.cards.len())
            .map(|i| {
                let col = i % cols;
                let h = self.card_height(i);
                y[col] -= h + 10.0 * s;
                Bounds::new(
                    left + column * col as f32 + 5.0 * s,
                    y[col] + 5.0 * s,
                    column - 10.0 * s,
                    h,
                )
            })
            .collect()
    }

    pub(super) fn fields(&self) -> Vec<(Field, Bounds)> {
        let s = self.frame.scale;
        let mut out = Vec::new();
        if matches!(self.page, Page::Icons(..)) {
            out.push((Field::IconSearch, self.search_bounds()));
            return out;
        }
        if !matches!(self.page, Page::Main | Page::View(_)) {
            return out;
        }
        out.push((Field::Search, self.search_bounds()));
        for (i, b) in self.card_bounds().into_iter().enumerate() {
            if self.page == Page::Main {
                out.push((
                    Field::Name(i),
                    Bounds::new(
                        b.x + 45.0 * s,
                        b.y + b.height - 45.0 * s,
                        b.width - 125.0 * s,
                        40.0 * s,
                    ),
                ));
            }
            let card = &self.cards[i];
            if card.expanded && self.model.locales[&card.locale].contains_key(&card.key) {
                out.push((
                    Field::Value(i),
                    Bounds::new(b.x + 5.0 * s, b.y + 5.0 * s, b.width - 10.0 * s, 140.0 * s),
                ));
            }
        }
        if self.page == Page::Main {
            let b = self.addition();
            out.push((
                Field::NewName,
                Bounds::new(b.x + 6.0 * s, b.y + 206.0 * s, 400.0 * s, 40.0 * s),
            ));
            out.push((
                Field::NewValue,
                Bounds::new(b.x + 6.0 * s, b.y + 66.0 * s, 400.0 * s, 140.0 * s),
            ));
        }
        out
    }

    pub(super) fn filter_top(&self) -> f32 {
        let s = self.frame.scale;
        let content = (self.frame.height - 150.0 * s).min(580.0 * s);
        (self.frame.height + content) / 2.0 - 8.0 * s
    }

    pub(super) fn buttons(&self) -> Vec<(Hit, Bounds, String, bool)> {
        let s = self.frame.scale;
        let cx = self.frame.width / 2.0;
        let cy = self.frame.height / 2.0;
        let p = self.pane();
        let mut buttons = Vec::new();
        let mut push = |hit, bounds, label: &str, enabled| {
            buttons.push((hit, bounds, label.to_owned(), enabled));
        };
        let footer = |index: f32| {
            Bounds::new(
                cx + (index * 216.0 - 105.0) * s,
                8.0 * s,
                210.0 * s,
                64.0 * s,
            )
        };
        let center = |i: usize, count: usize, width: f32| {
            Bounds::new(
                cx - width / 2.0 * s,
                cy + (count as f32 / 2.0 - i as f32 - 1.0) * 60.0 * s,
                width * s,
                60.0 * s,
            )
        };
        if matches!(self.page, Page::Main | Page::View(_) | Page::Icons(..)) {
            let search = self.search_bounds();
            let icon = |offset: f32| {
                Bounds::new(
                    search.x + offset * s,
                    search.y + 2.5 * s,
                    35.0 * s,
                    35.0 * s,
                )
            };
            if self.page == Page::Main {
                push(
                    Hit::Collapse,
                    icon(-90.0),
                    if self.model.collapsed {
                        "upOpen"
                    } else {
                        "downOpen"
                    },
                    true,
                );
                push(
                    Hit::ApplyAll,
                    Bounds::new(
                        p.x + p.width / 2.0 - 182.0 * s,
                        search.y - 50.0 * s,
                        364.0 * s,
                        40.0 * s,
                    ),
                    "@locales.applytoall",
                    true,
                );
            }
            if !self.choosing_icon() {
                push(Hit::Filter, icon(-45.0), "filter", true);
            }
            push(Hit::Clear, icon(260.0), "cancel", true);
        }
        match &self.page {
            Page::Main => {
                push(Hit::Back, footer(-1.0), "@back", true);
                push(Hit::Apply, footer(0.0), "@editor.apply", !self.model.saved);
                push(Hit::Edit, footer(1.0), "@edit", true);
                push(
                    Hit::Help,
                    Bounds::new(self.frame.width - 68.0 * s, 8.0 * s, 60.0 * s, 64.0 * s),
                    "?",
                    true,
                );
                let a = self.addition();
                push(
                    Hit::Add,
                    Bounds::new(a.x + 6.0 * s, a.y + 6.0 * s, 400.0 * s, 50.0 * s),
                    "@add",
                    true,
                );
                let lang = self.lang_pane();
                let mut y =
                    lang.y + lang.height + self.lang_scroll.offset(lang, self.lang_height());
                for (code, name) in &self.locale_names {
                    if self.model.locales.contains_key(code) {
                        y -= 50.0 * s;
                        let row = |left: f32, width: f32| {
                            Bounds::new(lang.x + left * s, y, width * s, 50.0 * s)
                        };
                        push(Hit::Locale(code.clone()), row(0.0, 200.0), name, true);
                        push(
                            Hit::LocaleEdit(code.clone()),
                            row(200.0, 50.0),
                            "edit",
                            true,
                        );
                        push(
                            Hit::DeleteLocale(code.clone()),
                            row(250.0, 50.0),
                            "trash",
                            true,
                        );
                    }
                }
                push(
                    Hit::AddLocale,
                    Bounds::new(
                        lang.x + (lang.width - 250.0 * s) / 2.0,
                        86.0 * s,
                        250.0 * s,
                        50.0 * s,
                    ),
                    "@add",
                    true,
                );
                for (i, r) in self.card_bounds().into_iter().enumerate() {
                    let card = &self.cards[i];
                    let icon = |x| Bounds::new(x, r.y + r.height - 42.5 * s, 35.0 * s, 35.0 * s);
                    push(
                        Hit::Expand(card.key.clone()),
                        icon(r.x + 10.0 * s),
                        if card.expanded { "upOpen" } else { "downOpen" },
                        true,
                    );
                    push(
                        Hit::Remove(card.key.clone()),
                        icon(r.x + r.width - 80.0 * s),
                        "trash",
                        true,
                    );
                    push(
                        Hit::More(card.key.clone()),
                        icon(r.x + r.width - 45.0 * s),
                        "edit",
                        true,
                    );
                }
            }
            Page::AddLocale => {
                let height = self.content_height();
                let width = SettingsScroll::content_width(p, height, s);
                let top = p.y + p.height + self.scroll.offset(p, height);
                for (i, (code, name)) in self
                    .locale_names
                    .iter()
                    .filter(|(code, _)| !self.model.locales.contains_key(code))
                    .enumerate()
                {
                    push(
                        Hit::ChooseLocale(code.clone()),
                        Bounds::new(
                            p.x + (width - 400.0 * s) / 2.0,
                            top - (i + 1) as f32 * 50.0 * s,
                            400.0 * s,
                            50.0 * s,
                        ),
                        name,
                        true,
                    );
                }
            }
            Page::Filter => {
                let top = self.filter_top();
                let row = |x: f32| Bounds::new(cx + x * s, top - 85.0 * s, 300.0 * s, 50.0 * s);
                push(
                    Hit::SearchByValue(false),
                    row(-305.0),
                    "@locales.byname",
                    true,
                );
                push(Hit::SearchByValue(true), row(5.0), "@locales.byvalue", true);
                let step = ((2.0 * top - self.frame.height - 69.0 * s) / 3.0).min(165.0 * s);
                for (i, (status, label)) in [
                    (PropertyStatus::Correct, "@locales.showcorrect"),
                    (PropertyStatus::Missing, "@locales.showmissing"),
                    (PropertyStatus::Same, "@locales.showsame"),
                ]
                .into_iter()
                .enumerate()
                {
                    push(
                        Hit::Toggle(status),
                        Bounds::new(
                            cx - 225.0 * s,
                            top - 85.0 * s - (i + 1) as f32 * step,
                            450.0 * s,
                            100.0 * s,
                        ),
                        label,
                        true,
                    );
                }
            }
            Page::Edit | Page::Locale(_) => {
                let (count, width) = if self.page == Page::Edit {
                    (3, 450.0)
                } else {
                    (2, 350.0)
                };
                push(Hit::Copy, center(0, count, width), "@copy.clipboard", true);
                push(
                    Hit::Paste,
                    center(1, count, width),
                    "@load.clipboard",
                    self.clipboard_available,
                );
                if self.page == Page::Edit {
                    push(
                        Hit::Revert,
                        center(2, count, width),
                        "@locales.rollback",
                        !self.model.saved,
                    );
                }
            }
            Page::Property(key, _) => {
                push(Hit::Other, center(0, 4, 450.0), "@locales.addtoother", true);
                push(
                    Hit::View,
                    center(1, 4, 450.0),
                    "@locales.viewproperty",
                    true,
                );
                push(Hit::Icon, center(2, 4, 450.0), "@locales.addicon", true);
                push(
                    Hit::RevertProperty,
                    center(3, 4, 450.0),
                    "@locales.rollback",
                    self.model.can_rollback_property(key),
                );
            }
            Page::View(_) => {
                for (i, r) in self.card_bounds().into_iter().enumerate() {
                    let card = &self.cards[i];
                    if !self.model.locales[&card.locale].contains_key(&card.key) {
                        push(
                            Hit::Missing(card.locale.clone(), card.key.clone()),
                            Bounds::new(
                                r.x + (r.width - 160.0 * s) / 2.0,
                                r.y + 50.0 * s,
                                160.0 * s,
                                50.0 * s,
                            ),
                            "@add",
                            true,
                        );
                    }
                }
            }
            Page::Icons(..) => {
                for (index, b) in self.icons.buttons(p, &self.scroll, s) {
                    push(Hit::PickIcon(index), b, "", true);
                }
            }
            Page::ConfirmDelete(_) | Page::ConfirmClose => {
                push(Hit::Cancel, center(0, 2, 210.0), "@cancel", true);
                push(Hit::Confirm, center(1, 2, 210.0), "@ok", true);
            }
        }
        if !matches!(
            self.page,
            Page::Main | Page::ConfirmClose | Page::ConfirmDelete(_)
        ) {
            push(Hit::Back, footer(0.0), "@back", true);
        }
        buttons
    }
}
