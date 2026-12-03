// Source: Arc/arc-core/src/arc/scene/ui/TextArea.java
//! TextArea specializes the shared TextField state; it never owns another text buffer.

use super::text_field::TextField;
use crate::ui::element::TextMetrics;
use std::ops::{Deref, DerefMut};

#[derive(Clone, Debug, Default)]
pub(super) struct AreaState {
    pub lines: Vec<(usize, usize)>,
    pub cursor_line: usize,
    pub first_line: usize,
    pub move_offset: Option<f32>,
    pub lines_showing: usize,
    pub pref_rows: f32,
}
impl AreaState {
    pub fn total_lines(&self, text: &[u16]) -> usize {
        self.lines.len() + usize::from(text.last().is_some_and(|&c| c == 10 || c == 13))
    }
}

#[derive(Clone, Debug)]
pub struct TextArea {
    field: TextField,
}
impl Default for TextArea {
    fn default() -> Self {
        let mut field = TextField::default();
        field.area = Some(AreaState::default());
        Self { field }
    }
}
impl TextArea {
    pub fn new(text: &str, metrics: &impl TextMetrics) -> Self {
        let mut area = Self::default();
        area.set_text(text, metrics);
        area.prepare(metrics);
        area.bounds.height = area.pref_height();
        area.prepare(metrics);
        area
    }
    pub fn set_pref_rows(&mut self, rows: f32) {
        self.field.area.as_mut().unwrap().pref_rows = rows;
    }
    pub fn lines(&self) -> usize {
        self.field
            .area
            .as_ref()
            .unwrap()
            .total_lines(&self.field.text)
    }
    pub fn new_line_at_end(&self) -> bool {
        self.field.text.last().is_some_and(|&c| c == 10 || c == 13)
    }
    pub fn cursor_line(&self) -> usize {
        self.field.area.as_ref().unwrap().cursor_line
    }
    pub fn first_line_showing(&self) -> usize {
        self.field.area.as_ref().unwrap().first_line
    }
    pub fn lines_showing(&self) -> usize {
        self.field.area.as_ref().unwrap().lines_showing
    }
    pub fn line_breaks(&self) -> &[(usize, usize)] {
        &self.field.area.as_ref().unwrap().lines
    }
    pub fn move_cursor_line(&mut self, line: isize) {
        self.field.move_cursor_line(line);
    }
    pub fn cursor_x(&self) -> f32 {
        self.field.text_offset + self.field.layout.font_offset + self.field.layout.cursor_x
    }
    pub fn cursor_y(&self) -> f32 {
        let area = self.field.area.as_ref().unwrap();
        self.field.layout.descent / 2.0
            + (area.cursor_line as isize - area.first_line as isize + 1) as f32
                * self.field.layout.line_height
    }
}
impl Deref for TextArea {
    type Target = TextField;
    fn deref(&self) -> &TextField {
        &self.field
    }
}
impl DerefMut for TextArea {
    fn deref_mut(&mut self) -> &mut TextField {
        &mut self.field
    }
}

impl TextField {
    pub(super) fn calculate_lines(&mut self, metrics: &impl TextMetrics) {
        let background = &self.style.background;
        let max_width =
            self.bounds.width - background.as_ref().map_or(0.0, |bg| bg.left + bg.right);
        let height = self.bounds.height - background.as_ref().map_or(0.0, |bg| bg.top + bg.bottom);
        let mut lines = Vec::new();
        let mut line_start = 0;
        let mut last_space = 0;
        for i in 0..self.text.len() {
            if self.text[i] == 10 || self.text[i] == 13 {
                lines.push((line_start, i));
                line_start = i + 1;
            } else {
                // Arc wraps at anything that is not Character.isLetterOrDigit.
                if !super::text_field::java_word(self.text[i]) {
                    last_space = i;
                }
                let layout = metrics.text_field_layout(
                    &self.text[line_start..=i],
                    self.style.font,
                    self.scale,
                );
                let width = layout.font_offset + layout.positions[layout.positions.len() - 1];
                if width > max_width {
                    let end = if line_start >= last_space {
                        i
                    } else {
                        last_space + 1
                    };
                    lines.push((line_start, end));
                    line_start = end;
                    last_space = line_start;
                }
            }
        }
        if line_start < self.text.len() {
            lines.push((line_start, self.text.len()));
        }
        let area = self.area.as_mut().unwrap();
        area.lines = lines;
        area.lines_showing = (height / self.layout.line_height).floor() as usize;
        self.show_cursor();
    }

    pub(super) fn update_current_line(&mut self) {
        let Some(area) = &mut self.area else {
            return;
        };
        let flat: Vec<_> = area
            .lines
            .iter()
            .flat_map(|&(start, end)| [start, end])
            .collect();
        let index = flat
            .iter()
            .position(|&value| self.cursor <= value)
            .unwrap_or(flat.len());
        let line = index / 2;
        if index % 2 == 0
            || index + 1 >= flat.len()
            || self.cursor != flat[index]
            || flat[index + 1] != flat[index]
        {
            if line < area.lines.len()
                || self.text.is_empty()
                || self.text.last().is_some_and(|&c| c == 10 || c == 13)
            {
                area.cursor_line = line;
            }
        }
    }
    pub(super) fn show_cursor(&mut self) {
        self.update_current_line();
        let Some(area) = &mut self.area else {
            return;
        };
        // Direct form of the source's scroll-to-cursor loop, retaining the initial
        // cursor line while the widget has not received its first allocation.
        let last_visible_offset = area.lines_showing.saturating_sub(1);
        if area.cursor_line < area.first_line {
            area.first_line = area.cursor_line;
        } else if area.cursor_line > area.first_line + last_visible_offset {
            area.first_line = area.cursor_line - last_visible_offset;
        }
    }
    pub(super) fn move_cursor_line(&mut self, line: isize) {
        let area = self.area.as_mut().unwrap();
        let lines = area.total_lines(&self.text);
        if line < 0 {
            area.cursor_line = 0;
            self.cursor = 0;
            area.move_offset = None;
        } else if line as usize >= lines {
            let last_line = lines.saturating_sub(1);
            self.cursor = self.text.len();
            if line as usize > lines || last_line == area.cursor_line {
                area.move_offset = None;
            }
            area.cursor_line = last_line;
        } else if line as usize != area.cursor_line {
            if area.move_offset.is_none() {
                area.move_offset =
                    Some(area.lines.get(area.cursor_line).map_or(0.0, |&(start, _)| {
                        self.layout.positions[self.cursor] - self.layout.positions[start]
                    }));
            }
            area.cursor_line = line as usize;
            self.cursor = area
                .lines
                .get(area.cursor_line)
                .map_or(self.text.len(), |&(start, _)| start);
            if let Some(&(start, end)) = area.lines.get(area.cursor_line) {
                while self.cursor < self.text.len()
                    && self.cursor < end
                    && self.layout.positions[self.cursor] - self.layout.positions[start]
                        < area.move_offset.unwrap()
                {
                    self.cursor += 1;
                }
            }
            self.show_cursor();
        }
    }
}
