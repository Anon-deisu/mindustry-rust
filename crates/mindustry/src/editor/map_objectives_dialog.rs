// Source: core/src/mindustry/editor/MapObjectivesDialog.java
use super::{
    map_objective_fields::{MapObjectiveFieldEditor, ObjectiveFieldCommand},
    map_objectives_canvas::{CanvasCommand, MapObjectivesCanvas},
};
use crate::{
    arc::scene::ui::{
        scroll_pane::{DrawableMetrics, ScrollPane},
        text_field::{TextFieldCommand, TextFieldInput, TextFieldKey},
    },
    content::{Blocks, ContentRegistry, Items, UnitTypes},
    ctype::ContentValue,
    world::BlockStore,
    game::{map_objectives::{MapObjective, MapObjectiveKind, MapObjectives, ObjectiveRef, ObjectiveMembership}, team},
    graphics::draw::{DrawList, FontKind, align},
    ui::{Bundle, Styles, UiInput, dialogs::{database_context::DatabaseContext, network_widgets::DialogFrame},
        element::{Bounds, TextMetrics, WHITE, rgba}, menu_builder::{MenuAssetSource, PaneGesture, pane_bounds}},
};
use std::{io, time::Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum MapObjectivesCommand {
    Closed,
    ReadMenuClipboard,
    Copy(String),
    CopyOne(String),
    PasteAll,
    PasteOne,
    EditLogic(String),
    Text(TextFieldCommand),
}
#[derive(Clone, Copy, PartialEq)]
enum Page { Canvas, Add, Menu, ConfirmClear }
#[derive(Clone, Copy, PartialEq)]
enum Hit { Back, Add, Menu, Copy, Paste, Clear, Confirm, Cancel, Type(usize), QueryCancel, QueryPlace }

pub(super) fn close_bounds(frame: &DialogFrame) -> Bounds {
    let width = 210.0 * frame.scale;
    Bounds::new((frame.width - width) / 2.0, 8.0 * frame.scale, width, 64.0 * frame.scale)
}

pub(super) fn draw_close(frame: &DialogFrame, list: &mut DrawList, bundle: &Bundle,
    styles: &Styles, metrics: &impl TextMetrics, assets: &impl MenuAssetSource, pressed: bool) {
    use crate::ui::fonts::{icon_code, icon_font};
    let bounds = close_bounds(frame);
    let over = bounds.contains(frame.pointer[0], frame.pointer[1]);
    let state = if pressed && over { "down" } else if over { "over" } else { "up" };
    let style = styles.get("defaultt");
    style.drawable(state).unwrap().draw(list, bounds, frame.scale, 1.0);
    let caption = bundle.resolve("@back");
    let code = icon_code("left").unwrap();
    let font = icon_font("left");
    let size = assets.glyph_min_size(code, font);
    let width = metrics.width(caption, FontKind::Default, frame.scale);
    let x = bounds.x + (bounds.width - size - width) / 2.0;
    let y = bounds.y + bounds.height / 2.0;
    list.color = style.color("fontColor").unwrap();
    list.glyph_drawable(code, font, [x, y - size / 2.0, size, size]);
    list.text(caption, [x + size, y], frame.scale, 0.0, align::LEFT, FontKind::Default);
}

// The add dialog owns the instances supplied by MapObjectives.allObjectiveTypes.
fn objective_types(registry: &ContentRegistry) -> Vec<MapObjective> {
    use MapObjectiveKind::*;
    let copper = || registry.item_builtin_reference(Items::COPPER);
    let router = || registry.block_builtin_reference(Blocks::ROUTER);
    [
        Research { content: ContentValue::Item(copper()) },
        Produce { content: ContentValue::Item(copper()) },
        Item { item: copper(), amount: 1 },
        CoreItem { item: copper(), amount: 2 },
        BuildCount { block: registry.block_builtin_reference(Blocks::CONVEYOR), count: 1 },
        UnitCount { unit: registry.unit_builtin_reference(UnitTypes::DAGGER), count: 1 },
        DestroyUnits { count: 1 },
        Timer { text: None, duration: 60.0 * 30.0, countup: 0.0 },
        DestroyBlock { x: 0, y: 0, team: team::CRUX, block: router() },
        DestroyBlocks { positions: Vec::new(), team: team::CRUX, block: router() },
        DestroyCore,
        CommandMode,
        Flag { flag: "flag".into(), text: None },
    ].into_iter().map(MapObjective::new).collect()
}

/// Shared ScrollPane listener for the two type providers and the field interpreters.
#[derive(Default)]
pub(super) struct ObjectivePane {
    bounds: Bounds,
    scroll: ScrollPane,
    gesture: Option<PaneGesture>,
}

impl ObjectivePane {
    pub(super) fn layout(&mut self, bounds: Bounds, content: [f32; 2]) {
        let previous = self.scroll.max;
        self.bounds = bounds;
        self.scroll.layout(bounds.width, bounds.height, content);
        if previous != self.scroll.max {
            for axis in 0..2 {
                self.scroll.set_scroll(axis, self.scroll.amount[axis]);
            }
            self.scroll.update_visual_scroll();
        }
        self.scroll.prepare_draw();
    }

    pub(super) fn act(&mut self, delta_seconds: f32) {
        self.scroll.act(delta_seconds);
        self.scroll.prepare_draw();
    }

    pub(super) fn clip(&self) -> Bounds {
        pane_bounds(self.bounds, self.scroll.widget_area)
    }

    pub(super) fn widget(&self) -> Bounds {
        let [x, y] = self.scroll.widget_position();
        let [width, height] = self.scroll.widget_size;
        Bounds::new(self.bounds.x + x, self.bounds.y + y, width, height)
    }

    pub(super) fn input(&mut self, event: &UiInput, pointer: [f32; 2], text_field: bool) -> bool {
        let [x, y] = pointer;
        let inside = self.bounds.contains(x, y);
        match event {
            UiInput::Scroll { amount } if inside => self.scroll.wheel(0.0, *amount),
            UiInput::PointerDown if inside => {
                if self.scroll.pointer_down(x - self.bounds.x, y - self.bounds.y, 0, true) {
                    return true;
                }
                // ScrollPane disables flick gestures while the touched field selects text.
                if !text_field {
                    self.scroll.gesture_touch_down();
                    self.gesture = Some(PaneGesture::new(0, pointer, 0, Instant::now()));
                }
                false
            }
            UiInput::PointerMoved { .. } => {
                if self.scroll.pointer_dragged(x - self.bounds.x, y - self.bounds.y, 0) {
                    return true;
                }
                if let Some(gesture) = &mut self.gesture {
                    if let Some([dx, dy]) = gesture.dragged(
                        pointer, 0, Instant::now(), self.scroll.half_tap_square_size,
                    ) {
                        self.scroll.panning = true;
                        return self.scroll.pan(dx, dy);
                    }
                }
                false
            }
            UiInput::PointerUp => {
                if self.scroll.pointer_up(0) {
                    return true;
                }
                self.gesture.take().is_some_and(|mut gesture| {
                    gesture.up(pointer, 0, Instant::now(), &mut self.scroll)
                })
            }
            _ => false,
        }
    }

    pub(super) fn type_style(&mut self, assets: &impl MenuAssetSource, scale: f32) {
        let metric = |name| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * scale,
                min_height: region.height * scale,
                ..Default::default()
            }
        };
        self.scroll.style.v_scroll = Some(metric("scroll"));
        self.scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
    }

    pub(super) fn layout_types(&mut self, frame: &DialogFrame, count: usize) {
        let s = frame.scale;
        let content = count.div_ceil(3) as f32 * 56.0 * s;
        let width = (599.0 * s).min((frame.width - 40.0 * s).max(0.0));
        let height = content.min((frame.height - 150.0 * s).max(0.0));
        self.scroll.disable[0] = true;
        self.layout(Bounds::new((frame.width - width) / 2.0,
            80.0 * s + (frame.height - 150.0 * s - height) / 2.0, width, height), [width, content]);
    }

    pub(super) fn type_bounds(&self, index: usize, scale: f32) -> Bounds {
        let table = self.widget();
        let width = (table.width - 14.0 * scale) / 3.0;
        Bounds::new(table.x + (index % 3) as f32 * width,
            table.y + table.height - (index / 3 + 1) as f32 * 56.0 * scale, width, 56.0 * scale)
    }

    pub(super) fn draw_types(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles,
        frame: &DialogFrame, prefix: &str, names: impl Iterator<Item = &'static str>, pressed: Option<usize>) {
        let s = frame.scale;
        let [x, y] = frame.pointer;
        let clip = self.clip();
        list.color = WHITE;
        list.push_clip(clip.rect());
        list.nine_patch("button", self.widget().rect(), s);
        let style = styles.get("flatt");
        for (index, name) in names.enumerate() {
            let bounds = self.type_bounds(index, s);
            let over = clip.contains(x, y) && bounds.contains(x, y);
            let state = if over && pressed == Some(index) { "down" } else if over { "over" } else { "up" };
            style.drawable(state).unwrap().draw(list, bounds, s, 1.0);
            let key = format!("{prefix}.{}.name", name.to_lowercase());
            list.color = style.color("fontColor").unwrap();
            list.text(bundle.get(&key).unwrap_or(name),
                [bounds.x + 5.0 * s, bounds.y + bounds.height / 2.0], s, 0.0,
                align::LEFT, FontKind::Default);
        }
        list.pop_clip();
        if self.scroll.scroll[1] {
            for (key, rect) in [("vScroll", self.scroll.v_scroll_bounds), ("vScrollKnob", self.scroll.v_knob_bounds)] {
                styles.get("defaultPane").drawable(key).unwrap().draw(
                    list, pane_bounds(self.bounds, rect), s, self.scroll.draw_alpha(),
                );
            }
        }
    }
}

pub struct MapObjectivesDialog {
    pub shown: bool,
    pub canvas: MapObjectivesCanvas,
    pub fields: MapObjectiveFieldEditor,
    frame: DialogFrame,
    page: Page,
    pressed: Option<Hit>,
    field_target: Option<ObjectiveRef>,
    logic_target: Option<ObjectiveRef>,
    commit_target: Option<ObjectiveMembership>,
    clipboard_available: bool,
    mobile: bool,
    add: ObjectivePane,
    types: Vec<MapObjective>,
}
impl Default for MapObjectivesDialog {
    fn default() -> Self {
        Self { shown: false, canvas: MapObjectivesCanvas::default(), fields: MapObjectiveFieldEditor::default(),
            frame: DialogFrame::default(), page: Page::Canvas, pressed: None,
            field_target: None, logic_target: None, commit_target: None, clipboard_available: false, mobile: false,
            add: ObjectivePane::default(), types: Vec::new() }
    }
}
impl MapObjectivesDialog {
    pub fn resize(&mut self, width:f32, height:f32, scale:f32) {
        self.frame.resize(width,height,scale);
        if self.page == Page::Add { self.add.layout_types(&self.frame, self.types.len()); }
        self.canvas.resize(width,height,scale);
        self.fields.resize(width,height,scale);
    }
    pub fn update(&mut self, delta_seconds: f32) {
        if self.page == Page::Add { self.add.act(delta_seconds); }
        if self.fields.shown { self.fields.update(delta_seconds); }
    }
    pub fn set_mobile(&mut self, mobile:bool) {
        self.mobile=mobile;
        self.canvas.set_mobile(mobile);
        self.fields.set_mobile(mobile);
    }
    pub fn sync_pointer(&mut self, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
        self.canvas.sync_pointer(pointer);
        if self.fields.shown {
            self.fields.sync_pointer(pointer);
        }
    }
    pub fn show(&mut self, objectives:&MapObjectives) {
        // Seq.set copies membership, never the MapObjective bodies.
        self.canvas.rebuild(objectives.all().to_vec());
        self.commit_target=Some(objectives.membership());
        self.field_target=None; self.logic_target=None; self.fields.hide();
        self.page=Page::Canvas; self.pressed=None; self.shown=true;
    }
    pub fn set_clipboard_available(&mut self, text:Option<&str>) {
        self.clipboard_available=text.is_some_and(|text| text.starts_with('['));
    }
    pub fn commit_hidden(&mut self) {
        self.canvas.cancel_gesture();
        self.commit_target.take().unwrap().set_all(self.canvas.objectives.clone());
        self.field_target=None; self.logic_target=None; self.fields.hide();
    }
    pub fn focused_text_field_id(&self)->Option<u64> {
        if self.shown && self.fields.shown { self.fields.focused_text_field_id() } else { None }
    }
    pub fn cancel_native_repeat(&mut self,id:u64) { self.fields.cancel_native_repeat(id); }
    pub fn editing_logic(&self)->bool { self.logic_target.is_some() }
    pub fn accepts_shortcuts(&self)->bool { self.shown && !self.fields.shown && self.page==Page::Canvas }
    pub fn finish_logic(&mut self, code:Option<String>) {
        let target=self.logic_target.take().unwrap();
        let mut objective = target.borrow_mut();
        // The logic canvas loads null as empty, but its result differs from a null original.
        if let Some(code) = code {
            self.fields.accept_logic(&mut objective, code);
        } else if objective.completion_logic_code.is_none() {
            self.fields.accept_logic(&mut objective, String::new());
        }
    }
    pub fn receive_clipboard_all(&mut self,text:&str,registry:&ContentRegistry, read: &crate::io::json_io::JsonReadContext<'_>)->io::Result<()> {
        let value=crate::io::json_reader::parse(text).map_err(io::Error::other)?;
        let objectives=MapObjectives::from_json(&value,registry,read).map_err(io::Error::other)?;
        self.canvas.rebuild(objectives.into_all());
        Ok(())
    }
    pub fn receive_clipboard_one(&mut self,text:&str,registry:&ContentRegistry, read: &crate::io::json_io::JsonReadContext<'_>)->io::Result<()> {
        let value=crate::io::json_reader::parse(text).map_err(io::Error::other)?;
        if let Some(objective)=MapObjective::from_clipboard_json(&value,registry,read).map_err(io::Error::other)? {
            self.canvas.paste_at_pointer(ObjectiveRef::new(objective));
        }
        Ok(())
    }
    fn menu_bounds(&self) -> Bounds { self.frame.center(312.0, 354.0) }
    fn menu_buttons(&self) -> Vec<(Hit, Bounds, &'static str, bool)> {
        let s=self.frame.scale; let panel=self.menu_bounds();
        let mut buttons=Vec::new();
        for (i,(hit,text,enabled)) in [(Hit::Copy,"@copy.clipboard",!self.canvas.objectives.is_empty()),
            (Hit::Paste,"@load.clipboard",self.clipboard_available),(Hit::Clear,"@clear",true)].into_iter().enumerate() {
            buttons.push((hit,Bounds::new(panel.x+(panel.width-280.0*s)/2.0,
                panel.y+panel.height-60.0*s-(i+1) as f32*68.0*s,280.0*s,64.0*s),text,enabled));
        }
        buttons.push((Hit::Cancel,Bounds::new(panel.x+(panel.width-210.0*s)/2.0,panel.y+8.0*s,210.0*s,64.0*s),"@back",true));
        buttons
    }
    fn confirmation_bounds(&self)->Bounds { self.frame.center(if self.mobile { 424.0 } else { 524.0 },210.0) }
    fn buttons(&self)->Vec<(Hit,Bounds,&'static str,bool)> {
        let s=self.frame.scale; let mut buttons=Vec::new();
        match self.page {
            Page::Canvas=>{
                let mut entries=vec![(Hit::Back,"@back"),(Hit::Add,"@add"),(Hit::Menu,"@edit.menu")];
                if self.mobile && self.canvas.is_querying() { entries.extend([(Hit::QueryCancel,"@cancel"),(Hit::QueryPlace,"@ok")]); }
                // The invisible mobile query buttons retain their two Table cells.
                let columns = if self.mobile { 5.0 } else { 3.0 };
                let cell = (164.0*s).min(self.frame.width / columns);
                let left = (self.frame.width - columns * cell) / 2.0;
                for (i,(hit,text)) in entries.into_iter().enumerate() {
                    buttons.push((hit,Bounds::new(left+i as f32*cell+2.0*s,5.0*s,cell-4.0*s,64.0*s),text,true));
                }
            }
            Page::Add=>buttons.push((Hit::Cancel, close_bounds(&self.frame),"@back",true)),
            Page::Menu=>return self.menu_buttons(),
            Page::ConfirmClear=>{
                let panel=self.confirmation_bounds();
                let left=(self.frame.width-408.0*s)/2.0;
                buttons.push((Hit::Cancel,Bounds::new(left+2.0*s,panel.y+10.0*s,200.0*s,54.0*s),"@cancel",true));
                buttons.push((Hit::Confirm,Bounds::new(left+206.0*s,panel.y+10.0*s,200.0*s,54.0*s),"@ok",true));
            }
        }
        buttons
    }
    fn draw_panel(&self,list:&mut DrawList,bundle:&Bundle,styles:&Styles,bounds:Bounds,title:&str) {
        styles.get("defaultDialog").drawable("stageBackground").unwrap().draw(list,
            Bounds::new(0.0,0.0,self.frame.width,self.frame.height),self.frame.scale,1.0);
        styles.get("defaultDialog").drawable("background").unwrap().draw(list,bounds,self.frame.scale,1.0);
        let s=self.frame.scale;
        list.color=styles.get("defaultDialog").color("titleFontColor").unwrap();
        list.text(bundle.resolve(title),[bounds.x+bounds.width/2.0,bounds.y+bounds.height-28.0*s],s,0.0,align::CENTER,FontKind::Default);
        list.rect(bounds.x+4.0*s,bounds.y+bounds.height-49.0*s,bounds.width-8.0*s,3.0*s);
    }
    fn draw_button(&self,list:&mut DrawList,bundle:&Bundle,styles:&Styles,metrics:&impl TextMetrics,
        assets:&impl MenuAssetSource,hit:Hit,bounds:Bounds,text:&str,enabled:bool,active:bool) {
        use crate::ui::fonts::{icon_code,icon_font};
        let style_name=match hit { Hit::Copy|Hit::Paste|Hit::Clear=>"cleart", _=>"defaultt" };
        let style=styles.get(style_name);
        // TextButton only substitutes disabledDrawable when the style defines it.
        let state=if !enabled && style.drawable("disabled").is_some() { "disabled" }
            else if active && self.pressed==Some(hit) { "down" }
            else if active && bounds.contains(self.frame.pointer[0],self.frame.pointer[1]) { "over" } else { "up" };
        style.drawable(state).unwrap().draw(list,bounds,self.frame.scale,1.0);
        list.color=style.color(if enabled {"fontColor"} else {"disabledFontColor"}).unwrap();
        let caption=bundle.resolve(text);
        let s=self.frame.scale;
        let icon=match hit { Hit::Back=>"left",Hit::Add=>"add",Hit::Menu=>"edit",Hit::Copy=>"copy",
            Hit::Paste=>"download",Hit::Clear=>"none",Hit::Confirm|Hit::QueryPlace=>"ok",
            Hit::QueryCancel=>"cancel",Hit::Cancel if self.page==Page::ConfirmClear && active=>"cancel",
            Hit::Cancel=>"left",Hit::Type(_)=>unreachable!() };
        let code=icon_code(icon).unwrap();let font=icon_font(icon);
        let icon_size=assets.glyph_min_size(code,font);
        let margin=if style_name=="cleart" {12.0*s} else {0.0};
        let label_width=metrics.width(caption,FontKind::Default,s);
        let group_width=icon_size+label_width;
        let x=bounds.x+margin+(bounds.width-margin-group_width)/2.0;
        list.glyph_drawable(code,font,[x,bounds.y+(bounds.height-icon_size)/2.0,icon_size,icon_size]);
        list.text(caption,[x+icon_size,bounds.y+bounds.height/2.0],s,0.0,align::LEFT,FontKind::Default);
    }
    fn draw_menu_panel(&self,list:&mut DrawList,bundle:&Bundle,styles:&Styles,metrics:&impl TextMetrics,
        assets:&impl MenuAssetSource,active:bool) {
        let panel=self.menu_bounds();self.draw_panel(list,bundle,styles,panel,"@edit.menu");
        let s=self.frame.scale;
        list.color=WHITE;list.nine_patch("button",[panel.x+(panel.width-284.0*s)/2.0,panel.y+88.0*s,284.0*s,204.0*s],s);
        for (hit,bounds,text,enabled) in self.menu_buttons() {
            self.draw_button(list,bundle,styles,metrics,assets,hit,bounds,text,enabled,active);
        }
    }
    pub fn draw(&mut self,list:&mut DrawList,bundle:&Bundle,styles:&Styles,metrics:&impl TextMetrics,
        assets:&impl MenuAssetSource,context:&DatabaseContext<'_>,delta:f32,time:f32) {
        if !self.shown { return; }
        list.color=rgba(0x00000080);list.rect(0.0,0.0,self.frame.width,self.frame.height);
        let [x, y] = self.frame.pointer;
        let covered = self.fields.shown || self.page != Page::Canvas ||
            self.buttons().iter().any(|(_, bounds, _, _)| bounds.contains(x, y));
        self.canvas.set_pointer_covered(covered);
        self.canvas.draw(list,bundle,styles,metrics,delta,time);
        let s=self.frame.scale;
        list.color=styles.get("defaultDialog").color("titleFontColor").unwrap();
        list.text(bundle.resolve("@editor.objectives"),[self.frame.width/2.0,self.frame.height-30.0*s],
            s,0.0,align::CENTER,FontKind::Default);
        list.rect(7.0*s,self.frame.height-54.0*s,self.frame.width-14.0*s,3.0*s);
        match self.page {
            Page::Canvas=>for (hit,bounds,text,enabled) in self.buttons() {
                self.draw_button(list,bundle,styles,metrics,assets,hit,bounds,text,enabled,true);
            },
            Page::Add=>{
                self.add.type_style(assets, s);
                self.add.layout_types(&self.frame, self.types.len());
                self.draw_panel(list,bundle,styles,Bounds::new(0.0,0.0,self.frame.width,self.frame.height),"@add");
                let pressed = match self.pressed { Some(Hit::Type(i)) => Some(i), _ => None };
                self.add.draw_types(list, bundle, styles, &self.frame, "objective",
                    self.types.iter().map(|objective| objective.kind.type_name()), pressed);
                draw_close(&self.frame, list, bundle, styles, metrics, assets, self.pressed == Some(Hit::Cancel));
            }
            Page::Menu=>self.draw_menu_panel(list,bundle,styles,metrics,assets,true),
            Page::ConfirmClear=>{
                self.draw_menu_panel(list,bundle,styles,metrics,assets,false);
                let panel=self.confirmation_bounds();self.draw_panel(list,bundle,styles,panel,"@confirm");
                list.color=WHITE;
                list.text_wrapped(bundle.resolve("@settings.clear.confirm"),
                    [panel.x+panel.width/2.0,panel.y+panel.height/2.0],(panel.width-16.0*s).max(0.0),s,align::CENTER,FontKind::Default);
                for (hit,bounds,text,enabled) in self.buttons() {
                    self.draw_button(list,bundle,styles,metrics,assets,hit,bounds,text,enabled,true);
                }
            }
        }
        if self.fields.shown {
            let target=self.field_target.as_ref().unwrap();
            self.fields.draw(list,&target.borrow(),bundle,styles,metrics,assets,context);
        }
        list.reset();
    }
    pub fn input(&mut self,event:UiInput,bundle:&Bundle,metrics:&impl TextMetrics,context:&DatabaseContext<'_>, _textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>)
        ->io::Result<Vec<MapObjectivesCommand>> {
        if let UiInput::PointerMoved { x, y } = event {
            // Arc samples Core.input.mouse() even when a child dialog owns
            // input. Keep the position, but do not drag the canvas underneath.
            if self.fields.shown || self.page != Page::Canvas {
                self.sync_pointer([x, y]);
            } else {
                self.frame.pointer = [x, y];
            }
        }
        if self.fields.shown {
            let target=self.field_target.as_ref().unwrap().clone();
            let commands=self.fields.input(event,&mut target.borrow_mut(),bundle,metrics,context);
            if !self.fields.shown { self.field_target = None; }
            let mut out=Vec::new();
            for command in commands {
                out.push(match command {
                    ObjectiveFieldCommand::Text(command)=>MapObjectivesCommand::Text(command),
                    ObjectiveFieldCommand::EditLogic(code)=>{
                        self.logic_target=Some(target.clone());MapObjectivesCommand::EditLogic(code)
                    }
                });
            }
            return Ok(out);
        }
        if self.page == Page::Add && self.add.input(&event, self.frame.pointer, false) {
            self.pressed = None;
            return Ok(Vec::new());
        }
        if let UiInput::TextField(TextFieldInput::KeyDown{key,modifiers})=&event {
            if self.page==Page::Canvas && (modifiers.control||modifiers.command) {
                match key {
                    TextFieldKey::C=>{
                        if let Some(index)=self.canvas.copy_target() {
                            let json=self.canvas.objectives[index].borrow().to_clipboard_json(context.registry, &context.logic.world.blocks, &|reference| context.logic.world.resolve_building_ref(&context.logic.units, reference, None).tile).map_err(io::Error::other)?;
                            return Ok(vec![MapObjectivesCommand::CopyOne(json.to_string())]);
                        }
                        return Ok(Vec::new());
                    }
                    TextFieldKey::V=>return Ok(vec![MapObjectivesCommand::PasteOne]),
                    _=>{}
                }
            }
        }
        if event==UiInput::KeyEscape {
            self.pressed=None;
            if self.page!=Page::Canvas {
                self.types.clear();
                self.page=if self.page==Page::ConfirmClear {Page::Menu}else{Page::Canvas};
                return Ok(Vec::new());
            }
            self.shown=false;return Ok(vec![MapObjectivesCommand::Closed]);
        }
        let activate = |dialog: &mut Self, hit| {
            dialog.activate(hit, context.registry, &context.logic.world.blocks, &|reference| {
                context.logic.world.resolve_building_ref(&context.logic.units, reference, None).tile
            })
        };
        if event==UiInput::KeyEnter && self.page==Page::ConfirmClear {
            return activate(self, Hit::Confirm);
        }
        let [x, y] = self.frame.pointer;
        let hit = if self.page == Page::Add && self.add.clip().contains(x, y) {
            (0..self.types.len()).find(|&i| self.add.type_bounds(i, self.frame.scale).contains(x, y)).map(Hit::Type)
        } else {
            self.buttons().into_iter().find(|(_,r,_,enabled)| *enabled && r.contains(x,y)).map(|(hit,_,_,_)|hit)
        };
        match event {
            UiInput::PointerDown if hit.is_some()=>{ self.pressed=hit;return Ok(Vec::new()); }
            UiInput::PointerRightDown | UiInput::PointerMiddleDown if hit.is_some() => {
                return Ok(Vec::new());
            }
            UiInput::PointerUp if self.pressed.is_some()=>{
                let pressed=self.pressed.take();
                if hit==pressed { return activate(self, hit.unwrap()); }
                return Ok(Vec::new());
            }
            _=>{}
        }
        if self.page==Page::Canvas {
            self.canvas.layout(bundle,metrics);
            // Mover still receives its release over the footer, but Arc's
            // ClickListener checks Scene.hit before firing pencil or trash.
            if let Some(command)=self.canvas.input(event).filter(|_| hit.is_none()) {
                match command {
                    CanvasCommand::Edit(target)=>{
                        self.fields.show(&target.borrow(),metrics);
                        self.fields.sync_pointer(self.frame.pointer);
                        self.field_target=Some(target);
                    }
                    CanvasCommand::Delete(index)=>self.canvas.delete(index),
                }
            }
        }
        Ok(Vec::new())
    }
    fn activate(&mut self,hit:Hit,registry:&ContentRegistry,blocks:&BlockStore, position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition)->io::Result<Vec<MapObjectivesCommand>> {
        Ok(match hit {
            Hit::Back=>{self.shown=false;vec![MapObjectivesCommand::Closed]}
            Hit::Add=>{
                self.types = objective_types(registry);
                self.add = ObjectivePane::default();
                self.add.layout_types(&self.frame, self.types.len());
                self.page = Page::Add;
                Vec::new()
            }
            Hit::Menu=>{
                // The source captures Paste's disabled state when building the menu.
                self.page=Page::Menu;
                vec![MapObjectivesCommand::ReadMenuClipboard]
            }
            Hit::Copy=>{
                let json=MapObjectives::from_refs(self.canvas.objectives.clone()).to_json(registry, blocks, position).map_err(io::Error::other)?;
                self.page=Page::Canvas;vec![MapObjectivesCommand::Copy(json.to_string())]
            }
            Hit::Paste=>{self.page=Page::Canvas;vec![MapObjectivesCommand::PasteAll]}
            Hit::Clear=>{self.page=Page::ConfirmClear;Vec::new()}
            Hit::Cancel=>{
                self.types.clear();
                self.page=if self.page==Page::ConfirmClear {Page::Menu}else{Page::Canvas};
                Vec::new()
            }
            Hit::Confirm=>{self.canvas.rebuild(Vec::new());self.page=Page::Canvas;Vec::new()}
            Hit::Type(index)=>{
                self.canvas.query(ObjectiveRef::new(self.types.remove(index)));
                self.types.clear();
                self.page = Page::Canvas;
                Vec::new()
            }
            Hit::QueryCancel=>{self.canvas.stop_query();Vec::new()}
            Hit::QueryPlace=>{self.canvas.place_query();Vec::new()}
        })
    }
}
