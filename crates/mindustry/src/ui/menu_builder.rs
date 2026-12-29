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
// Source: Arc/arc-core/src/arc/scene/ui/Slider.java
// Source: Arc/arc-core/src/arc/scene/ui/ProgressBar.java
use super::bundle::java_whitespace;
use crate::{
    arc::{
        math::Mathf,
        structs::ObjectMap,
        util::{floating_decimal::float_to_java_string, strings::parse_float},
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
impl fmt::Display for MenuValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Float(value) => f.write_str(&float_to_java_string(*value)),
            Self::Bool(value) => write!(f, "{value}"),
            Self::String(value) => f.write_str(value),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuResult {
    pub token: i64,
    pub result: Option<String>,
    pub values: ObjectMap<String, MenuValue>,
}
impl fmt::Display for MenuResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "MenuResult{{token={}, result='{}', values={}}}",
            self.token,
            self.result.as_deref().unwrap_or("null"),
            self.values
        )
    }
}
impl MenuResult {
    pub const MAX_RESULT_LEN: usize = 500;
    pub const MAX_VALUE_LEN: usize = 1000;
    pub const MAX_TOTAL_STRING_LEN: usize = 6000;
    pub const MAX_TOTAL_VALUES: usize = 500;
    pub fn new(result: Option<String>) -> Self {
        Self {
            result,
            ..Self::default()
        }
    }
    pub fn was_cancelled(&self) -> bool {
        self.result.is_none()
    }
    pub fn is(&self, value: Option<&str>) -> bool {
        self.result.as_deref() == value
    }
    pub fn get_string(&self, id: &str) -> Option<&str> {
        match self.values.get(&id.to_owned()) {
            Some(MenuValue::String(v)) => Some(v),
            _ => None,
        }
    }
    pub fn get_float(&self, id: &str, default: f32) -> f32 {
        match self.values.get(&id.to_owned()) {
            Some(MenuValue::Float(v)) => *v,
            _ => default,
        }
    }
    pub fn get_bool(&self, id: &str, default: bool) -> bool {
        match self.values.get(&id.to_owned()) {
            Some(MenuValue::Bool(v)) => *v,
            _ => default,
        }
    }
    pub fn write<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()> {
        output.write_i64(self.token)?;
        type_io::write_string(output, self.result.as_deref())?;
        output.write_u16(self.values.len().min(Self::MAX_TOTAL_VALUES) as u16)?;
        for (key, value) in self.values.iter().take(Self::MAX_TOTAL_VALUES) {
            output.write_utf(key)?;
            match value {
                Some(MenuValue::Float(v)) => {
                    output.write_u8(0)?;
                    output.write_f32(*v)?;
                }
                Some(MenuValue::Bool(v)) => {
                    output.write_u8(1)?;
                    output.write_bool(*v)?;
                }
                Some(MenuValue::String(v)) => {
                    output.write_u8(2)?;
                    output.write_utf(v)?;
                }
                None => return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Unknown object type: null",
                )),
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
        let mut values = ObjectMap::new();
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
            token,
            result,
            values,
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
                Some(ch) if java_whitespace(ch) => self.position += 1,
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
            .is_some_and(|ch| !java_whitespace(ch) && !matches!(ch, '{' | '}' | ':'))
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
            } else {
                float_to_java_string(*value)
            }
        }
        EntryValue::String(value) => {
            let quoted = value.is_empty()
                || matches!(value.as_str(), "true" | "false")
                || !parse_float(value, f32::NAN).is_nan()
                || value.starts_with("//")
                || value
                    .chars()
                    .any(|ch| java_whitespace(ch) || matches!(ch, '{' | '}' | ':' | '"' | '\\'));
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
    arc::{
        graphics::Color,
        scene::ui::text_field::{
            TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldInput, TextFieldKey,
            TextFieldStyle, next_focus,
        },
    },
    graphics::draw::{DrawList, FontKind, RegionSource, TextureRegion, align},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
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
        Drawable::Actor(_, image) => drawable_size(image, atlas, scale),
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
        let [width, height] = self.size(s);
        let (w, h) = match scaling {
            "stretchX" => (b.width, height),
            "stretchY" => (width, b.height),
            "none" => (width, height),
            mode @ ("fit" | "fill" | "fillX" | "fillY" | "bounded") => {
                let x = b.width / width;
                let y = b.height / height;
                let factor = match mode {
                    "fill" => x.max(y),
                    "fillX" => x,
                    "fillY" => y,
                    "bounded" => x.min(y).min(1.0),
                    _ => x.min(y),
                };
                (width * factor, height * factor)
            }
            _ => (b.width, b.height),
        };
        // Image.layout truncates the local centering offset to integer pixels.
        let area = [
            b.x + ((b.width - w) / 2.0).trunc(),
            b.y + ((b.height - h) / 2.0).trunc(),
            w,
            h,
        ];
        match self {
            Self::Icon { character, font, .. } => list.glyph_drawable(*character, *font, area),
            Self::Region(region) => list.nine_patch(&region.name, area, s),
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

fn slider_value(value: f32, min: f32, max: f32, step: f32) -> f32 {
    // ProgressBar.setValue: Math.round(float) quantizes before clamping.
    let steps = (f64::from(value / step) + 0.5).floor() as i32;
    Mathf::clamp_range(steps as f32 * step, min, max)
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
    field: Option<Box<TextField>>,
    checked: bool,
    disabled: bool,
    slider: f32,
    group: Option<String>,
    image_name: Option<String>,
    image: Option<MenuImage>,
    image_dirty: Rc<Cell<bool>>,
    background: Option<MenuImage>,
    color: Color,
    style_applied: bool,
    scroll: [f32; 2],
    content_size: [f32; 2],
    checkable_style: bool,
    prepared: bool,
    style_sizes: BTreeMap<String, DrawableSize>,
    background_padding: [f32; 4],
}
impl TreeElement {
    fn slider_knob(&self, pressed: bool, over: bool) -> &'static str {
        if pressed && self.style_sizes.contains_key("knobDown") {
            "knobDown"
        } else if over && self.style_sizes.contains_key("knobOver") {
            "knobOver"
        } else {
            "knob"
        }
    }
    fn slider_label(&self, bundle: &Bundle) -> String {
        let value = crate::arc::util::strings::auto_fixed(self.slider, 2);
        if let Some(key) = self.text.strip_prefix('@') {
            bundle.format(key, &[&value])
        } else if self.properties.string(UiKey::Text).is_some() {
            format!("{}: {value}", self.text)
        } else {
            value
        }
    }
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
#[derive(Default)]
struct BuildContext {
    ids: ObjectMap<String, usize>,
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
    pub images: BTreeMap<String, Vec<usize>>,
    pub streamed_images: StreamImages,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
    focused: Option<usize>,
    scroll_drag: Option<(usize, usize, f32, f32)>,
    root: usize,
}
impl UiTree {
    pub fn new(builder: &NodeBuilder, viewport: [f32; 2], scale: f32) -> io::Result<Self> {
        let mut tree = Self {
            nodes: Vec::new(),
            contexts: vec![BuildContext::default()],
            images: BTreeMap::new(),
            streamed_images: StreamImages::default(),
            viewport,
            scale,
            pointer: [0.0; 2],
            pressed: None,
            focused: None,
            scroll_drag: None,
            root: 0,
        };
        tree.root = tree.make_node(UiKey::Table, &NodeBuilder::table(), 0)?;
        tree.build_into(tree.root, &builder.entries, 0)?;
        Ok(tree)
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
        let condition = condition.trim_matches(|ch| ch <= ' ');
        if condition == "portrait" {
            return self.viewport[0] < self.viewport[1];
        }
        if condition == "landscape" {
            return self.viewport[0] >= self.viewport[1];
        }
        // String.split("\\s+") uses the Java regex ASCII space class, not Character.isWhitespace.
        let values: Vec<_> = condition
            .split(|ch| matches!(ch, '\t'..='\r' | ' '))
            .filter(|value| !value.is_empty())
            .collect();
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
    fn make_node(&mut self, kind: UiKey, node: &NodeBuilder, context: usize) -> io::Result<usize> {
        let index = self.nodes.len();
        let text = node.string(UiKey::Text).unwrap_or("").to_owned();
        let minimum = node.number(UiKey::Min).unwrap_or(0.0);
        let maximum = node.number(UiKey::Max).unwrap_or(1.0);
        let step = node.number(UiKey::Step).unwrap_or(0.1);
        let slider = if kind == UiKey::Slider {
            if minimum > maximum {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "max must be > min. min,max: {}, {}",
                        float_to_java_string(minimum),
                        float_to_java_string(maximum)
                    ),
                ));
            }
            if step <= 0.0 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("stepSize must be > 0: {}", float_to_java_string(step)),
                ));
            }
            node.number(UiKey::DefaultValue)
                .map_or(minimum, |value| slider_value(value, minimum, maximum, step))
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
            field: None,
            text,
            checked: node.boolean(UiKey::Checked, false),
            disabled: false,
            slider,
            group: node.string(UiKey::Group).map(str::to_owned),
            image_name: image_name.clone(),
            image: None,
            image_dirty: Rc::new(Cell::new(false)),
            background: None,
            color,
            style_applied: false,
            scroll: [0.0; 2],
            content_size: [0.0; 2],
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
                self.build_into(index, &node.entries, context)?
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
                        let nested = self.make_node(entry.key, child, context)?;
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
        Ok(index)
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
            self.contexts[context].ids.insert(name.into(), index);
        }
    }
    fn build_into(&mut self, parent: usize, entries: &[Entry], context: usize) -> io::Result<()> {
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
                let index = self.make_node(entry.key, node, context)?;
                let mut cell = CellLayout::default();
                cell.row = row;
                if parent == self.root {
                    // Arc Dialog.cont.defaults().pad(3), before any DSL defaults.
                    cell.pad = [3.0; 4];
                }
                for prop in defaults.iter().chain(node.entries.iter()) {
                    cell.apply(prop);
                    // Only a cell's Disableable child is changed. A slider's outer Stack is not one.
                    if prop.key == UiKey::Disabled
                        && prop.value == EntryValue::Bool(true)
                        && matches!(
                            entry.key,
                            UiKey::Button
                                | UiKey::ImageButton
                                | UiKey::ButtonTable
                                | UiKey::Check
                                | UiKey::Field
                        )
                    {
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
        Ok(())
    }
    pub fn update_table(&mut self, table_id: &str, builder: &NodeBuilder) -> io::Result<bool> {
        let Some(index) = self.contexts[0].ids.get(&table_id.to_owned()).copied() else {
            return Ok(false);
        };
        if !matches!(
            self.nodes[index].kind,
            UiKey::Table | UiKey::Pane | UiKey::ButtonTable
        ) {
            return Ok(false);
        }
        self.nodes[index].children.clear();
        // Table.clear detaches focused fields and cancels pointer focus on the old children.
        let attached = self.attached_order();
        if self.focused.is_some_and(|id| !attached.contains(&id)) {
            self.focus_field(None);
        }
        self.pressed = self.pressed.filter(|id| attached.contains(id));
        self.scroll_drag = self.scroll_drag.filter(|(id, ..)| attached.contains(id));
        let context = self.contexts.len();
        self.contexts.push(BuildContext::default());
        self.build_into(index, &builder.entries, context)?;
        // Menus.menuBuilderUpdate merges into the map captured by the original listeners.
        // Buttons in the replacement subtree still capture only their own build context.
        let (original, replacement) = self.contexts.split_at_mut(context);
        original[0].ids.put_all(&replacement[0].ids);
        Ok(true)
    }
    pub fn texture_streamed(&mut self, name: &str, atlas: &impl RegionSource) {
        if let Some(images) = self.images.get(name) {
            let region = atlas.region(name);
            for &index in images {
                self.nodes[index].image = Some(MenuImage::Region(region.clone()));
            }
        }
    }
    fn prepare(
        &mut self,
        atlas: &impl MenuAssetSource,
        styles: &Styles,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) {
        for element in &mut self.nodes {
            if element.image_dirty.replace(false) {
                let name = element.image_name.as_ref().unwrap();
                element.image = Some(MenuImage::Region(atlas.region(name)));
            }
            if !element.prepared {
                let (default, kind) = match element.kind {
                    UiKey::Label => ("defaultLabel", "LabelStyle"),
                    UiKey::Button => ("defaultt", "TextButtonStyle"),
                    UiKey::ButtonTable => ("defaultb", "TextButtonStyle"),
                    UiKey::ImageButton => ("defaulti", "ImageButtonStyle"),
                    UiKey::Field => ("defaultField", "TextFieldStyle"),
                    UiKey::Check => ("defaultCheck", "CheckBoxStyle"),
                    UiKey::Slider => ("defaultSlider", "SliderStyle"),
                    UiKey::Pane => ("defaultPane", "ScrollPaneStyle"),
                    _ => ("defaultLabel", "LabelStyle"),
                };
                let applied_style = element
                    .properties
                    .string(UiKey::Style)
                    .filter(|name| {
                        styles.styles.get(*name).is_some_and(|style| {
                            style.kind == kind
                                || element.kind == UiKey::ButtonTable
                                    && style.kind == "ImageButtonStyle"
                        })
                    });
                element.style_applied = applied_style.is_some();
                element.style = applied_style.unwrap_or(default).into();
                if element.kind == UiKey::Field {
                    let field = element
                        .field
                        .get_or_insert_with(|| Box::new(TextField::new(&element.text, metrics)));
                    field.scale = self.scale;
                    field.style =
                        TextFieldStyle::from_style(styles.get(&element.style), atlas, self.scale);
                    field.disabled = element.disabled;
                    field.max_length = element
                        .properties
                        .number(UiKey::MaxLength)
                        .map_or(1000, |length| (length as usize).min(1000));
                    field.message_text = element
                        .properties
                        .string(UiKey::Hint)
                        .map(|hint| bundle.resolve(hint).to_owned());
                    field.prepare(metrics);
                }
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
        let line = metrics.wrapped_height(text, font, s, f32::INFINITY);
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
                let field = node.field.as_ref().unwrap();
                [field.pref_width(), field.pref_height()]
            }
            UiKey::Check => {
                let image = node.drawable_size("checkboxOff");
                [
                    (image.min[0] + 4.0) * s + width,
                    (image.min[1] * s).max(line),
                ]
            }
            UiKey::Slider => {
                let knob = node.drawable_size(
                    node.slider_knob(self.pressed == Some(index), self.inside(index)),
                );
                let background = node.drawable_size("background");
                let label = node.slider_label(bundle);
                let font = FontKind::Outline;
                // The Arc slider returns an unscaled 140; Stack takes the max of both children.
                [
                    140.0_f32.max(metrics.width(&label, font, s)),
                    (knob.min[1].max(background.min[1]) * s).max(metrics.wrapped_height(
                        &label,
                        font,
                        s,
                        f32::INFINITY,
                    )),
                ]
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
        self.prepare(atlas, styles, bundle, metrics);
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
        self.prepare(atlas, styles, bundle, metrics);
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
        if let Some(field) = &mut self.nodes[index].field {
            field.set_bounds(bounds, metrics);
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
        self.nodes[index].content_size = preferred;
        let mut area = area;
        let mut child_clip = clip;
        if kind == UiKey::Pane {
            for axis in 0..2 {
                self.nodes[index].scroll[axis] = self.nodes[index].scroll[axis].clamp(
                    0.0,
                    (preferred[axis] - if axis == 0 { area.width } else { area.height }).max(0.0),
                );
            }
            let scroll = self.nodes[index].scroll;
            child_clip = Some(match clip {
                Some(clip) => intersection(clip, area),
                None => area,
            });
            area = Bounds::new(
                area.x - scroll[0],
                area.y + area.height - preferred[1].max(area.height) + scroll[1],
                preferred[0].max(area.width),
                preferred[1].max(area.height),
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
                    self.nodes[index].bounds,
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
    fn result(&self, index: usize, result: String) -> io::Result<MenuResult> {
        let mut response = MenuResult::new(Some(result));
        let context = &self.contexts[self.nodes[index].context];
        for (id, element) in &context.ids {
            let node = &self.nodes[*element.unwrap()];
            let value = match node.kind {
                UiKey::Slider => Some(MenuValue::Float(node.slider)),
                UiKey::Field => Some(MenuValue::String(
                    node.field
                        .as_ref()
                        .unwrap()
                        .text()
                        .map_err(io::Error::other)?,
                )),
                UiKey::Check => Some(MenuValue::Bool(node.checked)),
                UiKey::Button | UiKey::ImageButton | UiKey::ButtonTable if node.checkable_style => {
                    Some(MenuValue::Bool(node.checked))
                }
                _ => None,
            };
            if let Some(value) = value {
                response.values.insert(id.clone(), value);
            }
        }
        Ok(response)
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
        if node
            .clip
            .is_some_and(|clip| !clip.contains(self.pointer[0], self.pointer[1]))
        {
            return None;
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
        for &child in self.nodes[index].children.iter().rev() {
            if let Some(pane) = self.pane_hit(child) {
                return Some(pane);
            }
        }
        (self.nodes[index].kind == UiKey::Pane && self.inside(index)).then_some(index)
    }
    fn slider_at_pointer(&mut self, index: usize) {
        let over = self.inside(index);
        let node = &mut self.nodes[index];
        let b = node.bounds;
        let s = self.scale;
        let min = node.properties.number(UiKey::Min).unwrap_or(0.0);
        let max = node.properties.number(UiKey::Max).unwrap_or(1.0);
        let step = node.properties.number(UiKey::Step).unwrap_or(0.1);
        let background = node.drawable_size("background");
        let knob = node.drawable_size(node.slider_knob(self.pressed == Some(index), over));
        let width = b.width - background.pad[0] * s - background.pad[1] * s;
        let knob_width = knob.min[0] * s;
        let position = self.pointer[0] - b.x - background.pad[0] * s - knob_width * 0.5;
        let fraction = position / (width - knob_width);
        node.slider = slider_value(min + (max - min) * fraction, min, max, step);
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.focused
            .map(|index| self.nodes[index].field.as_ref().unwrap().instance_id())
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        if let Some(index) = self.focused {
            self.nodes[index]
                .field
                .as_mut()
                .unwrap()
                .cancel_native_repeat(id);
        }
    }
    fn focus_field(&mut self, next: Option<usize>) {
        if let Some(index) = self.focused {
            self.nodes[index].field.as_mut().unwrap().set_focused(false);
        }
        self.focused = next;
        if let Some(index) = next {
            self.nodes[index].field.as_mut().unwrap().set_focused(true);
        }
    }
    fn traverse_fields(&mut self, current: usize, backwards: bool) -> bool {
        let fields: Vec<_> = self
            .attached_order()
            .into_iter()
            .filter_map(|id| {
                let field = self.nodes[id].field.as_ref()?;
                Some(TextFieldFocusTarget {
                    id,
                    position: [field.bounds.x, field.bounds.y],
                    disabled: field.disabled,
                    visible: true,
                    focus_traversal: field.focus_traversal,
                })
            })
            .collect();
        let bounds = self.nodes[current].bounds;
        if let Some(next) = next_focus(current, [bounds.x, bounds.y], &fields, backwards) {
            self.focus_field(Some(next));
            true
        } else {
            false
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        metrics: &impl TextMetrics,
        commands: &mut Vec<TextFieldCommand>,
    ) -> io::Result<Option<MenuResult>> {
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some(index) = self
                    .pressed
                    .filter(|&i| self.nodes[i].kind == UiKey::Slider)
                {
                    self.slider_at_pointer(index);
                }
                if let Some((index, axis, start, offset)) = self.scroll_drag {
                    let node = &mut self.nodes[index];
                    let travel = if axis == 0 {
                        node.bounds.width
                    } else {
                        node.bounds.height
                    };
                    node.scroll[axis] = (offset
                        + (if axis == 0 { x - start } else { start - y })
                            * node.content_size[axis]
                            / travel)
                        .clamp(0.0, (node.content_size[axis] - travel).max(0.0));
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(self.root);
                if let Some(pane) = self.pane_hit(self.root) {
                    let b = self.nodes[pane].bounds;
                    let s = self.scale;
                    let axis = if self.nodes[pane].content_size[1] > b.height
                        && self.pointer[0] > b.x + b.width - 12.0 * s
                    {
                        Some(1)
                    } else if self.nodes[pane].content_size[0] > b.width
                        && self.pointer[1] < b.y + 12.0 * s
                    {
                        Some(0)
                    } else {
                        None
                    };
                    if let Some(axis) = axis {
                        self.scroll_drag = Some((
                            pane,
                            axis,
                            self.pointer[axis],
                            self.nodes[pane].scroll[axis],
                        ));
                        self.pressed = None;
                    }
                }
                let focused = self
                    .pressed
                    .filter(|&index| self.nodes[index].kind == UiKey::Field);
                self.focus_field(focused);
                if let Some(index) = focused {
                    let [x, y] = self.pointer;
                    self.nodes[index]
                        .field
                        .as_mut()
                        .unwrap()
                        .input(&UiInput::PointerMoved { x, y }, metrics);
                }
                if let Some(index) = self
                    .pressed
                    .filter(|&index| self.nodes[index].kind == UiKey::Slider)
                {
                    self.slider_at_pointer(index);
                }
            }
            UiInput::PointerUp => {
                self.scroll_drag = None;
                let pressed = self.pressed.take();
                if let Some(index) = pressed.filter(|&id| self.nodes[id].kind == UiKey::Slider) {
                    self.slider_at_pointer(index);
                }
                if let Some(index) = self.hit(self.root).filter(|i| Some(*i) == pressed) {
                    if matches!(
                        self.nodes[index].kind,
                        UiKey::Button | UiKey::ImageButton | UiKey::ButtonTable | UiKey::Check
                    ) {
                        self.set_checked(index, !self.nodes[index].checked);
                        if self.nodes[index].kind != UiKey::Check {
                            if let Some(result) =
                                self.nodes[index].properties.string(UiKey::Clicked)
                            {
                                return self.result(index, result.into()).map(Some);
                            }
                        }
                    }
                }
            }
            UiInput::Scroll { amount } => {
                if let Some(index) = self.pane_hit(self.root) {
                    let node = &mut self.nodes[index];
                    node.scroll[1] = (node.scroll[1] + amount * 40.0 * self.scale)
                        .clamp(0.0, (node.content_size[1] - node.bounds.height).max(0.0));
                }
            }
            UiInput::KeyEnter
            | UiInput::KeyShiftEnter
            | UiInput::TextField(TextFieldInput::KeyDown {
                key: TextFieldKey::Enter,
                ..
            }) => {
                if let Some(index) = self.focused {
                    let node = &self.nodes[index];
                    if node.field.as_ref().unwrap().composition.is_none() {
                        if let Some(result) = node.properties.string(UiKey::Enter) {
                            return self.result(index, result.into()).map(Some);
                        }
                    }
                }
            }
            _ => {}
        }
        if let Some(index) = self.focused {
            let field = self.nodes[index].field.as_mut().unwrap();
            for command in field.input(&event, metrics).commands {
                match command {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { backwards } => {
                        if !self.traverse_fields(index, backwards) {
                            commands.push(TextFieldCommand::OnscreenKeyboard(false));
                        }
                    }
                    command => commands.push(command),
                }
            }
        }
        Ok(None)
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
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        self.draw_element(self.root, list, bundle, styles, metrics, 1.0);
    }
    fn draw_element(
        &mut self,
        index: usize,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        parent_alpha: f32,
    ) {
        let node = &self.nodes[index];
        let b = node.bounds;
        let s = self.scale;
        let style = styles.get(&node.style);
        let mut color = node.color;
        color.a *= parent_alpha;
        // Arc Group.drawChildren propagates only alpha. A Table's RGB tints its background.
        let child_color = Color {
            a: color.a,
            ..WHITE
        };
        let font = self.font(index, styles);
        let text = bundle.resolve(&node.text);
        if let Some(clip) = node.clip {
            list.push_clip(clip.rect());
        }
        list.color = color;
        if let Some(background) = &node.background {
            background.draw(list, b, s, "stretch");
        }
        match node.kind {
            UiKey::Label => {
                list.color = color;
                if let Some(font_color) = style.color("fontColor") {
                    list.color.mul_color(font_color);
                }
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
                if let Some(drawable) = button_drawable(
                    style,
                    node.disabled,
                    self.pressed == Some(index),
                    node.checked && node.checkable_style,
                    self.inside(index),
                ) {
                    drawable.draw_tinted(list, b, s, color, 1.0);
                }
                list.color = child_color;
                if node.kind == UiKey::Button {
                    let pad = node.margin().map(|value| value * s);
                    let icon_width = if node.image.is_some() { 32.0 * s } else { 0.0 };
                    let left = b.x + pad[0];
                    let width = b.width - pad[0] - pad[1] - icon_width;
                    if let Some(image) = &node.image {
                        list.color = child_color;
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
                    let mut font_color = child_color;
                    if let Some(style_color) = button_font_color(
                        style,
                        node.disabled,
                        self.pressed == Some(index),
                        node.checked,
                        self.inside(index),
                    ) {
                        font_color.mul_color(style_color);
                    }
                    list.color = font_color;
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
                        let image_area = align_bounds(
                            area,
                            [
                                image_size[0].min(area.width),
                                image_size[1].min(area.height),
                            ],
                            align::CENTER,
                        );
                        let pressed = self.pressed == Some(index);
                        let over = self.inside(index);
                        let tint = image_button_tint(
                            style,
                            node.disabled,
                            pressed,
                            node.checked,
                            over,
                        );
                        let mut image_color = child_color;
                        if let Some(tint) = tint {
                            image_color.mul_color(tint);
                        }
                        if let Some(drawable) = image_button_drawable(
                            style,
                            node.disabled,
                            pressed,
                            node.checked,
                            over,
                        ) {
                            drawable.draw_tinted(list, image_area, s, image_color, 1.0);
                        } else if !node.style_applied {
                            list.color = image_color;
                            image.draw(list, image_area, s, "fit");
                        }
                    }
                }
            }
            UiKey::Field => {
                self.nodes[index]
                    .field
                    .as_mut()
                    .unwrap()
                    .draw(list, metrics, color.a);
            }
            UiKey::Check => {
                let (image, checkbox) = checkbox_drawable(
                    style,
                    node.checked,
                    node.disabled,
                    self.inside(index),
                );
                let image_size = node.drawable_size(image).min.map(|value| value * s);
                let label_width = metrics.width(text, font, s);
                let left = b.x + (b.width - image_size[0] - 4.0 * s - label_width) / 2.0;
                checkbox.draw_tinted(
                    list,
                    Bounds::new(
                        left,
                        b.y + (b.height - image_size[1]) / 2.0,
                        image_size[0],
                        image_size[1],
                    ),
                    s,
                    child_color,
                    1.0,
                );
                let mut font_color = child_color;
                if let Some(style_color) = button_font_color(
                    style,
                    node.disabled,
                    self.pressed == Some(index),
                    node.checked,
                    self.inside(index),
                ) {
                    font_color.mul_color(style_color);
                }
                list.color = font_color;
                list.text(
                    text,
                    [left + image_size[0] + 4.0 * s, b.y + b.height / 2.0],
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
                // Arc draws the horizontal background across the whole element. Its
                // padding affects input, not the visual travel of the knob.
                style
                    .drawable("background")
                    .unwrap()
                    .draw(list, b, s, color.a);
                let knob = node.slider_knob(self.pressed == Some(index), self.inside(index));
                let [width, height] = node.drawable_size(knob).min.map(|size| size * s);
                let travel = b.width - width;
                let position = Mathf::max(0.0, Mathf::min(travel, travel * fraction));
                let round = |value: f32| (f64::from(value) + 0.5).floor() as i32 as f32;
                style.drawable(knob).unwrap().draw(
                    list,
                    Bounds::new(
                        round(b.x + position),
                        round(b.y + (b.height - height) / 2.0),
                        round(width),
                        round(height),
                    ),
                    s,
                    color.a,
                );
                list.color = child_color;
                list.text(
                    node.slider_label(bundle),
                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
            _ => {}
        }
        for child_index in 0..self.nodes[index].children.len() {
            let child = self.nodes[index].children[child_index];
            self.draw_element(child, list, bundle, styles, metrics, color.a);
        }
        let node = &self.nodes[index];
        if node.kind == UiKey::Pane {
            for axis in 0..2 {
                let visible = if axis == 0 { b.width } else { b.height };
                if node.content_size[axis] <= visible {
                    continue;
                }
                let key = if axis == 0 {
                    "hScrollKnob"
                } else {
                    "vScrollKnob"
                };
                if let Some(knob) = style.drawable(key) {
                    let length = visible * visible / node.content_size[axis];
                    let offset = node.scroll[axis] / node.content_size[axis] * visible;
                    let track = if axis == 0 {
                        Bounds::new(b.x + offset, b.y, length, 8.0 * s)
                    } else {
                        Bounds::new(
                            b.x + b.width - 8.0 * s,
                            b.y + b.height - length - offset,
                            8.0 * s,
                            length,
                        )
                    };
                    knob.draw(list, track, s, color.a);
                }
            }
        }
        if node.clip.is_some() {
            list.pop_clip();
        }
    }
}

fn checkbox_drawable(
    style: &crate::ui::styles::Style,
    checked: bool,
    disabled: bool,
    over: bool,
) -> (&'static str, &Drawable) {
    let candidates = [
        (disabled && checked, "checkboxOnDisabled"),
        (disabled, "checkboxOffDisabled"),
        (checked && over, "checkboxOnOver"),
        (checked, "checkboxOn"),
        (over && !disabled, "checkboxOver"),
        (true, "checkboxOff"),
    ];
    candidates
        .into_iter()
        .filter(|(enabled, _)| *enabled)
        .find_map(|(_, name)| style.drawable(name).map(|drawable| (name, drawable)))
        .unwrap()
}

fn button_drawable(
    style: &crate::ui::styles::Style,
    disabled: bool,
    pressed: bool,
    checked: bool,
    over: bool,
) -> Option<&Drawable> {
    style
        .drawable("disabled")
        .filter(|_| disabled)
        .or_else(|| style.drawable("down").filter(|_| pressed))
        .or_else(|| {
            checked.then(|| style.drawable("checked")).flatten().map(|checked| {
                if over {
                    style.drawable("checkedOver").unwrap_or(checked)
                } else {
                    checked
                }
            })
        })
        .or_else(|| style.drawable("over").filter(|_| over))
        .or_else(|| style.drawable("up"))
}

fn button_font_color(
    style: &crate::ui::styles::Style,
    disabled: bool,
    pressed: bool,
    checked: bool,
    over: bool,
) -> Option<Color> {
    style
        .color("disabledFontColor")
        .filter(|_| disabled)
        .or_else(|| style.color("downFontColor").filter(|_| pressed))
        .or_else(|| {
            checked
                .then(|| style.color("checkedFontColor"))
                .flatten()
                .map(|checked_color| {
                    if over {
                        style.color("checkedOverFontColor").unwrap_or(checked_color)
                    } else {
                        checked_color
                    }
                })
        })
        .or_else(|| style.color("overFontColor").filter(|_| over))
        .or_else(|| style.color("fontColor"))
}

fn image_button_drawable(
    style: &crate::ui::styles::Style,
    disabled: bool,
    pressed: bool,
    checked: bool,
    over: bool,
) -> Option<&Drawable> {
    style
        .drawable("imageDisabled")
        .filter(|_| disabled)
        .or_else(|| style.drawable("imageDown").filter(|_| pressed))
        .or_else(|| {
            checked
                .then(|| style.drawable("imageChecked"))
                .flatten()
                .map(|checked_image| {
                    if over {
                        style.drawable("imageCheckedOver").unwrap_or(checked_image)
                    } else {
                        checked_image
                    }
                })
        })
        .or_else(|| style.drawable("imageOver").filter(|_| over))
        .or_else(|| style.drawable("imageUp"))
}

fn image_button_tint(
    style: &crate::ui::styles::Style,
    disabled: bool,
    pressed: bool,
    checked: bool,
    over: bool,
) -> Option<Color> {
    [
        (disabled, "imageDisabledColor"),
        (pressed, "imageDownColor"),
        (checked, "imageCheckedColor"),
        (over, "imageOverColor"),
        (true, "imageUpColor"),
    ]
    .into_iter()
    .filter(|(enabled, _)| *enabled)
    .find_map(|(_, name)| style.color(name))
}

#[cfg(test)]
mod button_tests {
    use super::*;
    use crate::ui::element::rgba;

    fn style(drawables: &[&'static str]) -> crate::ui::styles::Style {
        crate::ui::styles::Style {
            kind: "CheckBoxStyle",
            properties: drawables
                .iter()
                .map(|&name| {
                    (
                        name,
                        crate::ui::styles::StyleValue::Drawable(Drawable::Atlas(name)),
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn disabled_checkbox_uses_off_disabled_when_on_disabled_is_missing() {
        let style = style(&["checkboxOff", "checkboxOn", "checkboxOffDisabled"]);
        let (image, _) = checkbox_drawable(&style, true, true, false);
        assert_eq!(image, "checkboxOffDisabled");
    }

    #[test]
    fn disabled_checkbox_falls_back_to_checked_hover_image() {
        let style = style(&["checkboxOff", "checkboxOn", "checkboxOnOver"]);
        let (image, _) = checkbox_drawable(&style, true, true, true);
        assert_eq!(image, "checkboxOnOver");
    }

    #[test]
    fn disabled_checkbox_does_not_use_unchecked_hover_image() {
        let style = style(&["checkboxOff", "checkboxOver"]);
        let (image, _) = checkbox_drawable(&style, false, true, true);
        assert_eq!(image, "checkboxOff");
    }

    #[test]
    fn checked_hover_prefers_checked_image_before_generic_hover_image() {
        let style = style(&["checkboxOff", "checkboxOn", "checkboxOver"]);
        let (image, _) = checkbox_drawable(&style, true, false, true);
        assert_eq!(image, "checkboxOn");
    }

    #[test]
    fn button_uses_checked_hover_when_disabled_background_is_missing() {
        let style = style(&["up", "checked", "checkedOver"]);
        let image = button_drawable(&style, true, false, true, true).unwrap();
        assert!(std::ptr::eq(image, style.drawable("checkedOver").unwrap()));
    }

    #[test]
    fn button_backgrounds_follow_disabled_pressed_checked_hover_order() {
        let style = style(&["up", "disabled", "down", "checked", "checkedOver", "over"]);
        let image = button_drawable(&style, true, true, true, true).unwrap();
        assert!(std::ptr::eq(image, style.drawable("disabled").unwrap()));
        let image = button_drawable(&style, false, true, true, true).unwrap();
        assert!(std::ptr::eq(image, style.drawable("down").unwrap()));
        let image = button_drawable(&style, false, false, true, true).unwrap();
        assert!(std::ptr::eq(image, style.drawable("checkedOver").unwrap()));
    }

    #[test]
    fn text_button_colors_fall_back_through_optional_states() {
        let style = crate::ui::styles::Style {
            kind: "TextButtonStyle",
            properties: BTreeMap::from([
                ("fontColor", crate::ui::styles::StyleValue::Color(rgba(0xffffffff))),
                ("downFontColor", crate::ui::styles::StyleValue::Color(rgba(0xff0000ff))),
                ("overFontColor", crate::ui::styles::StyleValue::Color(rgba(0x00ff00ff))),
                (
                    "checkedFontColor",
                    crate::ui::styles::StyleValue::Color(rgba(0x0000ffff)),
                ),
            ]),
        };
        assert_eq!(
            button_font_color(&style, true, true, true, true),
            Some(rgba(0xff0000ff))
        );
        assert_eq!(
            button_font_color(&style, false, false, true, true),
            Some(rgba(0x0000ffff))
        );
        assert_eq!(
            button_font_color(&style, false, false, false, true),
            Some(rgba(0x00ff00ff))
        );
    }

    #[test]
    fn image_button_state_matches_arc_image_priority() {
        let button_style = style(&[
            "imageDown",
            "imageChecked",
            "imageCheckedOver",
            "imageOver",
            "imageUp",
        ]);
        assert!(std::ptr::eq(
            image_button_drawable(&button_style, true, true, true, true).unwrap(),
            button_style.drawable("imageDown").unwrap()
        ));
        assert!(std::ptr::eq(
            image_button_drawable(&button_style, false, false, true, true).unwrap(),
            button_style.drawable("imageCheckedOver").unwrap()
        ));
        let checked_over_only = style(&["imageCheckedOver", "imageOver", "imageUp"]);
        assert!(std::ptr::eq(
            image_button_drawable(&checked_over_only, false, false, true, true).unwrap(),
            checked_over_only.drawable("imageOver").unwrap()
        ));
        let tint_style = crate::ui::styles::Style {
            kind: "ImageButtonStyle",
            properties: BTreeMap::from([
                ("imageDownColor", crate::ui::styles::StyleValue::Color(rgba(0xff0000ff))),
                ("imageOverColor", crate::ui::styles::StyleValue::Color(rgba(0x00ff00ff))),
                ("imageUpColor", crate::ui::styles::StyleValue::Color(rgba(0x0000ffff))),
            ]),
        };
        assert_eq!(
            image_button_tint(&tint_style, true, true, true, true),
            Some(rgba(0xff0000ff))
        );
        assert_eq!(
            image_button_tint(&tint_style, false, false, false, true),
            Some(rgba(0x00ff00ff))
        );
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
