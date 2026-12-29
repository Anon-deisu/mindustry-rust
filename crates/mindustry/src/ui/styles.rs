// Source: core/src/mindustry/ui/Styles.java
use super::{
    element::{Bounds, WHITE, rgba},
    fonts::{Cursor, icon_code, icon_font},
};
use crate::{
    arc::graphics::Color,
    graphics::draw::{DrawList, FontKind},
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum Drawable {
    Atlas(&'static str),
    Tinted(&'static str, Color),
    /// A nine-patch whose layout insets and minimum sizes have been cleared.
    FlatDown,
    Icon(&'static str),
    Glyph(char, FontKind),
    Region(crate::graphics::draw::TextureRegion),
    /// The immediate scene lays out the background at the actor's bounds.
    Actor(Cursor, Box<Drawable>),
}

impl Drawable {
    /// Both UnitCommand and UnitStance use Icon.icons.get(name, Icon.cancel).
    pub fn command_icon(name: &str) -> Self {
        match icon_code(name) {
            Some(code) => Self::Glyph(code, icon_font(name)),
            None => Self::Icon("cancel"),
        }
    }

    pub fn draw(&self, list: &mut DrawList, bounds: Bounds, scale: f32, parent_alpha: f32) {
        self.draw_tinted(list, bounds, scale, WHITE, parent_alpha);
    }

    pub fn draw_tinted(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        scale: f32,
        tint: Color,
        parent_alpha: f32,
    ) {
        let mut color = tint;
        color.a *= parent_alpha;
        match self {
            Self::Actor(cursor, drawable) => {
                list.cursor_hit(bounds.rect(), *cursor);
                drawable.draw_tinted(list, bounds, scale, tint, parent_alpha);
            }
            Self::Glyph(code, font) => {
                list.color = color;
                list.glyph_drawable(*code, *font, bounds.rect());
            }
            Self::Region(region) => {
                list.color = color;
                list.sprite(
                    &region.name,
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0,
                    bounds.width,
                    bounds.height,
                    0.0,
                );
            }
            Self::Atlas(name) => {
                list.color = color;
                list.nine_patch(*name, bounds.rect(), scale);
            }
            Self::Tinted(name, base) => {
                let mut color = *base;
                color.mul_color(tint);
                color.a *= parent_alpha;
                list.color = color;
                if *name == "whiteui" {
                    list.rect(bounds.x, bounds.y, bounds.width, bounds.height);
                } else {
                    list.nine_patch(*name, bounds.rect(), scale);
                }
            }
            Self::FlatDown => {
                list.color = color;
                list.nine_patch("flat-down-base", bounds.rect(), scale);
            }
            Self::Icon(name) => {
                list.color = color;
                let code = icon_code(name).expect("Styles references a registered Icon glyph");
                list.glyph_drawable(code, icon_font(name), bounds.rect());
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum StyleValue {
    Drawable(Drawable),
    Color(Color),
    Font(FontKind),
}

#[derive(Clone, Debug)]
pub struct Style {
    pub kind: &'static str,
    pub properties: BTreeMap<&'static str, StyleValue>,
}

impl Style {
    pub fn drawable(&self, property: &str) -> Option<&Drawable> {
        match self.properties.get(property) {
            Some(StyleValue::Drawable(value)) => Some(value),
            _ => None,
        }
    }
    pub fn color(&self, property: &str) -> Option<Color> {
        match self.properties.get(property) {
            Some(StyleValue::Color(value)) => Some(*value),
            _ => None,
        }
    }
    pub fn font(&self, property: &str) -> Option<FontKind> {
        match self.properties.get(property) {
            Some(StyleValue::Font(value)) => Some(*value),
            _ => None,
        }
    }
}

pub struct Styles {
    pub drawables: BTreeMap<&'static str, Drawable>,
    pub styles: BTreeMap<&'static str, Style>,
}

impl Default for Styles {
    fn default() -> Self {
        Self::load()
    }
}

impl Styles {
    pub fn get(&self, name: &str) -> &Style {
        &self.styles[name]
    }

    pub fn load() -> Self {
        let drawables = BTreeMap::from([
            ("black", Drawable::Tinted("whiteui", rgba(0x000000ff))),
            (
                "black9",
                Drawable::Tinted(
                    "whiteui",
                    Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.9,
                    },
                ),
            ),
            (
                "black8",
                Drawable::Tinted(
                    "whiteui",
                    Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.8,
                    },
                ),
            ),
            (
                "black6",
                Drawable::Tinted(
                    "whiteui",
                    Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.6,
                    },
                ),
            ),
            (
                "black5",
                Drawable::Tinted(
                    "whiteui",
                    Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.5,
                    },
                ),
            ),
            (
                "black3",
                Drawable::Tinted(
                    "whiteui",
                    Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.3,
                    },
                ),
            ),
            ("none", Drawable::Tinted("whiteui", rgba(0x00000000))),
            (
                "grayPanel",
                Drawable::Tinted(
                    "whiteui",
                    Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.1,
                        a: 1.0,
                    },
                ),
            ),
            (
                "grayPanelDark",
                Drawable::Tinted(
                    "whiteui",
                    Color {
                        r: 0.05,
                        g: 0.05,
                        b: 0.05,
                        a: 1.0,
                    },
                ),
            ),
            ("flatDown", Drawable::FlatDown),
            ("flatOver", Drawable::Tinted("whiteui", rgba(0x454545ff))),
            (
                "accentDrawable",
                Drawable::Tinted("whiteui", rgba(0xffd37fff)),
            ),
        ]);
        let mut styles = BTreeMap::new();
        Self::load_entries(&drawables, &mut styles);
        // Arc's Button and Slider install listeners on the actor, not its
        // label or glyph. A modal backdrop covers all older actors.
        for style in styles.values_mut() {
            for (&property, value) in &mut style.properties {
                let StyleValue::Drawable(drawable) = value else { continue };
                let cursor = match (style.kind, property) {
                    ("DialogStyle", "stageBackground") => Cursor::Arrow,
                    ("TextFieldStyle", "background" | "focusedBackground" | "invalidBackground" | "disabledBackground") => Cursor::Ibeam,
                    ("ButtonStyle" | "TextButtonStyle" | "ImageButtonStyle", "up" | "over" | "down" | "checked" | "checkedOver")
                    | ("SliderStyle", "background" | "knob" | "knobOver" | "knobDown")
                    | ("CheckBoxStyle", "checkboxOn" | "checkboxOff" | "checkboxOnOver" | "checkboxOver") => Cursor::Hand,
                    ("ButtonStyle" | "TextButtonStyle" | "ImageButtonStyle", "disabled")
                    | ("CheckBoxStyle", "checkboxOnDisabled" | "checkboxOffDisabled") => Cursor::Arrow,
                    _ => continue,
                };
                *drawable = Drawable::Actor(cursor, Box::new(drawable.clone()));
            }
        }
        Self { drawables, styles }
    }
}

#[cfg(test)]
mod drawable_tests {
    use super::*;

    #[test]
    fn drawable_tint_is_saved_into_draw_command_color() {
        let mut list = DrawList::new();
        Drawable::Atlas("button").draw_tinted(
            &mut list,
            Bounds::new(0.0, 0.0, 20.0, 20.0),
            1.0,
            rgba(0x80ff40ff),
            0.5,
        );
        let color = list.commands[0].color;
        assert_eq!((color.r, color.g, color.b), (128.0 / 255.0, 1.0, 64.0 / 255.0));
        assert_eq!(color.a, 0.5);
    }
}

impl Styles {
    fn load_entries(
        drawables: &BTreeMap<&'static str, Drawable>,
        styles: &mut BTreeMap<&'static str, Style>,
    ) {
        styles.insert(
            "defaultb",
            Style {
                kind: "ButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(Drawable::Atlas("button-down"))),
                    ("up", StyleValue::Drawable(Drawable::Atlas("button"))),
                    ("over", StyleValue::Drawable(Drawable::Atlas("button-over"))),
                    (
                        "disabled",
                        StyleValue::Drawable(Drawable::Atlas("button-disabled")),
                    ),
                ]),
            },
        );
        styles.insert(
            "underlineb",
            Style {
                kind: "ButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(Drawable::Atlas("sideline"))),
                    (
                        "over",
                        StyleValue::Drawable(Drawable::Atlas("sideline-over")),
                    ),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatOver"].clone()),
                    ),
                ]),
            },
        );
        styles.insert(
            "defaultt",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("over", StyleValue::Drawable(Drawable::Atlas("button-over"))),
                    (
                        "disabled",
                        StyleValue::Drawable(Drawable::Atlas("button-disabled")),
                    ),
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    ("down", StyleValue::Drawable(Drawable::Atlas("button-down"))),
                    ("up", StyleValue::Drawable(Drawable::Atlas("button"))),
                ]),
            },
        );
        styles.insert(
            "nonet",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Outline)),
                    ("fontColor", StyleValue::Color(rgba(0xbfbfbfff))),
                    ("overFontColor", StyleValue::Color(rgba(0xffd37fff))),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    ("up", StyleValue::Drawable(drawables["none"].clone())),
                ]),
            },
        );
        styles.insert(
            "flatt",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(drawables["black"].clone())),
                ]),
            },
        );
        styles.insert(
            "grayt",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    (
                        "disabled",
                        StyleValue::Drawable(drawables["grayPanelDark"].clone()),
                    ),
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(drawables["grayPanel"].clone())),
                ]),
            },
        );
        styles.insert(
            "logict",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    (
                        "up",
                        StyleValue::Drawable(Drawable::Atlas("underline-white")),
                    ),
                ]),
            },
        );
        styles.insert(
            "flatBordert",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(Drawable::Atlas("pane"))),
                    (
                        "over",
                        StyleValue::Drawable(Drawable::Atlas("flat-down-base")),
                    ),
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "cleart",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    ("up", StyleValue::Drawable(drawables["none"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "flatTogglet",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatDown"].clone()),
                    ),
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    ("up", StyleValue::Drawable(drawables["black"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("disabled", StyleValue::Drawable(drawables["black"].clone())),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "logicTogglet",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Outline)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["accentDrawable"].clone()),
                    ),
                    (
                        "down",
                        StyleValue::Drawable(drawables["accentDrawable"].clone()),
                    ),
                    ("up", StyleValue::Drawable(drawables["black"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("disabled", StyleValue::Drawable(drawables["black"].clone())),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "flatToggleMenut",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatDown"].clone()),
                    ),
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    ("up", StyleValue::Drawable(Drawable::Atlas("clear"))),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("disabled", StyleValue::Drawable(drawables["black"].clone())),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "togglet",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    (
                        "checked",
                        StyleValue::Drawable(Drawable::Atlas("button-down")),
                    ),
                    ("down", StyleValue::Drawable(Drawable::Atlas("button-down"))),
                    ("up", StyleValue::Drawable(Drawable::Atlas("button"))),
                    ("over", StyleValue::Drawable(Drawable::Atlas("button-over"))),
                    (
                        "disabled",
                        StyleValue::Drawable(Drawable::Atlas("button-disabled")),
                    ),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "clearTogglet",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatDown"].clone()),
                    ),
                    ("up", StyleValue::Drawable(drawables["black6"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("disabled", StyleValue::Drawable(drawables["black"].clone())),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "fullTogglet",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatOver"].clone()),
                    ),
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(drawables["black"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("disabled", StyleValue::Drawable(drawables["black"].clone())),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "squareTogglet",
            Style {
                kind: "TextButtonStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatOver"].clone()),
                    ),
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(Drawable::Atlas("pane"))),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("disabled", StyleValue::Drawable(drawables["black"].clone())),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "defaulti",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(Drawable::Atlas("button-down"))),
                    ("up", StyleValue::Drawable(Drawable::Atlas("button"))),
                    ("over", StyleValue::Drawable(Drawable::Atlas("button-over"))),
                    ("imageDisabledColor", StyleValue::Color(Color::GRAY)),
                    ("imageUpColor", StyleValue::Color(WHITE)),
                    (
                        "disabled",
                        StyleValue::Drawable(Drawable::Atlas("button-disabled")),
                    ),
                ]),
            },
        );
        styles.insert(
            "nodei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("up", StyleValue::Drawable(Drawable::Atlas("button-over"))),
                    ("over", StyleValue::Drawable(Drawable::Atlas("button-down"))),
                ]),
            },
        );
        styles.insert(
            "emptyi",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("imageDownColor", StyleValue::Color(rgba(0xffd37fff))),
                    ("imageOverColor", StyleValue::Color(rgba(0xbfbfbfff))),
                    ("imageUpColor", StyleValue::Color(WHITE)),
                ]),
            },
        );
        styles.insert(
            "emptyTogglei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("imageCheckedColor", StyleValue::Color(WHITE)),
                    ("imageDownColor", StyleValue::Color(WHITE)),
                    ("imageUpColor", StyleValue::Color(Color::GRAY)),
                    ("imageDisabledColor", StyleValue::Color(rgba(0x3f3f3fff))),
                ]),
            },
        );
        styles.insert(
            "selecti",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    (
                        "checked",
                        StyleValue::Drawable(Drawable::Atlas("button-select")),
                    ),
                    ("up", StyleValue::Drawable(drawables["none"].clone())),
                ]),
            },
        );
        styles.insert(
            "logici",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([("imageUpColor", StyleValue::Color(rgba(0x000000ff)))]),
            },
        );
        styles.insert(
            "geni",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("imageDownColor", StyleValue::Color(rgba(0xffd37fff))),
                    ("imageUpColor", StyleValue::Color(rgba(0x000000ff))),
                ]),
            },
        );
        styles.insert(
            "grayi",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("imageUpColor", StyleValue::Color(rgba(0xbfbfbfff))),
                    ("imageDownColor", StyleValue::Color(WHITE)),
                ]),
            },
        );
        styles.insert(
            "graySquarei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("imageUpColor", StyleValue::Color(WHITE)),
                    ("imageDownColor", StyleValue::Color(rgba(0xbfbfbfff))),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(drawables["grayPanel"].clone())),
                ]),
            },
        );
        styles.insert(
            "flati",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(drawables["black"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                ]),
            },
        );
        styles.insert(
            "squarei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(Drawable::Atlas("whiteui"))),
                    ("up", StyleValue::Drawable(Drawable::Atlas("pane"))),
                    ("over", StyleValue::Drawable(drawables["flatDown"].clone())),
                ]),
            },
        );
        styles.insert(
            "clearNonei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    ("up", StyleValue::Drawable(drawables["none"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("disabled", StyleValue::Drawable(drawables["none"].clone())),
                    ("imageDisabledColor", StyleValue::Color(Color::GRAY)),
                    ("imageUpColor", StyleValue::Color(WHITE)),
                ]),
            },
        );
        styles.insert(
            "squareTogglei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatDown"].clone()),
                    ),
                    ("up", StyleValue::Drawable(drawables["black"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                ]),
            },
        );
        styles.insert(
            "grayTogglei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    (
                        "disabled",
                        StyleValue::Drawable(drawables["grayPanelDark"].clone()),
                    ),
                    ("down", StyleValue::Drawable(drawables["flatOver"].clone())),
                    ("up", StyleValue::Drawable(drawables["grayPanel"].clone())),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatDown"].clone()),
                    ),
                ]),
            },
        );
        styles.insert(
            "cleari",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    ("up", StyleValue::Drawable(drawables["black6"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                    (
                        "disabled",
                        StyleValue::Drawable(drawables["black6"].clone()),
                    ),
                    ("imageDisabledColor", StyleValue::Color(rgba(0xbfbfbfff))),
                    ("imageUpColor", StyleValue::Color(WHITE)),
                ]),
            },
        );
        styles.insert(
            "clearTogglei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatDown"].clone()),
                    ),
                    ("up", StyleValue::Drawable(drawables["black6"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                ]),
            },
        );
        styles.insert(
            "clearNoneTogglei",
            Style {
                kind: "ImageButtonStyle",
                properties: BTreeMap::from([
                    ("down", StyleValue::Drawable(drawables["flatDown"].clone())),
                    (
                        "checked",
                        StyleValue::Drawable(drawables["flatDown"].clone()),
                    ),
                    ("up", StyleValue::Drawable(drawables["none"].clone())),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                ]),
            },
        );
        styles.insert(
            "defaultPane",
            Style {
                kind: "ScrollPaneStyle",
                properties: BTreeMap::from([
                    ("vScroll", StyleValue::Drawable(Drawable::Atlas("scroll"))),
                    (
                        "vScrollKnob",
                        StyleValue::Drawable(Drawable::Atlas("scroll-knob-vertical-black")),
                    ),
                ]),
            },
        );
        styles.insert(
            "horizontalPane",
            Style {
                kind: "ScrollPaneStyle",
                properties: BTreeMap::from([
                    ("vScroll", StyleValue::Drawable(Drawable::Atlas("scroll"))),
                    (
                        "vScrollKnob",
                        StyleValue::Drawable(Drawable::Atlas("scroll-knob-vertical-black")),
                    ),
                    (
                        "hScroll",
                        StyleValue::Drawable(Drawable::Atlas("scroll-horizontal")),
                    ),
                    (
                        "hScrollKnob",
                        StyleValue::Drawable(Drawable::Atlas("scroll-knob-horizontal-black")),
                    ),
                ]),
            },
        );
        styles.insert(
            "smallPane",
            Style {
                kind: "ScrollPaneStyle",
                properties: BTreeMap::from([
                    ("vScroll", StyleValue::Drawable(Drawable::Atlas("clear"))),
                    (
                        "vScrollKnob",
                        StyleValue::Drawable(Drawable::Atlas("scroll-knob-vertical-thin")),
                    ),
                ]),
            },
        );
        styles.insert(
            "defaultSlider",
            Style {
                kind: "SliderStyle",
                properties: BTreeMap::from([
                    (
                        "background",
                        StyleValue::Drawable(Drawable::Atlas("slider-back")),
                    ),
                    ("knob", StyleValue::Drawable(Drawable::Atlas("slider-knob"))),
                    (
                        "knobOver",
                        StyleValue::Drawable(Drawable::Atlas("slider-knob-over")),
                    ),
                    (
                        "knobDown",
                        StyleValue::Drawable(Drawable::Atlas("slider-knob-down")),
                    ),
                ]),
            },
        );
        styles.insert(
            "defaultLabel",
            Style {
                kind: "LabelStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                ]),
            },
        );
        styles.insert(
            "outlineLabel",
            Style {
                kind: "LabelStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Outline)),
                    ("fontColor", StyleValue::Color(WHITE)),
                ]),
            },
        );
        styles.insert(
            "techLabel",
            Style {
                kind: "LabelStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Tech)),
                    ("fontColor", StyleValue::Color(WHITE)),
                ]),
            },
        );
        styles.insert(
            "monoLabel",
            Style {
                kind: "LabelStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Monospace)),
                    ("fontColor", StyleValue::Color(WHITE)),
                ]),
            },
        );
        styles.insert(
            "defaultField",
            Style {
                kind: "TextFieldStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    (
                        "disabledBackground",
                        StyleValue::Drawable(Drawable::Atlas("underline-disabled")),
                    ),
                    (
                        "selection",
                        StyleValue::Drawable(Drawable::Atlas("selection")),
                    ),
                    (
                        "background",
                        StyleValue::Drawable(Drawable::Atlas("underline")),
                    ),
                    (
                        "invalidBackground",
                        StyleValue::Drawable(Drawable::Atlas("underline-red")),
                    ),
                    ("cursor", StyleValue::Drawable(Drawable::Atlas("cursor"))),
                    ("messageFont", StyleValue::Font(FontKind::Default)),
                    ("messageFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "nodeField",
            Style {
                kind: "TextFieldStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    (
                        "disabledBackground",
                        StyleValue::Drawable(Drawable::Atlas("underline-disabled")),
                    ),
                    (
                        "selection",
                        StyleValue::Drawable(Drawable::Atlas("selection")),
                    ),
                    (
                        "background",
                        StyleValue::Drawable(Drawable::Atlas("underline-white")),
                    ),
                    (
                        "invalidBackground",
                        StyleValue::Drawable(Drawable::Atlas("underline-red")),
                    ),
                    ("cursor", StyleValue::Drawable(Drawable::Atlas("cursor"))),
                    ("messageFont", StyleValue::Font(FontKind::Default)),
                    ("messageFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "areaField",
            Style {
                kind: "TextFieldStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    (
                        "selection",
                        StyleValue::Drawable(Drawable::Atlas("selection")),
                    ),
                    (
                        "background",
                        StyleValue::Drawable(Drawable::Atlas("underline")),
                    ),
                    ("cursor", StyleValue::Drawable(Drawable::Atlas("cursor"))),
                    ("messageFont", StyleValue::Font(FontKind::Default)),
                    ("messageFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "nodeArea",
            Style {
                kind: "TextFieldStyle",
                properties: BTreeMap::from([
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                    (
                        "selection",
                        StyleValue::Drawable(Drawable::Atlas("selection")),
                    ),
                    (
                        "background",
                        StyleValue::Drawable(Drawable::Atlas("underline-white")),
                    ),
                    ("cursor", StyleValue::Drawable(Drawable::Atlas("cursor"))),
                    ("messageFont", StyleValue::Font(FontKind::Default)),
                    ("messageFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "defaultCheck",
            Style {
                kind: "CheckBoxStyle",
                properties: BTreeMap::from([
                    (
                        "checkboxOn",
                        StyleValue::Drawable(Drawable::Atlas("check-on")),
                    ),
                    (
                        "checkboxOff",
                        StyleValue::Drawable(Drawable::Atlas("check-off")),
                    ),
                    (
                        "checkboxOnOver",
                        StyleValue::Drawable(Drawable::Atlas("check-on-over")),
                    ),
                    (
                        "checkboxOver",
                        StyleValue::Drawable(Drawable::Atlas("check-over")),
                    ),
                    (
                        "checkboxOnDisabled",
                        StyleValue::Drawable(Drawable::Atlas("check-on-disabled")),
                    ),
                    (
                        "checkboxOffDisabled",
                        StyleValue::Drawable(Drawable::Atlas("check-disabled")),
                    ),
                    ("font", StyleValue::Font(FontKind::Default)),
                    ("fontColor", StyleValue::Color(WHITE)),
                    ("disabledFontColor", StyleValue::Color(Color::GRAY)),
                ]),
            },
        );
        styles.insert(
            "defaultDialog",
            Style {
                kind: "DialogStyle",
                properties: BTreeMap::from([
                    (
                        "stageBackground",
                        StyleValue::Drawable(drawables["black9"].clone()),
                    ),
                    ("titleFont", StyleValue::Font(FontKind::Default)),
                    (
                        "background",
                        StyleValue::Drawable(Drawable::Atlas("window-empty")),
                    ),
                    ("titleFontColor", StyleValue::Color(rgba(0xffd37fff))),
                ]),
            },
        );
        styles.insert(
            "fullDialog",
            Style {
                kind: "DialogStyle",
                properties: BTreeMap::from([
                    (
                        "stageBackground",
                        StyleValue::Drawable(drawables["black"].clone()),
                    ),
                    ("titleFont", StyleValue::Font(FontKind::Default)),
                    (
                        "background",
                        StyleValue::Drawable(Drawable::Atlas("window-empty")),
                    ),
                    ("titleFontColor", StyleValue::Color(rgba(0xffd37fff))),
                ]),
            },
        );
        styles.insert(
            "defaultTree",
            Style {
                kind: "TreeStyle",
                properties: BTreeMap::from([
                    ("plus", StyleValue::Drawable(Drawable::Icon("downOpen"))),
                    ("minus", StyleValue::Drawable(Drawable::Icon("upOpen"))),
                    (
                        "background",
                        StyleValue::Drawable(drawables["black5"].clone()),
                    ),
                    ("over", StyleValue::Drawable(drawables["flatOver"].clone())),
                ]),
            },
        );
        styles.insert(
            "noBarPane",
            Style {
                kind: "ScrollPaneStyle",
                properties: BTreeMap::new(),
            },
        );
    }
}
