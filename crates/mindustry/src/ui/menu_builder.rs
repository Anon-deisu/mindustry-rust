// Source: core/src/mindustry/ui/builder/MenuBuilder.java
// Source: core/src/mindustry/ui/builder/UiBuilder.java
// Source: core/src/mindustry/ui/builder/UiKey.java
// Source: core/src/mindustry/ui/builder/MenuResult.java
// Source: core/src/mindustry/ui/builder/UiDslParser.java
// Source: core/src/mindustry/ui/builder/UiDslWriter.java
// Source: core/src/mindustry/ui/builder/UiTreeBuilder.java
// Source: core/src/mindustry/ui/builder/UiStyleLookup.java
// Source: core/src/mindustry/io/TypeIO.java (UI builder and menu result codecs)
// Source: Arc/arc-core/src/arc/scene/ui/layout/Table.java
// Source: Arc/arc-core/src/arc/scene/ui/layout/Cell.java
// Source: Arc/arc-core/src/arc/scene/ui/layout/WrapTable.java
// Source: Arc/arc-core/src/arc/scene/ui/layout/Stack.java
// Source: Arc/arc-core/src/arc/scene/ui/ButtonGroup.java
use crate::{
    arc::{
        scene::ui::scroll_pane::{DrawableMetrics, PaneRect, ScrollPane, ScrollPaneStyle},
        util::strings::parse_float,
    },
    io::{
        data::{Reads, Writes},
        type_io,
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fmt,
    io::{self, Read, Write},
    rc::Rc,
    time::Instant,
};

macro_rules! keys {
    ($($variant:ident => $name:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        #[repr(u16)]
        pub enum UiKey { $($variant),* }
        impl UiKey {
            pub const ALL: &'static [Self] = &[$(Self::$variant),*];
            pub fn name(self) -> &'static str { match self { $(Self::$variant => $name),* } }
            pub fn from_name(name: &str) -> Option<Self> { match name { $($name => Some(Self::$variant),)* _=>None } }
            fn read(index: usize) -> io::Result<Self> {
                Self::ALL.get(index).copied().ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,format!("Unknown UI key ordinal {index}")))
            }
            pub fn is_node(self) -> bool { (self as u16) < Self::Row as u16 }
        }
    };
}
keys! {
    Table=>"table", Pane=>"pane", Stack=>"stack", Label=>"label", Image=>"image", Button=>"button", ImageButton=>"imageButton",
    Field=>"field", Check=>"check", Slider=>"slider", Space=>"space", Defaults=>"defaults", ButtonTable=>"buttonTable", Row=>"row",
    Text=>"text", Wrap=>"wrap", Region=>"region", Icon=>"icon", Placeholder=>"placeholder", Scaling=>"scaling", Background=>"background",
    Margin=>"margin", Id=>"id", Hint=>"hint", MaxLength=>"maxLength", Checked=>"checked", Min=>"min", Max=>"max", Step=>"step",
    DefaultValue=>"defaultValue", Clicked=>"clicked", Enter=>"enter", Style=>"style", Group=>"group", Condition=>"condition", Color=>"color", Disabled=>"disabled",
    Grow=>"grow", GrowX=>"growX", GrowY=>"growY", Fill=>"fill", FillX=>"fillX", FillY=>"fillY", Expand=>"expand", ExpandX=>"expandX", ExpandY=>"expandY",
    Width=>"width", Height=>"height", Size=>"size", MinWidth=>"minWidth", MaxWidth=>"maxWidth", MinHeight=>"minHeight", MaxHeight=>"maxHeight",
    Pad=>"pad", PadTop=>"padTop", PadLeft=>"padLeft", PadBottom=>"padBottom", PadRight=>"padRight", Align=>"align", LabelAlign=>"labelAlign",
    Colspan=>"colspan", Uniform=>"uniform", UniformX=>"uniformX", UniformY=>"uniformY",
}
#[derive(Clone, Debug, PartialEq)]
pub enum EntryValue {
    String(String),
    Float(f32),
    Bool(bool),
    Node(Box<NodeBuilder>),
}
impl From<&str> for EntryValue {
    fn from(value: &str) -> Self {
        Self::String(value.into())
    }
}
impl From<String> for EntryValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}
impl From<f32> for EntryValue {
    fn from(value: f32) -> Self {
        Self::Float(value)
    }
}
impl From<bool> for EntryValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: UiKey,
    pub value: EntryValue,
}
#[derive(Clone, Debug, PartialEq)]
pub struct NodeBuilder {
    pub kind: UiKey,
    pub entries: Vec<Entry>,
}
impl NodeBuilder {
    pub fn new(kind: UiKey) -> Self {
        assert!(kind.is_node(), "Unknown node type {kind:?}");
        Self {
            kind,
            entries: Vec::new(),
        }
    }
    pub fn table() -> Self {
        Self::new(UiKey::Table)
    }
    pub fn prop(mut self, key: UiKey, value: impl Into<EntryValue>) -> Self {
        self.entries.push(Entry {
            key,
            value: value.into(),
        });
        self
    }
    pub fn add(mut self, child: NodeBuilder) -> Self {
        self.entries.push(Entry {
            key: child.kind,
            value: EntryValue::Node(Box::new(child)),
        });
        self
    }
    pub fn row(self) -> Self {
        self.prop(UiKey::Row, true)
    }
    pub fn string(&self, key: UiKey) -> Option<&str> {
        self.entries.iter().find_map(|e| match &e.value {
            EntryValue::String(s) if e.key == key => Some(s.as_str()),
            _ => None,
        })
    }
    pub fn number(&self, key: UiKey) -> Option<f32> {
        self.entries.iter().find_map(|e| match e.value {
            EntryValue::Float(n) if e.key == key => Some(n),
            _ => None,
        })
    }
    pub fn boolean(&self, key: UiKey, default: bool) -> bool {
        self.entries
            .iter()
            .find_map(|e| match e.value {
                EntryValue::Bool(b) if e.key == key => Some(b),
                _ => None,
            })
            .unwrap_or(default)
    }
    pub fn read<R: Read>(input: &mut Reads<R>) -> io::Result<Self> {
        let kind = UiKey::read(input.read_u8()? as usize)?;
        if !kind.is_node() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unknown node type {}", kind.name()),
            ));
        }
        let count = input.read_u16()?;
        let mut entries = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let key = UiKey::read(input.read_u16()? as usize)?;
            let tag = input.read_u8()?;
            let value = match tag {
                0 => EntryValue::String(input.read_utf()?),
                1 => EntryValue::Float(input.read_f32()?),
                2 => EntryValue::Bool(input.read_bool()?),
                3 => EntryValue::Node(Box::new(Self::read(input)?)),
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Unknown entry value tag {tag}"),
                    ));
                }
            };
            entries.push(Entry { key, value });
        }
        Ok(Self { kind, entries })
    }
    pub fn write<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()> {
        output.write_u8(self.kind as u8)?;
        output.write_u16(self.entries.len() as u16)?;
        for entry in &self.entries {
            output.write_u16(entry.key as u16)?;
            match &entry.value {
                EntryValue::String(value) => {
                    output.write_u8(0)?;
                    output.write_utf(value)?;
                }
                EntryValue::Float(value) => {
                    output.write_u8(1)?;
                    output.write_f32(*value)?;
                }
                EntryValue::Bool(value) => {
                    output.write_u8(2)?;
                    output.write_bool(*value)?;
                }
                EntryValue::Node(value) => {
                    output.write_u8(3)?;
                    value.write(output)?;
                }
            }
        }
        Ok(())
    }
    pub fn parse(source: &str) -> Result<Self, DslError> {
        DslParser::parse(source)
    }
    pub fn to_dsl(&self) -> String {
        let mut text = String::new();
        write_entries(&mut text, &self.entries, 0);
        text
    }
}
impl fmt::Display for NodeBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_dsl())
    }
}

macro_rules! builder_properties {
    (strings{$($method:ident=>$key:ident),*} numbers{$($number:ident=>$numkey:ident),*} flags{$($flag:ident=>$flagkey:ident),*})=>{
        impl NodeBuilder{
            $(pub fn $method(self,value:impl Into<String>)->Self{self.prop(UiKey::$key,value.into())})*
            $(pub fn $number(self,value:f32)->Self{self.prop(UiKey::$numkey,value)})*
            $(pub fn $flag(self)->Self{self.prop(UiKey::$flagkey,true)})*
        }
    }
}
builder_properties! {
    strings{id=>Id,condition=>Condition,align=>Align,color=>Color,background=>Background,text=>Text,style=>Style,
        label_align=>LabelAlign,region=>Region,placeholder=>Placeholder,scaling=>Scaling,icon=>Icon,clicked=>Clicked,
        group=>Group,hint=>Hint,enter=>Enter}
    numbers{width=>Width,height=>Height,size=>Size,min_width=>MinWidth,max_width=>MaxWidth,min_height=>MinHeight,max_height=>MaxHeight,
        pad=>Pad,pad_top=>PadTop,pad_left=>PadLeft,pad_bottom=>PadBottom,pad_right=>PadRight,margin=>Margin,min=>Min,max=>Max,step=>Step,default_value=>DefaultValue}
    flags{grow=>Grow,grow_x=>GrowX,grow_y=>GrowY,fill=>Fill,fill_x=>FillX,fill_y=>FillY,expand=>Expand,expand_x=>ExpandX,expand_y=>ExpandY,
        uniform=>Uniform,uniform_x=>UniformX,uniform_y=>UniformY}
}
impl NodeBuilder {
    pub fn colspan(self, value: i32) -> Self {
        self.prop(UiKey::Colspan, value as f32)
    }
    pub fn max_length(self, value: i32) -> Self {
        self.prop(UiKey::MaxLength, value as f32)
    }
    pub fn wrap(self, value: bool) -> Self {
        self.prop(UiKey::Wrap, value)
    }
    pub fn disabled(self, value: bool) -> Self {
        self.prop(UiKey::Disabled, value)
    }
    pub fn checked(self, value: bool) -> Self {
        self.prop(UiKey::Checked, value)
    }
}
pub fn table() -> NodeBuilder {
    NodeBuilder::table()
}
pub fn stack() -> NodeBuilder {
    NodeBuilder::new(UiKey::Stack)
}
pub fn pane() -> NodeBuilder {
    NodeBuilder::new(UiKey::Pane)
}
pub fn label(text: impl Into<String>) -> NodeBuilder {
    NodeBuilder::new(UiKey::Label).text(text)
}
pub fn image(region: impl Into<String>) -> NodeBuilder {
    NodeBuilder::new(UiKey::Image).region(region)
}
pub fn button(text: impl Into<String>) -> NodeBuilder {
    NodeBuilder::new(UiKey::Button).text(text)
}
pub fn image_button(icon: impl Into<String>) -> NodeBuilder {
    NodeBuilder::new(UiKey::ImageButton).icon(icon)
}
pub fn field(text: impl Into<String>) -> NodeBuilder {
    NodeBuilder::new(UiKey::Field).text(text)
}
pub fn check(text: impl Into<String>) -> NodeBuilder {
    NodeBuilder::new(UiKey::Check).text(text)
}
pub fn slider(min: f32, max: f32, step: f32) -> NodeBuilder {
    NodeBuilder::new(UiKey::Slider).min(min).max(max).step(step)
}
pub fn space() -> NodeBuilder {
    NodeBuilder::new(UiKey::Space)
}
pub fn defaults() -> NodeBuilder {
    NodeBuilder::new(UiKey::Defaults)
}
pub fn button_table() -> NodeBuilder {
    NodeBuilder::new(UiKey::ButtonTable)
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuBuilder {
    pub id: i32,
    pub token: i64,
    pub title: Option<String>,
    pub hide_on_click: bool,
    pub hide_existing: bool,
    pub fill_screen: bool,
    pub ui: NodeBuilder,
}
impl MenuBuilder {
    pub fn of(ui: NodeBuilder) -> Self {
        Self {
            id: 0,
            token: 0,
            title: None,
            hide_on_click: true,
            hide_existing: true,
            fill_screen: true,
            ui,
        }
    }
    pub fn parse(source: &str) -> Result<Self, DslError> {
        Ok(Self::of(NodeBuilder::parse(source)?))
    }
    pub fn id(mut self, id: i32) -> Self {
        self.id = id;
        self
    }
    pub fn token(mut self, token: i64) -> Self {
        self.token = token;
        self
    }
    pub fn title(mut self, title: Option<String>) -> Self {
        self.title = title;
        self
    }
    pub fn hide_on_click(mut self, value: bool) -> Self {
        self.hide_on_click = value;
        self
    }
    pub fn hide_existing(mut self, value: bool) -> Self {
        self.hide_existing = value;
        self
    }
    pub fn fill_screen(mut self, value: bool) -> Self {
        self.fill_screen = value;
        self
    }
    fn packet(&self) -> io::Result<crate::net::rpc::RpcPacket> {
        use crate::net::{rpc::RpcPacket, rpc_schema::RpcId};
        RpcPacket::new(RpcId::MenuBuilder, |output| {
            output.write_i32(self.id)?;
            output.write_i64(self.token)?;
            type_io::write_string(output, self.title.as_deref())?;
            output.write_bool(self.hide_on_click)?;
            output.write_bool(self.hide_existing)?;
            output.write_bool(self.fill_screen)?;
            self.ui.write(output)
        })
    }
    pub fn show(
        &self,
        player: &crate::entities::comp::player_comp::Player,
        net: &mut crate::net::Net,
    ) -> io::Result<()> {
        if net.transmits(crate::net::rpc_schema::RpcId::MenuBuilder) {
            let connection = net
                .connections
                .values()
                .find(|connection| connection.player == Some(player.id))
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::NotConnected,
                        "Player has no network connection",
                    )
                })?
                .id;
            net.send_rpc_to(connection, &self.packet()?)?;
        }
        Ok(())
    }
    pub fn show_all(&self, net: &mut crate::net::Net) -> io::Result<()> {
        if net.transmits(crate::net::rpc_schema::RpcId::MenuBuilder) {
            net.send_rpc(&self.packet()?)?;
        }
        Ok(())
    }
    pub fn update(
        &self,
        player: &crate::entities::comp::player_comp::Player,
        element_id: &str,
        net: &mut crate::net::Net,
    ) -> io::Result<()> {
        use crate::net::{rpc::RpcPacket, rpc_schema::RpcId};
        if net.transmits(RpcId::MenuBuilderUpdate) {
            let connection = net
                .connections
                .values()
                .find(|connection| connection.player == Some(player.id))
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::NotConnected,
                        "Player has no network connection",
                    )
                })?
                .id;
            let packet = RpcPacket::new(RpcId::MenuBuilderUpdate, |output| {
                output.write_i32(self.id)?;
                type_io::write_string(output, Some(element_id))?;
                self.ui.write(output)
            })?;
            net.send_rpc_to(connection, &packet)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuValue {
    Float(f32),
    Bool(bool),
    String(String),
}
/// The MenuResult object's independently retainable public values map.
pub type MenuResultValues = Rc<RefCell<BTreeMap<String, MenuValue>>>;

#[derive(Debug, Default)]
pub struct MenuResultBody {
    pub token: i64,
    pub result: Option<String>,
    pub values: MenuResultValues,
}

/// Clones retain the result created by UiTree or the network decoder.
#[derive(Clone, Debug, Default)]
pub struct MenuResult {
    body: Rc<RefCell<MenuResultBody>>,
}
impl fmt::Display for MenuResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body = self.body.borrow();
        let result = body.result.as_deref().unwrap_or("null");
        write!(formatter, "MenuResult{{token={}, result='{}', values={{", body.token, result)?;

        for (index, (key, value)) in body.values.borrow().iter().enumerate() {
            if index != 0 {
                formatter.write_str(", ")?;
            }
            write!(formatter, "{key}=")?;
            match value {
                MenuValue::Float(value) => {
                    let value = value.to_string();
                    formatter.write_str(&value)?;
                    if !value.contains('.') && !value.contains('e') {
                        formatter.write_str(".0")?;
                    }
                }
                MenuValue::Bool(value) => write!(formatter, "{value}")?,
                MenuValue::String(value) => formatter.write_str(value)?,
            }
        }

        formatter.write_str("}}}")
    }
}
impl PartialEq for MenuResult {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}
impl Eq for MenuResult {}
impl MenuResult {
    pub const MAX_RESULT_LEN: usize = 500;
    pub const MAX_VALUE_LEN: usize = 1000;
    pub const MAX_TOTAL_STRING_LEN: usize = 6000;
    pub const MAX_TOTAL_VALUES: usize = 500;
    pub fn new(result: Option<String>) -> Self {
        Self {
            body: Rc::new(RefCell::new(MenuResultBody {
                result,
                ..MenuResultBody::default()
            })),
        }
    }
    pub fn borrow(&self) -> std::cell::Ref<'_, MenuResultBody> {
        self.body.borrow()
    }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, MenuResultBody> {
        self.body.borrow_mut()
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.body, &other.body)
    }
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.body) as usize
    }
    pub fn reference_count(&self) -> usize {
        Rc::strong_count(&self.body)
    }
    pub fn was_cancelled(&self) -> bool {
        self.body.borrow().result.is_none()
    }
    pub fn is(&self, value: Option<&str>) -> bool {
        self.body.borrow().result.as_deref() == value
    }
    pub fn get_string(&self, id: &str) -> Option<String> {
        match self.body.borrow().values.borrow().get(id) {
            Some(MenuValue::String(v)) => Some(v.clone()),
            _ => None,
        }
    }
    pub fn get_float(&self, id: &str, default: f32) -> f32 {
        match self.body.borrow().values.borrow().get(id) {
            Some(MenuValue::Float(v)) => *v,
            _ => default,
        }
    }
    pub fn get_bool(&self, id: &str, default: bool) -> bool {
        match self.body.borrow().values.borrow().get(id) {
            Some(MenuValue::Bool(v)) => *v,
            _ => default,
        }
    }
    pub fn write<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()> {
        let body = self.body.borrow();
        let values = body.values.borrow();
        output.write_i64(body.token)?;
        type_io::write_string(output, body.result.as_deref())?;
        output.write_u16(values.len().min(Self::MAX_TOTAL_VALUES) as u16)?;
        for (key, value) in values.iter().take(Self::MAX_TOTAL_VALUES) {
            output.write_utf(key)?;
            match value {
                MenuValue::Float(v) => {
                    output.write_u8(0)?;
                    output.write_f32(*v)?;
                }
                MenuValue::Bool(v) => {
                    output.write_u8(1)?;
                    output.write_bool(*v)?;
                }
                MenuValue::String(v) => {
                    output.write_u8(2)?;
                    output.write_utf(v)?;
                }
            }
        }
        Ok(())
    }
    pub fn read<R: Read>(input: &mut Reads<R>) -> io::Result<Self> {
        let token = input.read_i64()?;
        let result = if input.read_u8()? != 0 {
            Some(input.read_utf_limited(Self::MAX_RESULT_LEN)?)
        } else {
            None
        };
        let mut remaining = Self::MAX_TOTAL_STRING_LEN as i32
            - result
                .as_ref()
                .map_or(0, |v| v.encode_utf16().count() as i32);
        let entries = input.read_u16()? as usize;
        if entries > Self::MAX_TOTAL_VALUES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("UI result entry count exceeds max entries: {entries}"),
            ));
        }
        let mut values = BTreeMap::new();
        for _ in 0..entries {
            if remaining <= 0 {
                return Err(long_strings());
            }
            let key = input.read_utf_limited((remaining as usize).min(Self::MAX_VALUE_LEN))?;
            remaining -= key.encode_utf16().count() as i32;
            let tag = input.read_u8()?;
            let value = match tag {
                0 => MenuValue::Float(input.read_f32()?),
                1 => MenuValue::Bool(input.read_bool()?),
                2 => {
                    if remaining <= 0 {
                        return Err(long_strings());
                    }
                    let value =
                        input.read_utf_limited((remaining as usize).min(Self::MAX_VALUE_LEN))?;
                    remaining -= value.encode_utf16().count() as i32;
                    MenuValue::String(value)
                }
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Unknown UI entry type: {tag}"),
                    ));
                }
            };
            values.insert(key, value);
        }
        Ok(Self {
            body: Rc::new(RefCell::new(MenuResultBody {
                token,
                result,
                values: Rc::new(RefCell::new(values)),
            })),
        })
    }
}
fn long_strings() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Too many long strings in MenuResult, reduce your amount of elements/IDs.",
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DslError {
    pub message: String,
    pub line: usize,
}
impl fmt::Display for DslError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at line {}", self.message, self.line)
    }
}
impl std::error::Error for DslError {}
struct DslParser {
    source: Vec<char>,
    position: usize,
    last_quoted: bool,
}
impl DslParser {
    fn parse(source: &str) -> Result<NodeBuilder, DslError> {
        let mut parser = Self {
            source: source.chars().collect(),
            position: 0,
            last_quoted: false,
        };
        let mut root = NodeBuilder::table();
        parser.statements(&mut root)?;
        parser.whitespace();
        if let Some(ch) = parser.peek() {
            return Err(parser.error(format!("Unexpected character '{ch}'")));
        }
        Ok(root)
    }
    fn peek(&self) -> Option<char> {
        self.source.get(self.position).copied()
    }
    fn error(&self, message: String) -> DslError {
        DslError {
            message,
            line: 1 + self.source[..self.position]
                .iter()
                .filter(|ch| **ch == '\n')
                .count(),
        }
    }
    fn whitespace(&mut self) {
        loop {
            match self.peek() {
                Some(ch) if ch.is_whitespace() => self.position += 1,
                Some('/') if self.source.get(self.position + 1) == Some(&'/') => {
                    while self.peek().is_some_and(|ch| ch != '\n') {
                        self.position += 1;
                    }
                }
                _ => break,
            }
        }
    }
    fn token(&mut self) -> String {
        let start = self.position;
        while self
            .peek()
            .is_some_and(|ch| !ch.is_whitespace() && !matches!(ch, '{' | '}' | ':'))
        {
            self.position += 1;
        }
        self.source[start..self.position].iter().collect()
    }
    fn expect(&mut self, ch: char) -> Result<(), DslError> {
        if self.peek() != Some(ch) {
            return Err(self.error(format!(
                "Expected '{ch}', found '{}'",
                self.peek()
                    .map(|ch| ch.to_string())
                    .unwrap_or_else(|| "<eof>".into())
            )));
        }
        self.position += 1;
        Ok(())
    }
    fn statements(&mut self, node: &mut NodeBuilder) -> Result<(), DslError> {
        self.whitespace();
        while self.peek().is_some_and(|ch| ch != '}') {
            self.statement(node)?;
            self.whitespace();
        }
        Ok(())
    }
    fn statement(&mut self, node: &mut NodeBuilder) -> Result<(), DslError> {
        self.whitespace();
        if matches!(self.peek(), None | Some('"')) {
            return Err(self.error("Expected identifier".into()));
        }
        let name = self.token();
        if name.is_empty() {
            return Err(self.error(format!("Unexpected character '{}'", self.peek().unwrap())));
        }
        if name == "row" {
            node.entries.push(Entry {
                key: UiKey::Row,
                value: EntryValue::Bool(true),
            });
            return Ok(());
        }
        let key = UiKey::from_name(&name)
            .ok_or_else(|| self.error(format!("Unknown property: \"{name}\"")))?;
        self.whitespace();
        if self.peek() == Some(':') {
            self.position += 1;
            let raw = self.value()?;
            if key.is_node() {
                let mut child = NodeBuilder::new(key);
                child.entries.push(Entry {
                    key: if key == UiKey::Image {
                        UiKey::Region
                    } else {
                        UiKey::Text
                    },
                    value: EntryValue::String(raw),
                });
                self.whitespace();
                if self.peek() == Some('{') {
                    self.position += 1;
                    self.statements(&mut child)?;
                    self.expect('}')?;
                }
                node.entries.push(Entry {
                    key,
                    value: EntryValue::Node(Box::new(child)),
                });
            } else {
                let value = self.coerce(raw);
                node.entries.push(Entry { key, value });
            }
            return Ok(());
        }
        if self.peek() == Some('{') {
            self.position += 1;
            if !key.is_node() {
                return Err(self.error(format!("Unknown node type '{name}'")));
            }
            let mut child = NodeBuilder::new(key);
            self.statements(&mut child)?;
            self.expect('}')?;
            node.entries.push(Entry {
                key,
                value: EntryValue::Node(Box::new(child)),
            });
            return Ok(());
        }
        if !key.is_node() {
            return Err(self.error(format!("Unknown node type '{name}'")));
        }
        node.entries.push(Entry {
            key,
            value: EntryValue::Node(Box::new(NodeBuilder::new(key))),
        });
        Ok(())
    }
    fn value(&mut self) -> Result<String, DslError> {
        self.whitespace();
        self.last_quoted = self.peek() == Some('"');
        if self.last_quoted {
            self.position += 1;
            let mut value = String::new();
            loop {
                match self.peek() {
                    None => return Err(self.error("Unterminated string starting".into())),
                    Some('"') => {
                        self.position += 1;
                        return Ok(value);
                    }
                    Some('\\') if self.source.get(self.position + 1).is_some() => {
                        let next = self.source[self.position + 1];
                        value.push(if next == 'n' { '\n' } else { next });
                        self.position += 2;
                    }
                    Some(ch) => {
                        value.push(ch);
                        self.position += 1;
                    }
                }
            }
        } else {
            let value = self.token();
            if value.is_empty() {
                Err(self.error("Expected value".into()))
            } else {
                Ok(value)
            }
        }
    }
    fn coerce(&self, value: String) -> EntryValue {
        if self.last_quoted {
            return EntryValue::String(value);
        }
        match value.as_str() {
            "true" => EntryValue::Bool(true),
            "false" => EntryValue::Bool(false),
            _ => {
                let number = parse_float(&value, f32::NAN);
                if number.is_nan() {
                    EntryValue::String(value)
                } else {
                    EntryValue::Float(number)
                }
            }
        }
    }
}
fn write_entries(text: &mut String, entries: &[Entry], depth: usize) {
    for entry in entries {
        text.push_str(&"  ".repeat(depth));
        if entry.key == UiKey::Row && matches!(entry.value, EntryValue::Bool(_)) {
            text.push_str("row\n");
            continue;
        }
        if let EntryValue::Node(child) = &entry.value {
            text.push_str(child.kind.name());
            let shorthand = if child.kind == UiKey::Image {
                UiKey::Region
            } else {
                UiKey::Text
            };
            let selected = child
                .entries
                .iter()
                .position(|e| e.key == shorthand && matches!(e.value, EntryValue::String(_)));
            if let Some(index) = selected {
                text.push_str(": ");
                text.push_str(&format_value(&child.entries[index].value));
            }
            let rest: Vec<_> = child
                .entries
                .iter()
                .enumerate()
                .filter(|(index, _)| Some(*index) != selected)
                .map(|(_, e)| e.clone())
                .collect();
            if rest.is_empty() {
                text.push('\n');
            } else {
                if selected.is_some() {
                    text.push(' ');
                }
                text.push_str("{\n");
                write_entries(text, &rest, depth + 1);
                text.push_str(&"  ".repeat(depth));
                text.push_str("}\n");
            }
        } else {
            text.push_str(entry.key.name());
            text.push_str(": ");
            text.push_str(&format_value(&entry.value));
            text.push('\n');
        }
    }
}
fn format_value(value: &EntryValue) -> String {
    match value {
        EntryValue::Bool(value) => value.to_string(),
        EntryValue::Float(value) => {
            if *value == (*value as i64) as f32 {
                (*value as i64).to_string()
            } else if value.is_infinite() {
                if value.is_sign_positive() {
                    "Infinity".into()
                } else {
                    "-Infinity".into()
                }
            } else {
                value.to_string()
            }
        }
        EntryValue::String(value) => {
            let quoted = value.is_empty()
                || matches!(value.as_str(), "true" | "false")
                || !parse_float(value, f32::NAN).is_nan()
                || value.starts_with("//")
                || value
                    .chars()
                    .any(|ch| ch.is_whitespace() || matches!(ch, '{' | '}' | ':' | '"' | '\\'));
            if quoted {
                format!(
                    "\"{}\"",
                    value
                        .replace('\\', "\\\\")
                        .replace('"', "\\\"")
                        .replace('\n', "\\n")
                )
            } else {
                value.clone()
            }
        }
        EntryValue::Node(_) => unreachable!(),
    }
}

use crate::{
    arc::graphics::Color,
    graphics::draw::{DrawList, FontKind, RegionSource, TextureRegion, align},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
        styles::Drawable,
    },
};

/// Drawable layout data from the same atlas that executes the draw commands.
/// Padding is left/right/top/bottom, in unscaled source pixels.
pub trait MenuAssetSource: RegionSource {
    fn drawable_padding(&self, name: &str) -> [f32; 4];
    fn glyph_min_size(&self, character: char, font: FontKind) -> f32;
}

#[derive(Clone, Copy, Debug, Default)]
struct DrawableSize {
    min: [f32; 2],
    pad: [f32; 4],
}
fn drawable_size(drawable: &Drawable, atlas: &impl MenuAssetSource, scale: f32) -> DrawableSize {
    match drawable {
        Drawable::Atlas(name) | Drawable::Tinted(name, _) => {
            let region = atlas.region(name);
            DrawableSize {
                min: [region.width, region.height],
                pad: atlas.drawable_padding(name),
            }
        }
        Drawable::Region(region) => DrawableSize {
            min: [region.width, region.height],
            pad: [0.0; 4],
        },
        Drawable::Icon(name) => DrawableSize {
            min: [atlas.glyph_min_size(icon_code(name).unwrap(), FontKind::Icon) / scale; 2],
            pad: [0.0; 4],
        },
        Drawable::Glyph(character) => DrawableSize {
            min: [atlas.glyph_min_size(*character, FontKind::Icon) / scale; 2],
            pad: [0.0; 4],
        },
        Drawable::FlatDown => DrawableSize::default(),
    }
}

#[derive(Clone, Debug)]
enum MenuImage {
    Region(TextureRegion),
    Icon {
        character: char,
        font: FontKind,
        size: f32,
    },
}
impl MenuImage {
    fn size(&self, scale: f32) -> [f32; 2] {
        match self {
            Self::Region(region) => [region.width * scale, region.height * scale],
            Self::Icon { size, .. } => [*size; 2],
        }
    }
    fn draw(&self, list: &mut DrawList, b: Bounds, s: f32, scaling: &str) {
        match self {
            Self::Icon {
                character, font, ..
            } => list.glyph_drawable(*character, *font, b.rect()),
            Self::Region(region) => {
                let (w, h) = match scaling {
                    "stretch" => (b.width, b.height),
                    "stretchX" => (b.width, region.height * s),
                    "stretchY" => (region.width * s, b.height),
                    "none" => (region.width * s, region.height * s),
                    mode @ ("fit" | "fill" | "fillX" | "fillY" | "bounded") => {
                        let x = b.width / region.width;
                        let y = b.height / region.height;
                        let factor = match mode {
                            "fill" => x.max(y),
                            "fillX" => x,
                            "fillY" => y,
                            "bounded" => x.min(y).min(s),
                            _ => x.min(y),
                        };
                        (region.width * factor, region.height * factor)
                    }
                    _ => (b.width, b.height),
                };
                list.nine_patch(
                    &region.name,
                    [b.x + (b.width - w) / 2.0, b.y + (b.height - h) / 2.0, w, h],
                    s,
                );
            }
        }
    }
}
fn resolve_image(name: &str, placeholder: Option<&str>, atlas: &impl MenuAssetSource) -> MenuImage {
    if atlas.has_region(name) {
        return MenuImage::Region(atlas.region(name));
    }
    let (icon_name, font) = name
        .strip_suffix("Small")
        .map_or((name, FontKind::Icon), |base| (base, FontKind::Default));
    if let Some(character) = icon_code(icon_name) {
        return MenuImage::Icon {
            character,
            font,
            size: atlas.glyph_min_size(character, font),
        };
    }
    // These are the source-selected atlas assets, never invented texture data.
    if let Some(placeholder) = placeholder {
        return resolve_image(placeholder, None, atlas);
    }
    MenuImage::Region(atlas.region("nomap"))
}
#[derive(Clone, Debug)]
struct CellLayout {
    width: Option<f32>,
    height: Option<f32>,
    min: [Option<f32>; 2],
    max: [Option<f32>; 2],
    pad: [f32; 4],
    fill: [bool; 2],
    expand: [bool; 2],
    uniform: [bool; 2],
    align: i32,
    colspan: usize,
    row: usize,
}
impl Default for CellLayout {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            min: [None; 2],
            max: [None; 2],
            pad: [0.0; 4],
            fill: [false; 2],
            expand: [false; 2],
            uniform: [false; 2],
            align: align::CENTER,
            colspan: 1,
            row: 0,
        }
    }
}
fn parse_align(value: &str) -> i32 {
    match value {
        "top" => align::TOP,
        "bottom" => align::BOTTOM,
        "left" => align::LEFT,
        "right" => align::RIGHT,
        "topLeft" => align::TOP | align::LEFT,
        "topRight" => align::TOP | align::RIGHT,
        "bottomLeft" | "botLeft" => align::BOTTOM | align::LEFT,
        "bottomRight" | "botRight" => align::BOTTOM | align::RIGHT,
        _ => align::CENTER,
    }
}
fn source_color(value: &str) -> Color {
    if let Some(color) = crate::arc::graphics::Colors::get(value) {
        return color;
    }
    let hex = value.strip_prefix('#').unwrap_or(value);
    if !matches!(hex.len(), 6 | 8) {
        return WHITE;
    }
    Color::value_of(hex).unwrap_or(WHITE)
}
impl CellLayout {
    fn apply(&mut self, entry: &Entry) {
        use UiKey::*;
        match &entry.value {
            EntryValue::Bool(true) => match entry.key {
                Grow => {
                    self.fill = [true; 2];
                    self.expand = [true; 2];
                }
                GrowX => {
                    self.fill[0] = true;
                    self.expand[0] = true;
                }
                GrowY => {
                    self.fill[1] = true;
                    self.expand[1] = true;
                }
                Fill => self.fill = [true; 2],
                FillX => self.fill[0] = true,
                FillY => self.fill[1] = true,
                Expand => self.expand = [true; 2],
                ExpandX => self.expand[0] = true,
                ExpandY => self.expand[1] = true,
                Uniform => self.uniform = [true; 2],
                UniformX => self.uniform[0] = true,
                UniformY => self.uniform[1] = true,
                _ => {}
            },
            EntryValue::Float(value) => match entry.key {
                Width => {
                    self.width = Some(*value);
                    self.min[0] = Some(*value);
                    self.max[0] = Some(*value);
                }
                Height => {
                    self.height = Some(*value);
                    self.min[1] = Some(*value);
                    self.max[1] = Some(*value);
                }
                Size => {
                    self.width = Some(*value);
                    self.height = Some(*value);
                    self.min = [Some(*value); 2];
                    self.max = [Some(*value); 2];
                }
                MinWidth => {
                    self.width = None;
                    self.min[0] = Some(*value);
                }
                MaxWidth => {
                    self.width = None;
                    self.max[0] = Some(*value);
                }
                MinHeight => {
                    self.height = None;
                    self.min[1] = Some(*value);
                }
                MaxHeight => {
                    self.height = None;
                    self.max[1] = Some(*value);
                }
                Pad => self.pad = [*value; 4],
                PadTop => self.pad[0] = *value,
                PadLeft => self.pad[1] = *value,
                PadBottom => self.pad[2] = *value,
                PadRight => self.pad[3] = *value,
                Colspan => {
                    self.colspan = *value as usize;
                }
                _ => {}
            },
            EntryValue::String(value) if entry.key == Align => self.align = parse_align(value),
            _ => {}
        }
    }
    fn constrain(&self, mut size: [f32; 2], scale: f32) -> [f32; 2] {
        for axis in 0..2 {
            if let Some(value) = self.min[axis] {
                size[axis] = size[axis].max(value * scale);
            }
            if let Some(value) = self.max[axis].filter(|value| *value > 0.0) {
                size[axis] = size[axis].min(value * scale);
            }
        }
        size
    }
}

#[derive(Clone, Debug)]
struct TreeElement {
    kind: UiKey,
    properties: NodeBuilder,
    children: Vec<usize>,
    cell: CellLayout,
    bounds: Bounds,
    clip: Option<Bounds>,
    context: usize,
    style: String,
    text: String,
    cursor: usize,
    glyph_positions: Vec<(usize, f32)>,
    field_offset: f32,
    selection_all: bool,
    checked: bool,
    disabled: bool,
    slider: f32,
    group: Option<String>,
    image_name: Option<String>,
    image: Option<MenuImage>,
    image_dirty: Rc<Cell<bool>>,
    background: Option<MenuImage>,
    color: Color,
    pane: Option<ScrollPane>,
    pane_layout: Option<[f32; 4]>,
    checkable_style: bool,
    prepared: bool,
    style_sizes: BTreeMap<String, DrawableSize>,
    background_padding: [f32; 4],
}
impl TreeElement {
    fn drawable_size(&self, key: &str) -> DrawableSize {
        self.style_sizes.get(key).copied().unwrap_or_default()
    }
    fn margin(&self) -> [f32; 4] {
        if let Some(value) = self.properties.number(UiKey::Margin) {
            return [value; 4];
        }
        if self.background.is_some() {
            self.background_padding
        } else if matches!(
            self.kind,
            UiKey::ButtonTable | UiKey::Button | UiKey::ImageButton
        ) {
            self.drawable_size("up").pad
        } else {
            [0.0; 4]
        }
    }
    fn button_minimum(&self) -> [f32; 2] {
        ["up", "down", "checked"]
            .into_iter()
            .fold([0.0_f32; 2], |mut size, key| {
                let drawable = self.drawable_size(key);
                size[0] = size[0].max(drawable.min[0]);
                size[1] = size[1].max(drawable.min[1]);
                size
            })
    }
}
/// Native touch phases shared by the menu scene adapter, not by the UI DSL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneTouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

// Source: Arc/input/GestureDetector.java: VelocityTracker (ten event samples).
struct PaneVelocity {
    point: [f32; 2],
    time: Instant,
    samples: [([f32; 2], u128); 10],
    count: usize,
}
impl PaneVelocity {
    fn new(point: [f32; 2], time: Instant) -> Self {
        Self { point, time, samples: [([0.0; 2], 0); 10], count: 0 }
    }
    fn update(&mut self, point: [f32; 2], time: Instant) -> [f32; 2] {
        let delta = [point[0] - self.point[0], point[1] - self.point[1]];
        self.samples[self.count % 10] = (delta, time.duration_since(self.time).as_nanos());
        self.count += 1;
        self.point = point;
        self.time = time;
        delta
    }
    fn velocity(&self) -> [f32; 2] {
        let count = self.count.min(10);
        let elapsed = self.samples[..count].iter().map(|sample| sample.1).sum::<u128>();
        let mean_time = if count == 0 { 0 } else { elapsed / count as u128 };
        if mean_time == 0 { return [0.0; 2]; }
        let delta = self.samples[..count].iter().fold([0.0; 2], |sum, sample| {
            [sum[0] + sample.0[0], sum[1] + sample.0[1]]
        });
        let seconds = mean_time as f32 / 1_000_000_000.0;
        [delta[0] / count as f32 / seconds, delta[1] / count as f32 / seconds]
    }
}

// ScrollPane does not implement pinch/zoom callbacks. Two fingers suspend pan;
// releasing either restarts its tracker at the remaining finger, as in Arc.
pub(crate) struct PaneGesture {
    pane: usize,
    points: [Option<[f32; 2]>; 2],
    center: [f32; 2],
    in_tap: bool,
    pinching: bool,
    cancelled: bool,
    tracker: PaneVelocity,
}
impl PaneGesture {
    pub(crate) fn new(pane: usize, point: [f32; 2], pointer: usize, time: Instant) -> Self {
        let mut gesture = Self {
            pane, points: [None; 2], center: point, in_tap: pointer == 0,
            pinching: pointer == 1, cancelled: false, tracker: PaneVelocity::new(point, time),
        };
        gesture.points[pointer] = Some(point);
        gesture
    }
    fn down(&mut self, point: [f32; 2], pointer: usize, time: Instant) {
        self.points[pointer] = Some(point);
        if pointer == 0 {
            self.tracker = PaneVelocity::new(point, time);
            self.center = point;
            self.cancelled = false;
        }
        self.pinching = pointer == 1 || self.points[1].is_some();
        self.in_tap = !self.pinching;
    }
    pub(crate) fn dragged(&mut self, point: [f32; 2], pointer: usize, time: Instant, half_tap_square_size: f32) -> Option<[f32; 2]> {
        self.points[pointer]?;
        if self.cancelled { return None; }
        self.points[pointer] = Some(point);
        if self.pinching { return None; }
        let delta = self.tracker.update(point, time);
        if (point[0] - self.center[0]).abs() >= half_tap_square_size
            || (point[1] - self.center[1]).abs() >= half_tap_square_size {
            self.in_tap = false;
        }
        (!self.in_tap).then_some(delta)
    }
    pub(crate) fn up(&mut self, point: [f32; 2], pointer: usize, time: Instant, pane: &mut ScrollPane) -> bool {
        if self.points[pointer].take().is_none() { return false; }
        if (point[0] - self.center[0]).abs() >= pane.half_tap_square_size
            || (point[1] - self.center[1]).abs() >= pane.half_tap_square_size {
            self.in_tap = false;
        }
        pane.panning = false;
        if self.cancelled { return false; }
        if self.in_tap { return false; }
        if self.pinching {
            self.pinching = false;
            pane.panning = true;
            if let Some(remaining) = self.points[1 - pointer] {
                self.tracker = PaneVelocity::new(remaining, time);
            }
            return false;
        }
        if time.duration_since(self.tracker.time).as_secs_f32() < 0.15 {
            self.tracker.update(point, time);
            let velocity = self.tracker.velocity();
            return pane.fling_gesture(velocity[0], velocity[1]);
        }
        false
    }
}

pub(crate) fn pane_bounds(parent: Bounds, rect: PaneRect) -> Bounds {
    Bounds::new(parent.x + rect.x, parent.y + rect.y, rect.width, rect.height)
}

#[derive(Default)]
struct BuildContext {
    ids: BTreeMap<String, usize>,
    groups: BTreeMap<String, Vec<usize>>,
}

/// Shared invalidation is the actual Image widget state retained by the listener.
/// Renderer metadata is read when that widget is next laid out, after GPU publish.
#[derive(Clone, Default)]
pub struct StreamImages {
    images: Rc<RefCell<BTreeMap<String, Vec<Rc<Cell<bool>>>>>>,
}
impl StreamImages {
    pub fn texture_streamed(&self, name: &str) {
        if let Some(images) = self.images.borrow().get(name) {
            for image in images {
                image.set(true);
            }
        }
    }
}

/// One retained native widget tree. Build contexts survive table replacement,
/// matching the original click listeners' captured IDs and image references.
pub struct UiTree {
    nodes: Vec<TreeElement>,
    contexts: Vec<BuildContext>,
    pub id_to_element: BTreeMap<String, usize>,
    pub images: BTreeMap<String, Vec<usize>>,
    pub streamed_images: StreamImages,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
    focused: Option<usize>,
    scroll_drag: Option<(usize, i32)>,
    scroll_focus: Option<usize>,
    pane_gesture: Option<PaneGesture>,
    flick_restore: Option<(usize, i32)>,
    touch_ids: [Option<u64>; 2],
    cancel_touch_focus: bool,
    root: usize,
}
impl UiTree {
    pub fn new(builder: &NodeBuilder, viewport: [f32; 2], scale: f32) -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            contexts: vec![BuildContext::default()],
            id_to_element: BTreeMap::new(),
            images: BTreeMap::new(),
            streamed_images: StreamImages::default(),
            viewport,
            scale,
            pointer: [0.0; 2],
            pressed: None,
            focused: None,
            scroll_drag: None,
            scroll_focus: None,
            pane_gesture: None,
            flick_restore: None,
            touch_ids: [None; 2],
            cancel_touch_focus: false,
            root: 0,
        };
        tree.root = tree.make_node(UiKey::Table, &NodeBuilder::table(), 0, false);
        tree.build_into(tree.root, &builder.entries, 0);
        tree
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        if self.scale != scale {
            for node in &mut self.nodes {
                node.prepared = false;
            }
        }
        self.scale = scale;
    }
    fn condition(&self, condition: &str) -> bool {
        let condition = condition.trim();
        if condition == "portrait" {
            return self.viewport[0] < self.viewport[1];
        }
        if condition == "landscape" {
            return self.viewport[0] >= self.viewport[1];
        }
        let values: Vec<_> = condition.split_whitespace().collect();
        if values.len() != 3 {
            return true;
        }
        let dim = match values[0] {
            "width" => self.viewport[0] / self.scale,
            "height" => self.viewport[1] / self.scale,
            _ => 0.0,
        };
        let number = parse_float(values[2], f32::NAN);
        if number.is_nan() {
            return true;
        }
        match values[1] {
            ">=" => dim >= number,
            ">" => dim > number,
            "<=" => dim <= number,
            "<" => dim < number,
            _ => true,
        }
    }
    fn make_node(
        &mut self,
        kind: UiKey,
        node: &NodeBuilder,
        context: usize,
        in_stack: bool,
    ) -> usize {
        let index = self.nodes.len();
        let text = node.string(UiKey::Text).unwrap_or("").to_owned();
        let minimum = node.number(UiKey::Min).unwrap_or(0.0);
        let maximum = node.number(UiKey::Max).unwrap_or(1.0);
        let step = node.number(UiKey::Step).unwrap_or(0.1);
        if kind == UiKey::Slider {
            assert!(minimum <= maximum, "min must be <= max");
            assert!(step > 0.0, "stepSize must be > 0");
        }
        let slider = if kind == UiKey::Slider {
            node.number(UiKey::DefaultValue).map_or(minimum, |value| {
                (((value / step + 0.5).floor() as i32) as f32 * step).clamp(minimum, maximum)
            })
        } else {
            0.0
        };
        let image_name = match kind {
            UiKey::Image => Some(
                node.string(UiKey::Region)
                    .or_else(|| node.string(UiKey::Icon))
                    .unwrap_or("error")
                    .into(),
            ),
            UiKey::Button | UiKey::ImageButton => node.string(UiKey::Icon).map(str::to_owned),
            _ => None,
        };
        let color = node.string(UiKey::Color).map(source_color).unwrap_or(WHITE);
        self.nodes.push(TreeElement {
            kind,
            properties: node.clone(),
            children: Vec::new(),
            cell: CellLayout::default(),
            bounds: Bounds::default(),
            clip: None,
            context,
            style: String::new(),
            cursor: text.len(),
            glyph_positions: Vec::new(),
            field_offset: 0.0,
            text,
            selection_all: false,
            checked: node.boolean(UiKey::Checked, false),
            disabled: !in_stack && node.boolean(UiKey::Disabled, false),
            slider,
            group: node.string(UiKey::Group).map(str::to_owned),
            image_name: image_name.clone(),
            image: None,
            image_dirty: Rc::new(Cell::new(false)),
            background: None,
            color,
            pane: (kind == UiKey::Pane).then(ScrollPane::default),
            pane_layout: None,
            checkable_style: false,
            prepared: false,
            style_sizes: BTreeMap::new(),
            background_padding: [0.0; 4],
        });
        if let Some(name) = image_name.filter(|name| name.starts_with("net-")) {
            self.streamed_images
                .images
                .borrow_mut()
                .entry(name.clone())
                .or_default()
                .push(self.nodes[index].image_dirty.clone());
            self.images.entry(name).or_default().push(index);
        }
        if matches!(kind, UiKey::Button | UiKey::ImageButton | UiKey::Check) {
            self.wire_group(index, node);
        }
        match kind {
            UiKey::Table | UiKey::Pane | UiKey::ButtonTable => {
                self.build_into(index, &node.entries, context)
            }
            UiKey::Stack => {
                for entry in &node.entries {
                    if let EntryValue::Node(child) = &entry.value {
                        if child
                            .string(UiKey::Condition)
                            .is_some_and(|c| !self.condition(c))
                        {
                            continue;
                        }
                        if !entry.key.is_node()
                            || matches!(entry.key, UiKey::Defaults | UiKey::Space)
                        {
                            continue;
                        }
                        let nested = self.make_node(entry.key, child, context, true);
                        self.nodes[index].children.push(nested);
                        self.register_id(nested, child, context);
                    }
                }
            }
            _ => {}
        }
        if kind == UiKey::ButtonTable {
            self.wire_group(index, node);
        }
        index
    }
    fn wire_group(&mut self, index: usize, node: &NodeBuilder) {
        if let Some(group) = node.string(UiKey::Group) {
            let context = self.nodes[index].context;
            let members = self.contexts[context]
                .groups
                .entry(group.into())
                .or_default();
            let checked = self.nodes[index].checked || members.is_empty();
            members.push(index);
            self.nodes[index].checked = false;
            if checked {
                self.set_checked(index, true);
            }
        }
    }
    fn register_id(&mut self, index: usize, node: &NodeBuilder, context: usize) {
        if let Some(name) = node.string(UiKey::Id) {
            self.id_to_element.insert(name.into(), index);
            self.contexts[context].ids.insert(name.into(), index);
        }
    }
    fn build_into(&mut self, parent: usize, entries: &[Entry], context: usize) {
        let mut defaults = Vec::new();
        let mut row = 0;
        for entry in entries {
            if entry.key == UiKey::Row {
                row += 1;
                continue;
            }
            if let EntryValue::Node(node) = &entry.value {
                if entry.key == UiKey::Defaults {
                    defaults.extend(node.entries.clone());
                    continue;
                }
                if node
                    .string(UiKey::Condition)
                    .is_some_and(|c| !self.condition(c))
                {
                    continue;
                }
                if !entry.key.is_node() {
                    continue;
                }
                let index = self.make_node(entry.key, node, context, false);
                let mut cell = CellLayout::default();
                cell.row = row;
                for prop in defaults.iter().chain(node.entries.iter()) {
                    cell.apply(prop);
                    if prop.key == UiKey::Disabled && prop.value == EntryValue::Bool(true) {
                        self.nodes[index].disabled = true;
                    }
                    if prop.key == UiKey::Color {
                        if let EntryValue::String(color) = &prop.value {
                            self.nodes[index].color = source_color(color);
                        }
                    }
                }
                self.nodes[index].cell = cell;
                self.nodes[parent].children.push(index);
                self.register_id(index, node, context);
            } else if matches!(entry.key, UiKey::Background | UiKey::Margin | UiKey::Align) {
                // Loose table props execute in order (the last one wins).
                self.nodes[parent]
                    .properties
                    .entries
                    .retain(|old| old.key != entry.key);
                self.nodes[parent].properties.entries.push(entry.clone());
                self.nodes[parent].prepared = false;
            }
        }
    }
    pub fn update_table(&mut self, table_id: &str, builder: &NodeBuilder) -> bool {
        let Some(index) = self.id_to_element.get(table_id).copied() else {
            return false;
        };
        if !matches!(
            self.nodes[index].kind,
            UiKey::Table | UiKey::Pane | UiKey::ButtonTable
        ) {
            return false;
        }
        self.nodes[index].children.clear();
        let context = self.contexts.len();
        self.contexts.push(BuildContext::default());
        self.build_into(index, &builder.entries, context);
        true
    }
    pub fn texture_streamed(&mut self, name: &str, atlas: &impl RegionSource) {
        if let Some(images) = self.images.get(name) {
            let region = atlas.region(name);
            for &index in images {
                self.nodes[index].image = Some(MenuImage::Region(region.clone()));
            }
        }
    }
    fn prepare(&mut self, atlas: &impl MenuAssetSource, styles: &Styles) {
        for element in &mut self.nodes {
            if element.image_dirty.replace(false) {
                let name = element.image_name.as_ref().unwrap();
                element.image = Some(MenuImage::Region(atlas.region(name)));
            }
            if !element.prepared {
                let (default, kind) = match element.kind {
                    UiKey::Label => ("defaultLabel", "LabelStyle"),
                    UiKey::Button | UiKey::ButtonTable => ("defaultt", "TextButtonStyle"),
                    UiKey::ImageButton => ("defaulti", "ImageButtonStyle"),
                    UiKey::Field => ("defaultField", "TextFieldStyle"),
                    UiKey::Check => ("defaultCheck", "CheckBoxStyle"),
                    UiKey::Slider => ("defaultSlider", "SliderStyle"),
                    UiKey::Pane => ("defaultPane", "ScrollPaneStyle"),
                    _ => ("defaultLabel", "LabelStyle"),
                };
                element.style = element
                    .properties
                    .string(UiKey::Style)
                    .filter(|name| {
                        styles.styles.get(*name).is_some_and(|style| {
                            style.kind == kind
                                || element.kind == UiKey::ButtonTable
                                    && style.kind == "ImageButtonStyle"
                        })
                    })
                    .unwrap_or(default)
                    .into();
                element.checkable_style = styles.get(&element.style).drawable("checked").is_some();
                element.style_sizes = styles
                    .get(&element.style)
                    .properties
                    .iter()
                    .filter_map(|(key, value)| {
                        if let crate::ui::styles::StyleValue::Drawable(drawable) = value {
                            Some(((*key).into(), drawable_size(drawable, atlas, self.scale)))
                        } else {
                            None
                        }
                    })
                    .collect();
                if let Some(pane) = &mut element.pane {
                    element.pane_layout = None;
                    let metric = |key: &str| {
                        element.style_sizes.get(key).map(|size| DrawableMetrics {
                            min_width: size.min[0] * self.scale,
                            min_height: size.min[1] * self.scale,
                            left: size.pad[0] * self.scale,
                            right: size.pad[1] * self.scale,
                            top: size.pad[2] * self.scale,
                            bottom: size.pad[3] * self.scale,
                        })
                    };
                    pane.style = ScrollPaneStyle {
                        background: metric("background"),
                        corner: metric("corner"),
                        h_scroll: metric("hScroll"),
                        h_knob: metric("hScrollKnob"),
                        v_scroll: metric("vScroll"),
                        v_knob: metric("vScrollKnob"),
                    };
                }
                if let Some(name) = &element.image_name {
                    element.image = Some(resolve_image(
                        name,
                        element.properties.string(UiKey::Placeholder),
                        atlas,
                    ));
                }
                element.background = element
                    .properties
                    .string(UiKey::Background)
                    .map(|name| resolve_image(name, Some("error"), atlas));
                element.background_padding = match &element.background {
                    Some(MenuImage::Region(region)) => atlas.drawable_padding(&region.name),
                    _ => [0.0; 4],
                };
                element.prepared = true;
            }
        }
    }
    fn font(&self, index: usize, styles: &Styles) -> FontKind {
        styles
            .get(&self.nodes[index].style)
            .font("font")
            .unwrap_or(FontKind::Default)
    }
    fn preferred(
        &self,
        index: usize,
        available: f32,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) -> [f32; 2] {
        let node = &self.nodes[index];
        let s = self.scale;
        let font = self.font(index, styles);
        let text = bundle.resolve(&node.text);
        let line = metrics.line_height(font, s);
        let width = metrics.width(text, font, s);
        let mut size = match node.kind {
            UiKey::Table if node.properties.boolean(UiKey::Wrap, false) => {
                let (rows, total, max_width) =
                    self.wrap_rows(index, available, bundle, styles, metrics);
                let margin = node.margin().map(|value| value * s);
                let _ = max_width;
                [
                    total + margin[0] + margin[1],
                    rows.iter().map(|row| row.1).sum::<f32>() + margin[2] + margin[3],
                ]
            }
            UiKey::Table | UiKey::Pane | UiKey::ButtonTable => {
                let layout = self.grid(index, available, bundle, styles, metrics);
                let margin = node.margin().map(|value| value * s);
                let mut size = [
                    layout.columns.iter().sum::<f32>() + margin[0] + margin[1],
                    layout.rows.iter().sum::<f32>() + margin[2] + margin[3],
                ];
                if let Some(pane) = &node.pane {
                    if let Some(background) = &node.background {
                        let minimum = background.size(s);
                        size[0] = size[0].max(minimum[0]);
                        size[1] = size[1].max(minimum[1]);
                    }
                    size = pane.pref_size(size);
                }
                if node.kind == UiKey::ButtonTable {
                    let minimum = node.button_minimum();
                    for axis in 0..2 {
                        size[axis] = size[axis].max(minimum[axis] * s);
                    }
                }
                size
            }
            UiKey::Stack => node.children.iter().fold([0.0_f32; 2], |mut size, &child| {
                let next = self.preferred(child, available, bundle, styles, metrics);
                size[0] = size[0].max(next[0]);
                size[1] = size[1].max(next[1]);
                size
            }),
            UiKey::Label if node.properties.boolean(UiKey::Wrap, false) => {
                let w = node.cell.width.map(|v| v * s).unwrap_or_else(|| {
                    if node.bounds.width > 0.0 {
                        node.bounds.width
                    } else {
                        width.min(available)
                    }
                });
                [width, metrics.wrapped_height(text, font, s, w)]
            }
            UiKey::Label => [width, line],
            UiKey::Image => node.image.as_ref().unwrap().size(s),
            UiKey::Button => {
                let pad = node.margin();
                let minimum = node.button_minimum();
                [
                    (width
                        + (pad[0] + pad[1]) * s
                        + if node.image.is_some() { 32.0 * s } else { 0.0 })
                    .max(minimum[0] * s),
                    (line.max(if node.image.is_some() { 32.0 * s } else { 0.0 })
                        + (pad[2] + pad[3]) * s)
                        .max(minimum[1] * s),
                ]
            }
            UiKey::ImageButton => {
                let pad = node.margin();
                let minimum = node.button_minimum();
                let image = node.image.as_ref().map_or([0.0; 2], |image| image.size(s));
                [
                    (image[0] + (pad[0] + pad[1]) * s).max(minimum[0] * s),
                    (image[1] + (pad[2] + pad[3]) * s).max(minimum[1] * s),
                ]
            }
            UiKey::Field => {
                let (padding, minimum) = ["background", "focusedBackground", "disabledBackground"]
                    .into_iter()
                    .fold((0.0_f32, 0.0_f32), |(pad, min), key| {
                        let size = node.drawable_size(key);
                        (pad.max(size.pad[2] + size.pad[3]), min.max(size.min[1]))
                    });
                [150.0 * s, (line + padding * s).max(minimum * s)]
            }
            UiKey::Check => {
                let image = node.drawable_size("checkboxOff");
                [
                    (image.min[0] + 4.0) * s + width,
                    (image.min[1] * s).max(line),
                ]
            }
            UiKey::Slider => {
                let knob = node.drawable_size("knob");
                let background = node.drawable_size("background");
                [140.0 * s, knob.min[1].max(background.min[1]) * s]
            }
            _ => [0.0; 2],
        };
        if matches!(node.kind, UiKey::Table | UiKey::ButtonTable) {
            if let Some(background) = &node.background {
                let minimum = background.size(s);
                for axis in 0..2 {
                    size[axis] = size[axis].max(minimum[axis]);
                }
            }
        }
        node.cell.constrain(size, s)
    }
    fn minimum(
        &self,
        index: usize,
        available: f32,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) -> [f32; 2] {
        let node = &self.nodes[index];
        let s = self.scale;
        let mut size = match node.kind {
            UiKey::Image | UiKey::Pane => [0.0; 2],
            UiKey::Table if node.properties.boolean(UiKey::Wrap, false) => {
                let (rows, _, width) = self.wrap_rows(index, available, bundle, styles, metrics);
                let margin = node.margin().map(|value| value * s);
                [
                    width + margin[0] + margin[1],
                    rows.iter().map(|row| row.1).sum::<f32>() + margin[2] + margin[3],
                ]
            }
            UiKey::Table => {
                let grid = self.grid(index, available, bundle, styles, metrics);
                let margin = node.margin().map(|value| value * s);
                [
                    grid.column_min.iter().sum::<f32>() + margin[0] + margin[1],
                    grid.row_min.iter().sum::<f32>() + margin[2] + margin[3],
                ]
            }
            UiKey::Stack => node.children.iter().fold([0.0_f32; 2], |mut size, &child| {
                let next = self.minimum(child, available, bundle, styles, metrics);
                size[0] = size[0].max(next[0]);
                size[1] = size[1].max(next[1]);
                size
            }),
            _ => self.preferred(index, available, bundle, styles, metrics),
        };
        if node.kind == UiKey::Label && node.properties.boolean(UiKey::Wrap, false) {
            size[0] = 0.0;
        }
        for axis in 0..2 {
            if let Some(value) = node.cell.min[axis] {
                size[axis] = value * s;
            }
        }
        size
    }
    fn wrap_rows(
        &self,
        index: usize,
        available: f32,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) -> (Vec<(Vec<usize>, f32, f32)>, f32, f32) {
        let mut rows = vec![(Vec::new(), 0.0_f32, 0.0_f32)];
        let mut total = 0.0;
        let mut maximum = 0.0_f32;
        for &child in &self.nodes[index].children {
            let cell = &self.nodes[child].cell;
            let size = self.preferred(child, available, bundle, styles, metrics);
            let width = size[0] + (cell.pad[1] + cell.pad[3]) * self.scale;
            let height = size[1] + (cell.pad[0] + cell.pad[2]) * self.scale;
            let last = rows.last().unwrap();
            if last.2 > 0.0 && last.2 + width > available {
                rows.push((Vec::new(), 0.0, 0.0));
            }
            let row = rows.last_mut().unwrap();
            row.0.push(child);
            row.1 = row.1.max(height);
            row.2 += width;
            total += width;
            maximum = maximum.max(width);
        }
        (rows, total, maximum)
    }
    fn grid(
        &self,
        index: usize,
        available: f32,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) -> Grid {
        let node = &self.nodes[index];
        let s = self.scale;
        let mut grid = Grid::default();
        let mut col = 0;
        let mut row = 0;
        let mut source_row = 0;
        for &child in &node.children {
            let cell = &self.nodes[child].cell;
            let size = self.preferred(child, available, bundle, styles, metrics);
            let minimum = self.minimum(child, available, bundle, styles, metrics);
            let width = size[0] + (cell.pad[1] + cell.pad[3]) * s;
            let height = size[1] + (cell.pad[0] + cell.pad[2]) * s;
            if cell.row != source_row {
                row += 1;
                col = 0;
                source_row = cell.row;
            }
            let span = cell.colspan;
            grid.columns.resize(grid.columns.len().max(col + span), 0.0);
            grid.column_min.resize(grid.columns.len(), 0.0);
            grid.column_expand.resize(grid.columns.len(), false);
            grid.rows.resize(row + 1, 0.0);
            grid.row_min.resize(row + 1, 0.0);
            grid.row_expand.resize(row + 1, false);
            if span == 1 {
                grid.columns[col] = grid.columns[col].max(width);
                grid.column_min[col] =
                    grid.column_min[col].max(minimum[0] + (cell.pad[1] + cell.pad[3]) * s);
                grid.column_expand[col] |= cell.expand[0];
            }
            grid.rows[row] = grid.rows[row].max(height);
            grid.row_min[row] = grid.row_min[row].max(minimum[1] + (cell.pad[0] + cell.pad[2]) * s);
            grid.row_expand[row] |= cell.expand[1];
            grid.cells.push((child, row, col, span));
            col += span;
        }
        let mut uniform = [0.0_f32; 2];
        let mut uniform_min = [0.0_f32; 2];
        for &(child, row, col, span) in &grid.cells {
            let cell = &self.nodes[child].cell;
            if cell.expand[0]
                && !grid.column_expand[col..col + span]
                    .iter()
                    .any(|value| *value)
            {
                grid.column_expand[col..col + span].fill(true);
            }
            if cell.uniform[0] && span == 1 {
                let padding = (cell.pad[1] + cell.pad[3]) * s;
                uniform[0] = uniform[0].max(grid.columns[col] - padding);
                uniform_min[0] = uniform_min[0].max(grid.column_min[col] - padding);
            }
            if cell.uniform[1] {
                let padding = (cell.pad[0] + cell.pad[2]) * s;
                uniform[1] = uniform[1].max(grid.rows[row] - padding);
                uniform_min[1] = uniform_min[1].max(grid.row_min[row] - padding);
            }
        }
        for &(child, row, col, span) in &grid.cells {
            let cell = &self.nodes[child].cell;
            if cell.uniform[0] && span == 1 {
                let padding = (cell.pad[1] + cell.pad[3]) * s;
                grid.columns[col] = uniform[0] + padding;
                grid.column_min[col] = uniform_min[0] + padding;
            }
            if cell.uniform[1] {
                let padding = (cell.pad[0] + cell.pad[2]) * s;
                grid.rows[row] = uniform[1] + padding;
                grid.row_min[row] = uniform_min[1] + padding;
            }
        }
        for &(child, _, col, span) in &grid.cells {
            if span == 1 {
                continue;
            }
            let cell = &self.nodes[child].cell;
            let padding = (cell.pad[1] + cell.pad[3]) * s;
            let size = self.preferred(child, available, bundle, styles, metrics);
            let minimum = self.minimum(child, available, bundle, styles, metrics);
            let extra =
                (size[0] + padding - grid.columns[col..col + span].iter().sum::<f32>()).max(0.0);
            let extra_min = (minimum[0] + padding
                - grid.column_min[col..col + span].iter().sum::<f32>())
            .max(0.0);
            let expand = grid.column_expand[col..col + span]
                .iter()
                .filter(|&&value| value)
                .count();
            for column in col..col + span {
                let ratio = if expand == 0 {
                    1.0 / span as f32
                } else if grid.column_expand[column] {
                    1.0 / expand as f32
                } else {
                    0.0
                };
                grid.columns[column] += extra * ratio;
                grid.column_min[column] += extra_min * ratio;
            }
        }
        grid
    }
    pub fn preferred_size(
        &mut self,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        metrics: &impl TextMetrics,
        width: f32,
    ) -> [f32; 2] {
        self.prepare(atlas, styles);
        self.preferred(self.root, width, bundle, styles, metrics)
    }
    pub fn layout(
        &mut self,
        bounds: Bounds,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        metrics: &impl TextMetrics,
    ) {
        self.prepare(atlas, styles);
        self.place(self.root, bounds, None, bundle, styles, metrics);
    }
    fn place(
        &mut self,
        index: usize,
        bounds: Bounds,
        clip: Option<Bounds>,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        self.nodes[index].bounds = bounds;
        self.nodes[index].clip = clip;
        let kind = self.nodes[index].kind;
        if kind == UiKey::Field {
            let font = self.font(index, styles);
            let text = &self.nodes[index].text;
            let positions = std::iter::once((0, 0.0))
                .chain(text.char_indices().map(|(position, ch)| {
                    let end = position + ch.len_utf8();
                    (end, metrics.width(&text[..end], font, self.scale))
                }))
                .collect();
            self.nodes[index].glyph_positions = positions;
            self.nodes[index].field_offset = (metrics.width(
                &self.nodes[index].text[..self.nodes[index].cursor],
                font,
                self.scale,
            ) - bounds.width
                + 20.0 * self.scale)
                .max(0.0);
        }
        if kind == UiKey::Stack {
            for child in self.nodes[index].children.clone() {
                self.place(child, bounds, clip, bundle, styles, metrics);
            }
            return;
        }
        if !matches!(kind, UiKey::Table | UiKey::Pane | UiKey::ButtonTable) {
            return;
        }
        let s = self.scale;
        let margin = self.nodes[index].margin().map(|value| value * s);
        let area = Bounds::new(
            bounds.x + margin[0],
            bounds.y + margin[3],
            bounds.width - margin[0] - margin[1],
            bounds.height - margin[2] - margin[3],
        );
        if kind == UiKey::Table && self.nodes[index].properties.boolean(UiKey::Wrap, false) {
            let (rows, _, _) = self.wrap_rows(index, area.width, bundle, styles, metrics);
            let size = [
                rows.iter().map(|row| row.2).fold(0.0_f32, f32::max),
                rows.iter().map(|row| row.1).sum::<f32>(),
            ];
            let table_align = self.nodes[index]
                .properties
                .string(UiKey::Align)
                .map(parse_align)
                .unwrap_or(align::CENTER);
            let origin = align_bounds(area, size, table_align);
            let mut top = origin.y + origin.height;
            for (children, height, _) in rows {
                let mut x = origin.x;
                for child in children {
                    let cell = self.nodes[child].cell.clone();
                    let size = self.preferred(child, area.width, bundle, styles, metrics);
                    let bounds = Bounds::new(
                        x + cell.pad[1] * s,
                        top - height + (height - size[1] + (cell.pad[2] - cell.pad[0]) * s) / 2.0,
                        size[0],
                        size[1],
                    );
                    self.place(
                        child,
                        table_round(bounds, self.nodes[index].bounds),
                        clip,
                        bundle,
                        styles,
                        metrics,
                    );
                    x += size[0] + (cell.pad[1] + cell.pad[3]) * s;
                }
                top -= height;
            }
            return;
        }
        let mut grid = self.grid(index, area.width, bundle, styles, metrics);
        let preferred = [
            grid.columns.iter().sum::<f32>(),
            grid.rows.iter().sum::<f32>(),
        ];
        let mut area = area;
        let mut child_clip = clip;
        let mut table_bounds = bounds;
        if kind == UiKey::Pane {
            let mut widget_pref = [
                preferred[0] + margin[0] + margin[1],
                preferred[1] + margin[2] + margin[3],
            ];
            if let Some(background) = &self.nodes[index].background {
                let minimum = background.size(s);
                widget_pref[0] = widget_pref[0].max(minimum[0]);
                widget_pref[1] = widget_pref[1].max(minimum[1]);
            }
            let signature = [bounds.width, bounds.height, widget_pref[0], widget_pref[1]];
            let node = &mut self.nodes[index];
            let pane = node.pane.as_mut().unwrap();
            // Arc validate is invalidation-driven. Repeating layout each frame would
            // clamp amountX and erase horizontal overscroll while the finger pans.
            if node.pane_layout != Some(signature) {
                pane.layout(bounds.width, bounds.height, widget_pref);
                node.pane_layout = Some(signature);
            }
            pane.prepare_draw();
            if pane.clip {
                let viewport = pane_bounds(bounds, pane.widget_area);
                child_clip = Some(match clip {
                    Some(clip) => intersection(clip, viewport),
                    None => viewport,
                });
            }
            let position = pane.widget_position();
            table_bounds = Bounds::new(bounds.x + position[0], bounds.y + position[1],
                pane.widget_size[0], pane.widget_size[1]);
            area = Bounds::new(
                bounds.x + position[0] + margin[0],
                bounds.y + position[1] + margin[3],
                pane.widget_size[0] - margin[0] - margin[1],
                pane.widget_size[1] - margin[2] - margin[3],
            );
        }
        weight_dimensions(&mut grid.columns, &grid.column_min, area.width);
        weight_dimensions(&mut grid.rows, &grid.row_min, area.height);
        distribute(&mut grid.columns, &grid.column_expand, area.width);
        distribute(&mut grid.rows, &grid.row_expand, area.height);
        let total = [
            grid.columns.iter().sum::<f32>(),
            grid.rows.iter().sum::<f32>(),
        ];
        let table_align = self.nodes[index]
            .properties
            .string(UiKey::Align)
            .map(parse_align)
            .unwrap_or(align::CENTER);
        let origin = align_bounds(area, total, table_align);
        for (child, row, col, span) in grid.cells {
            let cell = self.nodes[child].cell.clone();
            let x = origin.x + grid.columns[..col].iter().sum::<f32>();
            let y = origin.y + origin.height - grid.rows[..=row].iter().sum::<f32>();
            let w = grid.columns[col..col + span].iter().sum::<f32>();
            let h = grid.rows[row];
            let inside = Bounds::new(
                x + cell.pad[1] * s,
                y + cell.pad[2] * s,
                w - (cell.pad[1] + cell.pad[3]) * s,
                h - (cell.pad[0] + cell.pad[2]) * s,
            );
            let mut size = self.preferred(child, inside.width, bundle, styles, metrics);
            size[0] = size[0].min(inside.width);
            size[1] = size[1].min(inside.height);
            if cell.fill[0] {
                size[0] = inside.width;
            }
            if cell.fill[1] {
                size[1] = inside.height;
            }
            size = cell.constrain(size, s);
            self.place(
                child,
                table_round(
                    align_bounds(inside, size, cell.align),
                    table_bounds,
                ),
                child_clip,
                bundle,
                styles,
                metrics,
            );
        }
    }
    fn set_checked(&mut self, index: usize, checked: bool) {
        if let Some(group) = self.nodes[index].group.clone() {
            let context = self.nodes[index].context;
            let members = self.contexts[context].groups[&group].clone();
            if !checked
                && self.nodes[index].checked
                && members
                    .iter()
                    .filter(|&&member| self.nodes[member].checked)
                    .count()
                    <= 1
            {
                return;
            }
            if checked {
                for member in members {
                    self.nodes[member].checked = false;
                }
            }
        }
        self.nodes[index].checked = checked;
    }
    fn result(&self, index: usize, result: String) -> MenuResult {
        let response = MenuResult::new(Some(result));
        let context = &self.contexts[self.nodes[index].context];
        for (id, &element) in &context.ids {
            let node = &self.nodes[element];
            let value = match node.kind {
                UiKey::Slider => Some(MenuValue::Float(node.slider)),
                UiKey::Field => Some(MenuValue::String(node.text.clone())),
                UiKey::Check => Some(MenuValue::Bool(node.checked)),
                UiKey::Button | UiKey::ImageButton | UiKey::ButtonTable if node.checkable_style => {
                    Some(MenuValue::Bool(node.checked))
                }
                _ => None,
            };
            if let Some(value) = value {
                response.borrow().values.borrow_mut().insert(id.clone(), value);
            }
        }
        response
    }
    fn inside(&self, index: usize) -> bool {
        let node = &self.nodes[index];
        node.bounds.contains(self.pointer[0], self.pointer[1])
            && node
                .clip
                .is_none_or(|clip| clip.contains(self.pointer[0], self.pointer[1]))
    }
    fn hit(&self, index: usize) -> Option<usize> {
        let node = &self.nodes[index];
        if node.pane.is_some() && !node.bounds.contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        if node
            .clip
            .is_some_and(|clip| !clip.contains(self.pointer[0], self.pointer[1]))
        {
            return None;
        }
        if let Some(pane) = &node.pane {
            let x = self.pointer[0] - node.bounds.x;
            let y = self.pointer[1] - node.bounds.y;
            if (pane.scroll[0] && pane.h_scroll_bounds.contains(x, y))
                || (pane.scroll[1] && pane.v_scroll_bounds.contains(x, y))
            { return None; }
        }
        for &child in node.children.iter().rev() {
            if let Some(hit) = self.hit(child) {
                return Some(hit);
            }
        }
        (self.inside(index)
            && !node.disabled
            && matches!(
                node.kind,
                UiKey::Button
                    | UiKey::ImageButton
                    | UiKey::ButtonTable
                    | UiKey::Field
                    | UiKey::Check
                    | UiKey::Slider
            ))
        .then_some(index)
    }
    fn pane_hit(&self, index: usize) -> Option<usize> {
        let node = &self.nodes[index];
        if node.pane.is_some() && !node.bounds.contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        if node.clip.is_some_and(|clip| !clip.contains(self.pointer[0], self.pointer[1])) {
            return None;
        }
        if let Some(pane) = &node.pane {
            let point = [self.pointer[0] - node.bounds.x, self.pointer[1] - node.bounds.y];
            if self.inside(index)
                && ((pane.scroll[0] && pane.h_scroll_bounds.contains(point[0], point[1]))
                    || (pane.scroll[1] && pane.v_scroll_bounds.contains(point[0], point[1])))
            {
                return Some(index);
            }
        }
        for &child in node.children.iter().rev() {
            if let Some(pane) = self.pane_hit(child) {
                return Some(pane);
            }
        }
        (node.kind == UiKey::Pane && self.inside(index)).then_some(index)
    }
    fn slider_at_pointer(&mut self, index: usize) {
        let node = &mut self.nodes[index];
        let b = node.bounds;
        let s = self.scale;
        let min = node.properties.number(UiKey::Min).unwrap_or(0.0);
        let max = node.properties.number(UiKey::Max).unwrap_or(1.0);
        let step = node.properties.number(UiKey::Step).unwrap_or(0.1);
        let background = node.drawable_size("background");
        let knob = node.drawable_size("knob");
        let fraction = ((self.pointer[0] - b.x - (background.pad[0] + knob.min[0] / 2.0) * s)
            / (b.width - (background.pad[0] + background.pad[1] + knob.min[0]) * s))
            .clamp(0.0, 1.0);
        node.slider = ((((min + (max - min) * fraction) / step + 0.5).floor() as i32) as f32
            * step)
            .clamp(min, max);
    }
    /// Scene act drives logical/visual amounts; draw only consumes geometry.
    pub fn act(&mut self, delta: f32) {
        let attached = self.attached_order();
        if self.pane_gesture.as_ref().is_some_and(|gesture| !attached.contains(&gesture.pane))
            || self.scroll_drag.is_some_and(|(pane, _)| !attached.contains(&pane))
        {
            self.cancel_pointer();
        }
        for index in attached {
            if let Some(pane) = &mut self.nodes[index].pane {
                pane.act(delta);
            }
        }
    }
    /// Both axes already use Arc scene signs at the native event boundary.
    pub fn scroll_scene(&mut self, amount_x: f32, amount_y: f32) -> bool {
        let attached = self.attached_order();
        let mut target = self.scroll_focus.filter(|index| attached.contains(index))
            .or_else(|| self.pane_hit(self.root));
        while let Some(index) = target {
            if self.nodes[index].pane.as_mut().unwrap().wheel(amount_x, amount_y) {
                return true;
            }
            // An unscrollable pane leaves the event for its containing pane.
            let mut parent = attached.iter().copied()
                .find(|&candidate| self.nodes[candidate].children.contains(&index));
            target = None;
            while let Some(index) = parent {
                if self.nodes[index].pane.is_some() { target = Some(index); break; }
                parent = attached.iter().copied()
                    .find(|&candidate| self.nodes[candidate].children.contains(&index));
            }
        }
        false
    }
    fn pane_pointer_down(&mut self, pointer: i32, left_button: bool) -> bool {
        let Some(index) = self.pane_hit(self.root) else { return false; };
        self.scroll_focus = Some(index);
        let child_disables_flick = self.hit(self.root)
            .is_some_and(|child| matches!(self.nodes[child].kind, UiKey::Slider | UiKey::Field));
        let node = &mut self.nodes[index];
        let pane = node.pane.as_mut().unwrap();
        if pane.pointer_down(self.pointer[0] - node.bounds.x,
            self.pointer[1] - node.bounds.y, pointer, left_button)
        {
            if pane.is_dragging() {
                self.scroll_drag = Some((index, pointer));
            }
            return true;
        }
        // The capture listener removes only flick handling for the actual
        // hit Slider/TextField. Its own pointer/keyboard input stays active.
        if child_disables_flick && pane.flick_scroll {
            pane.flick_scroll = false;
            self.flick_restore = Some((index, pointer));
        }
        if pane.flick_scroll {
            pane.gesture_touch_down();
            let now = Instant::now();
            match &mut self.pane_gesture {
                Some(gesture) if gesture.pane == index => {
                    gesture.down(self.pointer, pointer as usize, now);
                }
                None => {
                    self.pane_gesture = Some(PaneGesture::new(index, self.pointer, pointer as usize, now));
                }
                Some(_) => {}
            }
        }
        false
    }
    fn pane_pointer_dragged(&mut self, pointer: i32) {
        if let Some((index, owner)) = self.scroll_drag {
            if pointer == owner {
                let node = &mut self.nodes[index];
                node.pane.as_mut().unwrap().pointer_dragged(
                    self.pointer[0] - node.bounds.x, self.pointer[1] - node.bounds.y, pointer);
                return;
            }
        }
        if let Some(gesture) = &mut self.pane_gesture {
            let pane = self.nodes[gesture.pane].pane.as_mut().unwrap();
            if let Some(delta) = gesture.dragged(self.pointer, pointer as usize, Instant::now(), pane.half_tap_square_size) {
                pane.panning = true;
                if pane.pan(delta[0], delta[1]) {
                    // Scene.cancelTouchFocusExcept does not clear keyboard focus.
                    self.pressed = None;
                    self.cancel_touch_focus = true;
                }
            }
        } else if let Some(index) = self.pane_hit(self.root) {
            self.scroll_focus = Some(index);
            self.nodes[index].pane.as_mut().unwrap().mouse_moved();
        }
    }
    fn pane_pointer_up(&mut self, pointer: i32, cancelled: bool) {
        if let Some((index, owner)) = self.flick_restore {
            if pointer == owner {
                self.nodes[index].pane.as_mut().unwrap().flick_scroll = true;
                self.flick_restore = None;
            }
        }
        if let Some((index, owner)) = self.scroll_drag {
            if pointer == owner {
                if self.nodes[index].pane.as_mut().unwrap().pointer_up(pointer) {
                    if let Some(gesture) = &mut self.pane_gesture {
                        if gesture.pane == index {
                            // ScrollPane.cancel calls GestureDetector.cancel: no more
                            // pan/fling for this touch; its eventual up clears panning.
                            gesture.cancelled = true;
                        }
                    }
                }
                self.scroll_drag = None;
                self.pressed = None;
            }
        }
        if let Some(gesture) = &mut self.pane_gesture {
            let pane = self.nodes[gesture.pane].pane.as_mut().unwrap();
            if cancelled {
                gesture.points[pointer as usize] = None;
                pane.cancel();
                pane.panning = false;
                self.pressed = None;
                self.pane_gesture = None;
            } else {
                if gesture.up(self.pointer, pointer as usize, Instant::now(), pane) {
                    self.pressed = None;
                    self.cancel_touch_focus = true;
                }
                if gesture.points.iter().all(Option::is_none) {
                    self.pane_gesture = None;
                }
            }
        }
    }
    pub fn take_cancel_touch_focus(&mut self) -> bool {
        std::mem::take(&mut self.cancel_touch_focus)
    }
    pub fn cancel_pointer(&mut self) {
        if let Some((index, _)) = self.flick_restore.take() {
            self.nodes[index].pane.as_mut().unwrap().flick_scroll = true;
        }
        for node in &mut self.nodes {
            if let Some(pane) = &mut node.pane {
                pane.cancel();
                pane.panning = false;
                pane.fling_timer = 0.0;
                pane.velocity = [0.0; 2];
            }
        }
        self.scroll_drag = None;
        self.pane_gesture = None;
        self.touch_ids = [None; 2];
        self.pressed = None;
        self.cancel_touch_focus = false;
    }
    pub fn input_touch(
        &mut self, id: u64, point: [f32; 2], phase: PaneTouchPhase, clicked: &mut bool,
    ) -> Option<MenuResult> {
        let pointer = if phase == PaneTouchPhase::Started {
            let pointer = self.touch_ids.iter().position(Option::is_none)?;
            self.touch_ids[pointer] = Some(id);
            pointer
        } else {
            self.touch_ids.iter().position(|&touch| touch == Some(id))?
        };
        self.pointer = point;
        let result = match (phase, pointer) {
            (PaneTouchPhase::Started, 0) => self.input_pointer(UiInput::PointerDown, 0, clicked),
            (PaneTouchPhase::Moved, 0) => self.input_pointer(UiInput::PointerMoved { x: point[0], y: point[1] }, 0, clicked),
            (PaneTouchPhase::Ended, 0) => self.input_pointer(UiInput::PointerUp, 0, clicked),
            (PaneTouchPhase::Started, _) => { self.pane_pointer_down(pointer as i32, true); None }
            (PaneTouchPhase::Moved, _) => { self.pane_pointer_dragged(pointer as i32); None }
            (PaneTouchPhase::Ended, _) => { self.pane_pointer_up(pointer as i32, false); None }
            (PaneTouchPhase::Cancelled, _) => { self.pane_pointer_up(pointer as i32, true); self.pressed = None; None }
        };
        if matches!(phase, PaneTouchPhase::Ended | PaneTouchPhase::Cancelled) {
            self.touch_ids[pointer] = None;
        }
        result
    }
    pub fn input(&mut self, event: UiInput, clicked: &mut bool) -> Option<MenuResult> {
        self.input_pointer(event, 0, clicked)
    }
    fn input_pointer(&mut self, event: UiInput, pointer: i32, clicked: &mut bool) -> Option<MenuResult> {
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some(index) = self
                    .pressed
                    .filter(|&i| self.nodes[i].kind == UiKey::Slider)
                {
                    self.slider_at_pointer(index);
                }
                self.pane_pointer_dragged(pointer);
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(self.root);
                if self.pane_pointer_down(pointer, true) {
                    self.pressed = None;
                }
                if let Some(index) = self.pressed {
                    match self.nodes[index].kind {
                        UiKey::Field => {
                            self.focused = Some(index);
                            let node = &mut self.nodes[index];
                            let x = self.pointer[0] - node.bounds.x - 8.0 * self.scale
                                + node.field_offset;
                            let character = node
                                .glyph_positions
                                .iter()
                                .enumerate()
                                .min_by(|a, b| (a.1.1 - x).abs().total_cmp(&(b.1.1 - x).abs()))
                                .unwrap()
                                .0;
                            node.cursor = node
                                .text
                                .char_indices()
                                .nth(character)
                                .map_or(node.text.len(), |(offset, _)| offset);
                            node.selection_all = false;
                        }
                        UiKey::Slider => self.slider_at_pointer(index),
                        _ => self.focused = None,
                    }
                }
            }
            UiInput::PointerUp => {
                self.pane_pointer_up(pointer, false);
                let pressed = self.pressed.take();
                if let Some(index) = self.hit(self.root).filter(|i| Some(*i) == pressed) {
                    if matches!(
                        self.nodes[index].kind,
                        UiKey::Button | UiKey::ImageButton | UiKey::ButtonTable | UiKey::Check
                    ) {
                        *clicked = true;
                        self.set_checked(index, !self.nodes[index].checked);
                        if self.nodes[index].kind != UiKey::Check {
                            if let Some(result) =
                                self.nodes[index].properties.string(UiKey::Clicked)
                            {
                                return Some(self.result(index, result.into()));
                            }
                        }
                    }
                }
            }
            UiInput::PointerRightDown | UiInput::PointerMiddleDown => {
                self.pane_pointer_down(pointer, false);
            }
            UiInput::PointerRightUp | UiInput::PointerMiddleUp => {
                self.pane_pointer_up(pointer, false);
            }
            UiInput::Scroll { amount } => {
                self.scroll_scene(0.0, amount);
            }
            UiInput::KeyEnter => {
                if let Some(index) = self.focused {
                    if let Some(result) = self.nodes[index].properties.string(UiKey::Enter) {
                        return Some(self.result(index, result.into()));
                    }
                }
            }
            UiInput::KeyTab => {
                let fields: Vec<_> = self
                    .attached_order()
                    .into_iter()
                    .filter(|&i| self.nodes[i].kind == UiKey::Field && !self.nodes[i].disabled)
                    .collect();
                if !fields.is_empty() {
                    let next = self
                        .focused
                        .and_then(|focused| fields.iter().position(|&i| i == focused))
                        .map_or(0, |i| (i + 1) % fields.len());
                    self.focused = Some(fields[next]);
                }
            }
            event => {
                if let Some(index) = self.focused {
                    let node = &mut self.nodes[index];
                    let max = node
                        .properties
                        .number(UiKey::MaxLength)
                        .map_or(1000, |v| (v as i32).min(1000));
                    edit_text(
                        &mut node.text,
                        &mut node.cursor,
                        &mut node.selection_all,
                        event,
                        max,
                        false,
                    );
                }
            }
        }
        None
    }
    fn attached_order(&self) -> Vec<usize> {
        fn walk(tree: &UiTree, index: usize, out: &mut Vec<usize>) {
            out.push(index);
            for &child in &tree.nodes[index].children {
                walk(tree, child, out);
            }
        }
        let mut order = Vec::new();
        walk(self, self.root, &mut order);
        order
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        self.draw_element(self.root, list, bundle, styles, metrics, WHITE);
    }
    fn draw_element(
        &self,
        index: usize,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        parent: Color,
    ) {
        let node = &self.nodes[index];
        let b = node.bounds;
        let s = self.scale;
        let style = styles.get(&node.style);
        let mut color = node.color;
        color.r *= parent.r;
        color.g *= parent.g;
        color.b *= parent.b;
        color.a *= parent.a;
        let font = self.font(index, styles);
        let text = bundle.resolve(&node.text);
        if let Some(clip) = node.clip {
            list.push_clip(clip.rect());
        }
        list.color = color;
        if let Some(pane) = &node.pane {
            if let Some(background) = style.drawable("background") {
                background.draw(list, b, s, color.a);
            }
            if let Some(background) = &node.background {
                if pane.clip {
                    list.push_clip(pane_bounds(b, pane.widget_area).rect());
                }
                let position = pane.widget_position();
                background.draw(list, Bounds::new(
                    b.x + position[0], b.y + position[1],
                    pane.widget_size[0], pane.widget_size[1],
                ), s, "stretch");
                if pane.clip { list.pop_clip(); }
            }
        } else if let Some(background) = &node.background {
            background.draw(list, b, s, "stretch");
        }
        match node.kind {
            UiKey::Label => {
                list.color = color;
                let align = node
                    .properties
                    .string(UiKey::LabelAlign)
                    .map(parse_align)
                    .unwrap_or(align::LEFT);
                let x = if align & align::LEFT != 0 {
                    b.x
                } else if align & align::RIGHT != 0 {
                    b.x + b.width
                } else {
                    b.x + b.width / 2.0
                };
                let y = if align & align::TOP != 0 {
                    b.y + b.height
                } else if align & align::BOTTOM != 0 {
                    b.y
                } else {
                    b.y + b.height / 2.0
                };
                if node.properties.boolean(UiKey::Wrap, false) {
                    list.text_wrapped(text, [x, y], b.width, s, align, font);
                } else {
                    list.text(text, [x, y], s, 0.0, align, font);
                }
            }
            UiKey::Image => node.image.as_ref().unwrap().draw(
                list,
                b,
                s,
                node.properties.string(UiKey::Scaling).unwrap_or("stretch"),
            ),
            UiKey::Button | UiKey::ImageButton | UiKey::ButtonTable => {
                let state = if node.disabled {
                    "disabled"
                } else if self.pressed == Some(index) {
                    "down"
                } else if node.checked && node.checkable_style {
                    "checked"
                } else if self.inside(index) {
                    "over"
                } else {
                    "up"
                };
                if let Some(drawable) = style.drawable(state).or_else(|| style.drawable("up")) {
                    drawable.draw(list, b, s, color.a);
                }
                list.color = if node.disabled {
                    rgba(0x808080ff)
                } else {
                    color
                };
                if node.kind == UiKey::Button {
                    let pad = node.margin().map(|value| value * s);
                    let icon_width = if node.image.is_some() { 32.0 * s } else { 0.0 };
                    let left = b.x + pad[0];
                    let width = b.width - pad[0] - pad[1] - icon_width;
                    if let Some(image) = &node.image {
                        image.draw(
                            list,
                            Bounds::new(
                                left,
                                b.y + (b.height - 32.0 * s) / 2.0,
                                32.0 * s,
                                32.0 * s,
                            ),
                            s,
                            "fit",
                        );
                    }
                    list.text_wrapped(
                        text,
                        [left + icon_width + width / 2.0, b.y + b.height / 2.0],
                        width,
                        s,
                        align::CENTER,
                        font,
                    );
                } else if node.kind == UiKey::ImageButton {
                    if let Some(image) = &node.image {
                        let pad = node.margin().map(|value| value * s);
                        let area = Bounds::new(
                            b.x + pad[0],
                            b.y + pad[3],
                            b.width - pad[0] - pad[1],
                            b.height - pad[2] - pad[3],
                        );
                        let image_size = image.size(s);
                        image.draw(
                            list,
                            align_bounds(
                                area,
                                [
                                    image_size[0].min(area.width),
                                    image_size[1].min(area.height),
                                ],
                                align::CENTER,
                            ),
                            s,
                            "fit",
                        );
                    }
                }
            }
            UiKey::Field => {
                if let Some(background) = style.drawable(if node.disabled {
                    "disabledBackground"
                } else {
                    "background"
                }) {
                    background.draw(list, b, s, color.a);
                }
                list.push_clip(b.rect());
                list.color = if node.disabled {
                    rgba(0x808080ff)
                } else {
                    color
                };
                let display = if node.text.is_empty() {
                    node.properties
                        .string(UiKey::Hint)
                        .map(|hint| bundle.resolve(hint))
                        .unwrap_or("")
                } else {
                    &node.text
                };
                let cursor_width = metrics.width(&node.text[..node.cursor], font, s);
                let offset = (cursor_width - b.width + 20.0 * s).max(0.0);
                if node.selection_all && self.focused == Some(index) {
                    if let Some(selection) = style.drawable("selection") {
                        selection.draw(
                            list,
                            Bounds::new(
                                b.x + 8.0 * s - offset,
                                b.y + 4.0 * s,
                                metrics.width(&node.text, font, s),
                                b.height - 8.0 * s,
                            ),
                            s,
                            color.a,
                        );
                    }
                }
                list.color = if node.text.is_empty() {
                    rgba(0x808080ff)
                } else {
                    color
                };
                list.text(
                    display,
                    [b.x + 8.0 * s - offset, b.y + b.height / 2.0],
                    s,
                    0.0,
                    align::LEFT,
                    font,
                );
                if self.focused == Some(index) {
                    if let Some(cursor) = style.drawable("cursor") {
                        cursor.draw(
                            list,
                            Bounds::new(
                                b.x + 8.0 * s + cursor_width - offset,
                                b.y + 6.0 * s,
                                2.0 * s,
                                b.height - 12.0 * s,
                            ),
                            s,
                            color.a,
                        );
                    }
                }
                list.pop_clip();
            }
            UiKey::Check => {
                let image = match (node.checked, node.disabled, self.inside(index)) {
                    (true, true, _) => "checkboxOnDisabled",
                    (false, true, _) => "checkboxOffDisabled",
                    (true, false, true) => "checkboxOnOver",
                    (false, false, true) => "checkboxOver",
                    (true, false, false) => "checkboxOn",
                    (false, false, false) => "checkboxOff",
                };
                let image_size = node.drawable_size(image).min.map(|value| value * s);
                style.drawable(image).unwrap().draw(
                    list,
                    Bounds::new(
                        b.x,
                        b.y + (b.height - image_size[1]) / 2.0,
                        image_size[0],
                        image_size[1],
                    ),
                    s,
                    color.a,
                );
                list.color = color;
                list.text(
                    text,
                    [b.x + image_size[0] + 4.0 * s, b.y + b.height / 2.0],
                    s,
                    0.0,
                    align::LEFT,
                    font,
                );
            }
            UiKey::Slider => {
                let min = node.properties.number(UiKey::Min).unwrap_or(0.0);
                let max = node.properties.number(UiKey::Max).unwrap_or(1.0);
                let fraction = if max == min {
                    0.0
                } else {
                    (node.slider - min) / (max - min)
                };
                let background_size = node.drawable_size("background");
                style.drawable("background").unwrap().draw(
                    list,
                    Bounds::new(
                        b.x,
                        b.y + (b.height - background_size.min[1] * s) / 2.0,
                        b.width,
                        background_size.min[1] * s,
                    ),
                    s,
                    color.a,
                );
                let knob = if self.pressed == Some(index) {
                    "knobDown"
                } else if self.inside(index) {
                    "knobOver"
                } else {
                    "knob"
                };
                let knob_size = node
                    .style_sizes
                    .get(knob)
                    .copied()
                    .unwrap_or_else(|| node.drawable_size("knob"));
                style
                    .drawable(knob)
                    .or_else(|| style.drawable("knob"))
                    .unwrap()
                    .draw(
                        list,
                        Bounds::new(
                            b.x + background_size.pad[0] * s
                                + fraction
                                    * (b.width
                                        - (background_size.pad[0]
                                            + background_size.pad[1]
                                            + knob_size.min[0])
                                            * s),
                            b.y + (b.height - knob_size.min[1] * s) / 2.0,
                            knob_size.min[0] * s,
                            knob_size.min[1] * s,
                        ),
                        s,
                        color.a,
                    );
                let value = crate::arc::util::strings::auto_fixed(node.slider, 2);
                let label = if let Some(key) = node.text.strip_prefix('@') {
                    bundle.format(key, &[&value])
                } else if node.properties.string(UiKey::Text).is_some() {
                    format!("{}: {value}", node.text)
                } else {
                    value
                };
                list.color = color;
                list.text(
                    label,
                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
            _ => {}
        }
        for &child in &node.children {
            self.draw_element(child, list, bundle, styles, metrics, color);
        }
        if let Some(pane) = &node.pane {
            let alpha = color.a * pane.draw_alpha();
            if pane.scroll[0] && pane.scroll[1] {
                if let Some(corner) = style.drawable("corner") {
                    corner.draw(list, pane_bounds(b, pane.corner_bounds()), s, alpha);
                }
            }
            for (enabled, track_key, knob_key, track, knob) in [
                (pane.scroll[0], "hScroll", "hScrollKnob", pane.h_scroll_bounds, pane.h_knob_bounds),
                (pane.scroll[1], "vScroll", "vScrollKnob", pane.v_scroll_bounds, pane.v_knob_bounds),
            ] {
                if enabled {
                    if let Some(drawable) = style.drawable(track_key) {
                        drawable.draw(list, pane_bounds(b, track), s, alpha);
                    }
                    if let Some(drawable) = style.drawable(knob_key) {
                        drawable.draw(list, pane_bounds(b, knob), s, alpha);
                    }
                }
            }
        }
        if node.clip.is_some() {
            list.pop_clip();
        }
    }
}
#[derive(Default)]
struct Grid {
    columns: Vec<f32>,
    rows: Vec<f32>,
    column_min: Vec<f32>,
    row_min: Vec<f32>,
    column_expand: Vec<bool>,
    row_expand: Vec<bool>,
    cells: Vec<(usize, usize, usize, usize)>,
}
fn weight_dimensions(values: &mut [f32], minimum: &[f32], available: f32) {
    let min = minimum.iter().sum::<f32>();
    let grow = values.iter().sum::<f32>() - min;
    if grow == 0.0 {
        values.copy_from_slice(minimum);
    } else {
        let extra = grow.min((available - min).max(0.0));
        for (value, &min) in values.iter_mut().zip(minimum) {
            *value = min + extra * (*value - min) / grow;
        }
    }
}
fn distribute(values: &mut [f32], expand: &[bool], available: f32) {
    let total: f32 = values.iter().sum();
    let count = expand.iter().filter(|&&expand| expand).count();
    if count > 0 {
        let extra = available - total;
        let mut used = 0.0;
        let mut last = 0;
        for (index, (value, &grow)) in values.iter_mut().zip(expand).enumerate() {
            if grow {
                let amount = extra / count as f32;
                *value += amount;
                used += amount;
                last = index;
            }
        }
        values[last] += extra - used;
    }
}
fn align_bounds(area: Bounds, size: [f32; 2], align: i32) -> Bounds {
    Bounds::new(
        if align & align::LEFT != 0 {
            area.x
        } else if align & align::RIGHT != 0 {
            area.x + area.width - size[0]
        } else {
            area.x + (area.width - size[0]) / 2.0
        },
        if align & align::TOP != 0 {
            area.y + area.height - size[1]
        } else if align & align::BOTTOM != 0 {
            area.y
        } else {
            area.y + (area.height - size[1]) / 2.0
        },
        size[0],
        size[1],
    )
}
fn table_round(bounds: Bounds, parent: Bounds) -> Bounds {
    let round = |value: f32| (value + 0.5).floor();
    let height = round(bounds.height);
    let top = parent.y + parent.height - (bounds.y + bounds.height);
    Bounds::new(
        parent.x + round(bounds.x - parent.x),
        parent.y + parent.height - round(top) - height,
        round(bounds.width),
        height,
    )
}
fn intersection(a: Bounds, b: Bounds) -> Bounds {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    Bounds::new(
        x,
        y,
        (a.x + a.width).min(b.x + b.width) - x,
        (a.y + a.height).min(b.y + b.height) - y,
    )
}

pub(crate) fn edit_text(
    text: &mut String,
    cursor: &mut usize,
    selection: &mut bool,
    event: UiInput,
    max_length: i32,
    numeric: bool,
) {
    let remove_selection = |text: &mut String, cursor: &mut usize, selection: &mut bool| {
        if *selection {
            text.clear();
            *cursor = 0;
            *selection = false;
            true
        } else {
            false
        }
    };
    match event {
        UiInput::Text(value) => {
            remove_selection(text, cursor, selection);
            let mut length = text.encode_utf16().count();
            for ch in value
                .chars()
                .filter(|ch| !ch.is_control() && (!numeric || java_digit(*ch)))
            {
                if max_length > 0 && length + ch.len_utf16() > max_length as usize {
                    continue;
                }
                text.insert(*cursor, ch);
                *cursor += ch.len_utf8();
                length += ch.len_utf16();
            }
        }
        UiInput::KeyBackspace => {
            if !remove_selection(text, cursor, selection) && *cursor > 0 {
                let previous = text[..*cursor].char_indices().last().unwrap().0;
                text.drain(previous..*cursor);
                *cursor = previous;
            }
        }
        UiInput::KeyDelete => {
            if !remove_selection(text, cursor, selection) && *cursor < text.len() {
                let end = *cursor + text[*cursor..].chars().next().unwrap().len_utf8();
                text.drain(*cursor..end);
            }
        }
        UiInput::KeyLeft => {
            *selection = false;
            if *cursor > 0 {
                *cursor = text[..*cursor].char_indices().last().unwrap().0;
            }
        }
        UiInput::KeyRight => {
            *selection = false;
            if *cursor < text.len() {
                *cursor += text[*cursor..].chars().next().unwrap().len_utf8();
            }
        }
        UiInput::KeyHome => {
            *selection = false;
            *cursor = 0;
        }
        UiInput::KeyEnd => {
            *selection = false;
            *cursor = text.len();
        }
        UiInput::SelectAll => *selection = true,
        _ => {}
    }
}

fn java_digit(character: char) -> bool {
    // Arc's TextFieldFilter calls Character.isDigit(char), not Unicode number.
    static DECIMAL: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    character.len_utf16() == 1
        && DECIMAL
            .get_or_init(|| regex::Regex::new(r"^\p{Nd}$").unwrap())
            .is_match(character.encode_utf8(&mut [0; 4]))
}
