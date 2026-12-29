// Source: core/src/mindustry/logic/LCanvas.java (StatementElem)
// Source: core/src/mindustry/logic/LStatement.java (field, fields, col, fieldAlignSelect)
// Source: core/src/mindustry/logic/LStatements.java (build)
// Source: Arc/arc-core/src/arc/scene/ui/layout/WrapTable.java
use super::{
    Bounds, Bundle, FieldPicker, FontKind, LCanvas, LStatement, StatementField, TextMetrics,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Cell {
    Label(String),
    Parameter(String),
    Editor(usize),
    Button(usize),
    Picker(usize),
}

#[derive(Clone, Debug)]
pub(super) struct Part {
    pub cell: Cell,
    rect: Bounds,
}

impl Part {
    pub fn bounds(&self, card: Bounds, scale: f32) -> Bounds {
        Bounds::new(
            card.x + (8.0 + self.rect.x) * scale,
            card.y + card.height - (40.0 + self.rect.y + self.rect.height) * scale,
            self.rect.width * scale,
            self.rect.height * scale,
        )
    }
}

#[derive(Default, Clone, Debug)]
pub(super) struct StatementLayout {
    pub parts: Vec<Part>,
    pub height: f32,
}

/// WrapTable measures each nested Table as one indivisible element. In
/// particular an "x" label must stay with its editor when the row wraps.
#[derive(Default)]
struct Group {
    parts: Vec<Part>,
    width: f32,
    height: f32,
}

struct Table<'a, M> {
    metrics: &'a M,
    bundle: &'a Bundle,
    localized: bool,
    compact: bool,
    scale: f32,
    groups: Vec<Group>,
}

impl<M: TextMetrics> Table<'_, M> {
    fn cell(&mut self, cell: Cell, w: f32, h: f32, left: f32, right: f32, vertical: f32) {
        self.groups.push(Group {
            parts: vec![Part {
                cell,
                rect: Bounds::new(left, 0.0, w, h),
            }],
            width: left + w + right,
            height: h + 2.0 * vertical,
        });
    }

    fn group(&mut self, inner: impl FnOnce(&mut Self)) {
        let start = self.groups.len();
        inner(self);
        let mut group = Group::default();
        for mut child in self.groups.drain(start..) {
            for part in &mut child.parts {
                part.rect.x += group.width;
            }
            group.parts.extend(child.parts);
            group.width += child.width;
            group.height = group.height.max(child.height);
        }
        self.groups.push(group);
    }

    fn space(&mut self, width: f32) {
        self.groups.push(Group {
            width,
            ..Group::default()
        });
    }

    fn compact_break(&mut self) {
        if self.compact {
            self.space(200.0);
        }
    }

    fn text(&mut self, key: &str, left: f32, right: f32, make: fn(String) -> Cell) {
        let text = if self.localized {
            self.bundle.get(&format!("name.token.{key}")).unwrap_or(key)
        } else {
            key
        };
        let width = self.metrics.width(text, FontKind::Default, self.scale) / self.scale;
        let height = self.metrics.line_height(FontKind::Default, self.scale) / self.scale;
        self.cell(make(text.into()), width, height, left, right, 0.0);
    }

    fn label(&mut self, key: &str, left: f32, right: f32) {
        self.text(key, left, right, Cell::Label);
    }

    fn param(&mut self, key: &str, left: f32, right: f32) {
        self.text(key, left, right, Cell::Parameter);
    }

    fn token(&mut self, key: &str) {
        self.label(key, 0.0, 0.0);
    }

    fn edit(&mut self, index: usize, width: f32, right: f32) {
        self.cell(Cell::Editor(index), width, 40.0, 2.0, right, 2.0);
    }

    fn field(&mut self, index: usize) {
        self.edit(index, 180.0, 2.0);
    }

    fn named(&mut self, index: usize, label: &str, after: bool, width: f32) {
        self.group(|t| {
            if after {
                t.edit(index, width, 4.0);
                t.param(label, 0.0, 12.0);
            } else {
                t.param(label, 10.0, 0.0);
                t.edit(index, width, 10.0);
            }
        });
    }

    fn params(&mut self, fields: &[StatementField]) {
        for f in fields {
            self.named(f.index, f.label, self.compact, 180.0);
            match f.picker {
                Some(FieldPicker::Color | FieldPicker::Layer) => self.picker(f.index, -11.0),
                Some(FieldPicker::Alignment | FieldPicker::LineAlignment) => {
                    self.picker(f.index, -10.0)
                }
                _ => {}
            }
        }
    }

    fn picker(&mut self, index: usize, left: f32) {
        self.cell(Cell::Picker(index), 40.0, 40.0, left, 0.0, 0.0);
    }

    fn button(&mut self, index: usize, width: f32) {
        self.cell(Cell::Button(index), width, 40.0, 4.0, 4.0, 4.0);
    }

    fn left_button(&mut self, index: usize, width: f32) {
        self.cell(Cell::Button(index), width, 40.0, 2.0, 0.0, 0.0);
    }

    fn condition(&mut self, always: bool) {
        let width = if self.compact { 140.0 } else { 180.0 };
        if !always {
            self.edit(2, width, 2.0);
        }
        self.button(1, if always { 90.0 } else { 48.0 });
        if !always {
            self.edit(3, width, 2.0);
        }
    }

    fn build(&mut self, statement: &LStatement, fields: &[StatementField], width: f32) {
        let op = statement.opcode.as_str();
        let f = &statement.fields;
        let compact = self.compact;
        let flag_width = if compact { 100.0 } else { 190.0 };
        match op {
            "noop" | "stop" | "end" => {}
            "read" | "write" => {
                self.label(op, 3.0, 0.0);
                self.field(0);
                self.token(if op == "read" { " = " } else { "to" });
                self.field(1);
                self.token("at");
                self.field(2);
            }
            "draw" => {
                self.left_button(0, 120.0);
                self.compact_break();
                match f[0].as_str() {
                    "stroke" => {
                        self.space(4.0);
                        self.field(1);
                    }
                    "col" => {
                        self.named(1, "color", compact, 144.0);
                        self.picker(1, -11.0);
                    }
                    "print" => {
                        self.params(&fields[1..3]);
                        self.named(3, "align", compact, 170.0);
                        self.picker(3, -10.0);
                    }
                    _ => self.params(&fields[1..]),
                }
            }
            "print" | "format" | "localeprint" => self.edit(0, width - 20.0 * self.scale, 3.0),
            "printchar" | "ubind" => {
                self.label(fields[0].label, 3.0, 0.0);
                self.field(0);
                self.picker(0, -2.0);
            }
            "drawflush" | "printflush" => {
                self.label("to", if op == "drawflush" { 3.0 } else { 0.0 }, 0.0);
                self.field(0);
            }
            "getlink" | "set" => {
                self.field(0);
                self.token(" = ");
                if op == "getlink" {
                    self.token("linknum");
                }
                self.field(1);
            }
            "control" => {
                self.label("set", 3.0, 0.0);
                self.left_button(0, 110.0);
                self.param("of", 0.0, 0.0);
                self.field(1);
                for param in &fields[2..] {
                    self.named(param.index, param.label, fields.len() > 3 && compact, 180.0);
                }
            }
            "radar" | "uradar" => {
                self.field(6);
                self.token(" = ");
                if op == "radar" {
                    self.named(4, "from", compact, 180.0);
                }
                self.group(|t| {
                    t.space(2.0);
                    for index in 0..3 {
                        t.cell(Cell::Button(index), 110.0, 40.0, 0.0, 0.0, 0.0);
                    }
                });
                self.named(5, "order", compact, 180.0);
                self.group(|t| {
                    if !compact {
                        t.param("sort", 0.0, 4.0);
                    }
                    t.cell(Cell::Button(3), 180.0, 40.0, 0.0, 0.0, 0.0);
                    if compact {
                        t.param("sort", 4.0, 0.0);
                    }
                });
            }
            "sensor" => {
                self.field(0);
                self.token(" = ");
                self.edit(2, if compact { 140.0 } else { 180.0 }, 0.0);
                self.picker(2, -1.0);
                self.param("in", 6.0, 6.0);
                self.field(1);
            }
            "op" => {
                self.field(1);
                self.token(" = ");
                for field in &fields[1..] {
                    if field.index == 0 {
                        self.button(0, 64.0);
                    } else {
                        self.field(field.index);
                    }
                }
            }
            "select" => {
                self.field(0);
                self.token(" = ");
                self.token("if");
                self.condition(f[1] == "always");
                self.token("then");
                self.edit(4, 130.0, 2.0);
                self.token("else");
                self.edit(5, 130.0, 2.0);
            }
            "wait" => {
                self.field(0);
                self.token("seconds");
            }
            "lookup" => {
                self.edit(1, 120.0, 2.0);
                self.token("-lookup");
                self.button(0, 64.0);
                self.token(" # ");
                self.field(2);
            }
            "packcolor" | "unpackcolor" => {
                let split = if op == "packcolor" { 1 } else { 4 };
                for i in 0..split {
                    self.field(i);
                }
                self.token(" = ");
                self.token(if op == "packcolor" { "pack" } else { "unpack" });
                for i in split..5 {
                    self.field(i);
                }
            }
            "jump" => {
                self.label("if", 4.0, 0.0);
                self.condition(f[1] == "always");
            }
            "ucontrol" => {
                self.left_button(0, 180.0);
                self.compact_break();
                self.params(&fields[1..]);
            }
            "ulocate" => {
                self.param("find", 0.0, 0.0);
                self.left_button(0, 110.0);
                match f[0].as_str() {
                    "building" => {
                        self.param("group", 0.0, 0.0);
                        self.left_button(1, 120.0);
                        self.params(&fields[2..]);
                    }
                    "ore" => {
                        self.group(|t| {
                            t.named(3, "ore", compact, 180.0);
                            t.picker(3, -2.0);
                        });
                        self.params(&fields[2..]);
                    }
                    _ => self.params(&fields[1..]),
                }
            }
            "query" => {
                self.button(0, 80.0);
                self.button(1, 100.0);
                self.params(&fields[2..]);
            }
            "getblock" => {
                self.named(1, " =", true, 180.0);
                self.button(0, 120.0);
                self.params(&fields[2..]);
            }
            "setblock" => {
                self.label("set", 6.0, 4.0);
                self.button(0, 100.0);
                self.compact_break();
                self.params(&fields[1..]);
            }
            "spawn" | "bullet" => {
                self.named(
                    fields[0].index,
                    if op == "spawn" { "-spawn" } else { "-bullet" },
                    true,
                    180.0,
                );
                self.params(&fields[1..]);
            }
            "status" => {
                self.button(0, 80.0);
                self.edit(1, 240.0, 2.0);
                self.picker(1, -2.0);
                self.params(&fields[2..]);
            }
            "weathersense" | "weatherset" => {
                let index = usize::from(op == "weathersense");
                if index == 1 {
                    self.field(0);
                    self.token(" = ");
                    self.token("weather");
                }
                self.edit(index, 180.0, 0.0);
                self.picker(index, -1.0);
                if index == 0 {
                    self.params(&fields[1..]);
                }
            }
            "spawnwave" | "explosion" | "setrate" => self.params(fields),
            "setrule" => {
                self.button(0, 160.0);
                match f[0].as_str() {
                    "mapArea" => {
                        self.token(" = ");
                        self.params(&fields[1..]);
                    }
                    "ban" | "unban" => {
                        self.token("block-unit");
                        self.field(1);
                    }
                    _ => {
                        if fields.len() == 3 {
                            self.named(2, "of", compact, 180.0);
                        }
                        self.token(" = ");
                        self.field(1);
                    }
                }
            }
            "message" | "cutscene" => {
                self.left_button(0, if op == "message" { 160.0 } else { 120.0 });
                self.compact_break();
                self.params(&fields[1..]);
            }
            "effect" => {
                self.button(0, 150.0);
                self.compact_break();
                for field in &fields[1..] {
                    if field.index == 4 {
                        self.named(4, "color", compact, 120.0);
                        self.picker(4, -11.0);
                    } else {
                        self.named(field.index, field.label, compact, 180.0);
                    }
                }
            }
            "fetch" => {
                self.field(1);
                self.token(" = ");
                self.button(0, 160.0);
                self.params(&fields[2..]);
            }
            "sync" => self.edit(0, 190.0, 2.0),
            "clientdata" => {
                self.token("send ");
                self.field(1);
                self.token(" on ");
                self.field(0);
                self.token(", reliable ");
                self.field(2);
            }
            "getflag" | "setflag" => {
                self.edit(0, flag_width, 2.0);
                self.token(" = ");
                if op == "getflag" {
                    self.token("flag");
                }
                self.edit(1, flag_width, 2.0);
            }
            "setprop" => {
                self.label("set", 6.0, 0.0);
                self.edit(0, 180.0, 0.0);
                self.picker(0, -1.0);
                let width = if compact { 170.0 } else { 180.0 };
                self.param("of", 0.0, 0.0);
                self.edit(1, width, 2.0);
                self.token("to");
                self.edit(2, width, 2.0);
            }
            "playsound" => {
                self.button(0, 160.0);
                self.group(|t| {
                    t.edit(1, 180.0, 0.0);
                    t.picker(1, -1.0);
                });
                self.params(&fields[2..]);
            }
            "playmusic" => {
                self.named(0, "music", compact, flag_width);
                self.named(1, "interrupt", compact, flag_width);
            }
            "setmarker" => {
                self.label("set", 6.0, 0.0);
                self.left_button(0, 190.0);
                self.params(&fields[1..]);
            }
            "makemarker" => {
                self.left_button(0, 180.0);
                self.params(&fields[1..]);
            }
            _ => {
                for field in fields {
                    if field.choices.is_empty() {
                        self.named(field.index, field.label, compact, 180.0);
                    } else {
                        self.button(field.index, 120.0);
                    }
                }
            }
        }
    }

    fn finish(self, width: f32, wrap: bool) -> StatementLayout {
        let mut parts = Vec::new();
        let mut groups = self.groups.into_iter().peekable();
        let mut y = 0.0;
        while groups.peek().is_some() {
            let start = parts.len();
            let mut x = 0.0;
            let mut height = 0.0_f32;
            while let Some(group) = groups.peek() {
                if wrap && x > 0.0 && x + group.width > width {
                    break;
                }
                let group = groups.next().unwrap();
                height = height.max(group.height);
                for mut part in group.parts {
                    part.rect.x += x;
                    parts.push(part);
                }
                x += group.width;
            }
            for part in &mut parts[start..] {
                part.rect.y = y + (height - part.rect.height) / 2.0;
            }
            y += height;
        }
        StatementLayout { parts, height: y }
    }
}

impl LCanvas {
    pub(super) fn layout_statement(
        &self,
        statement: &LStatement,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> StatementLayout {
        let mut table = Table {
            metrics,
            bundle,
            localized: self.localized,
            compact: self.is_compact(),
            scale: self.scale,
            groups: Vec::new(),
        };
        let width = self.target_width() / self.scale;
        table.build(statement, &self.fields(statement), width);
        table.finish(width - 16.0, statement.opcode != "jump")
    }
}
