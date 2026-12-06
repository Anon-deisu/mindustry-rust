// Source: core/src/mindustry/entities/comp/PlayerComp.java (draw/drawPing/drawName)
use super::{
    DrawList, Drawf, Layer,
    draw::{FontKind, TextureRegion, align},
};
use crate::{
    TeamId,
    arc::{
        graphics::Color,
        math::{Interp, Interpolation, Mathf, Rect, geom::Geometry},
        settings::Settings,
    },
    core::World,
    entities::{UnitWorld, comp::player_comp::Player, comp::unit_comp::Unit},
    game::{Rules, fog_control::FogControl},
};

/// Inputs borrowed from the current application frame. The player itself is
/// borrowed mutably from its canonical store because drawPing advances its timer.
pub struct PlayerDrawContext<'a> {
    pub world: &'a World,
    pub units: &'a UnitWorld,
    pub rules: &'a Rules,
    pub fog: &'a FogControl,
    pub settings: &'a Settings,
    pub campaign: bool,
    pub player_team: TeamId,
    pub camera: Rect,
    pub show_pings: bool,
    pub ui_scale: f32,
    pub display_scale: f32,
    pub time: f32,
    pub delta: f32,
    pub pixelate: bool,
    /// Icon.adminSmall is the Fonts.def glyph, not the Fonts.icon variant.
    pub admin_icon: &'a TextureRegion,
}

pub struct PlayerRenderer;

impl PlayerRenderer {
    /// `measure` is Fonts.outline GlyphLayout.setText. Its scale argument is
    /// FontData.setScale (including division by Scl), and Some(width) requests
    /// the source wrapped layout. Return the layout's actual width and height,
    /// without Label preferred-height/descent padding.
    pub fn draw(
        player: &mut Player,
        context: &PlayerDrawContext<'_>,
        draw: &mut DrawList,
        mut measure: impl FnMut(&str, f32, Option<f32>) -> [f32; 2],
    ) {
        Self::draw_ping(player, context, draw);
        Self::draw_name(player, context, draw, &mut measure);
    }

    pub fn draw_ping(player: &mut Player, context: &PlayerDrawContext<'_>, draw: &mut DrawList) {
        if player.ping_time <= 0.0
            || !context.show_pings
            || player.name.is_none()
            || (!context.rules.show_other_team_pings && player.team != context.player_team)
        {
            return;
        }

        let alpha = Interp::POW5_OUT
            .apply(Mathf::clamp(Mathf::map(
                player.ping_time,
                1.0 / 20.0,
                0.0,
                1.0,
                0.0,
            )))
            .min(Interp::POW5_OUT.apply(Mathf::map(player.ping_time, 1.0, 0.98, 0.0, 1.0)));
        let color = Color {
            a: alpha,
            ..player.color
        };
        player.ping_time -= context.delta / Player::PING_DURATION;

        let s = context.ui_scale * 4.0 / context.display_scale;
        draw.z = Layer::PLAYER_NAME;
        let z = Drawf::text_layer(draw, context.pixelate);
        let hover = Mathf::absin(context.time, 5.0, 1.0);
        let scaling = 1.0
            + Mathf::clamp(Interp::POW5_IN.apply(Mathf::map(
                player.ping_time,
                1.0,
                0.96,
                1.0,
                0.0,
            ))) * 3.0;
        let mut background = Color::DARK_GRAY;
        background.mul_color(player.color);
        background.a = alpha;
        Drawf::square(
            draw,
            player.ping_x,
            player.ping_y,
            2.0 * scaling * s,
            45.0,
            color,
            background,
            s,
        );
        Drawf::fill_poly(
            draw,
            player.ping_x,
            player.ping_y + 9.0 * s + hover * s,
            3,
            3.0 * s,
            -90.0,
            color,
            background,
            s,
        );

        let name = player.name.as_deref().unwrap();
        if let Some(text) = &player.ping_text {
            Drawf::text(
                draw,
                name,
                player.ping_x,
                player.ping_y + (20.0 + hover) * s,
                0.0,
                color,
                0.7 * s,
                align::CENTER,
                context.ui_scale,
            );
            Drawf::text(
                draw,
                text,
                player.ping_x,
                player.ping_y + (16.0 + hover) * s,
                0.0,
                Color {
                    a: alpha,
                    ..Color::WHITE
                },
                s,
                align::CENTER,
                context.ui_scale,
            );
        } else {
            Drawf::text(
                draw,
                name,
                player.ping_x,
                player.ping_y + (16.0 + hover) * s,
                0.0,
                color,
                s,
                align::CENTER,
                context.ui_scale,
            );
        }
        draw.reset();
        draw.z = z;
    }

    pub fn draw_name(
        player: &Player,
        context: &PlayerDrawContext<'_>,
        draw: &mut DrawList,
        measure: &mut impl FnMut(&str, f32, Option<f32>) -> [f32; 2],
    ) {
        let (Some(unit), Some(name)) = (
            player.unit(context.world, context.units),
            player.name.as_deref(),
        ) else {
            return;
        };
        let clip = context.units.resolve_unit_type(unit.type_ref()).hit_size * 2.0;
        if !context
            .camera
            .overlaps_xy(player.x - clip / 2.0, player.y - clip / 2.0, clip, clip)
            || unit_in_fog(unit, context)
        {
            return;
        }

        draw.z = Layer::PLAYER_NAME;
        let z = Drawf::text_layer(draw, context.pixelate);
        let integers = draw.text_integer_positions;
        draw.text_integer_positions = false;
        let font_scale = 0.25 / context.ui_scale;
        let [width, height] = measure(name, font_scale, None);
        const NAME_HEIGHT: f32 = 11.0;
        const TEXT_HEIGHT: f32 = 15.0;

        // DrawList's native font scale is normalized: the real glyph bitmap
        // already contains Scl. FontData's 0.25 / Scl is therefore 0.25 here.
        if !player.local {
            draw.color = Color {
                a: 0.3,
                ..Color::BLACK
            };
            centered_rect(
                draw,
                unit.x,
                unit.y + NAME_HEIGHT - height / 2.0,
                width + 2.0,
                height + 3.0,
            );
            draw.color = player.color;
            draw.text(
                name,
                [unit.x, unit.y + NAME_HEIGHT],
                0.25,
                0.0,
                align::CENTER | align::TOP,
                FontKind::Outline,
            );
            if player.admin {
                draw.color = Color::new(
                    player.color.r * 0.5,
                    player.color.g * 0.5,
                    player.color.b * 0.5,
                    1.0,
                );
                draw.sprite(
                    &context.admin_icon.name,
                    unit.x + width / 2.0 + 2.0 + 1.0,
                    unit.y + NAME_HEIGHT - 1.5,
                    3.0,
                    3.0,
                    0.0,
                );
                draw.color = player.color;
                draw.sprite(
                    &context.admin_icon.name,
                    unit.x + width / 2.0 + 2.0 + 1.0,
                    unit.y + NAME_HEIGHT - 1.0,
                    3.0,
                    3.0,
                    0.0,
                );
            }
        }

        if context.settings.get_bool("playerchat") && (player.text_fade_time > 0.0 || player.typing)
        {
            let typing_text;
            let text = if player.text_fade_time <= 0.0 {
                // Strings.animated(Time.time, 4, 15f, ".") uses Java's signed
                // remainder followed by abs, not a positive modulo operation.
                typing_text = format!(
                    "[lightgray]{}",
                    ".".repeat(((context.time / 15.0) as i32 % 4).unsigned_abs() as usize)
                );
                typing_text.as_str()
            } else {
                player.last_text.as_str()
            };
            let alpha = if player.text_fade_time <= 0.0 {
                1.0
            } else {
                1.0 - Mathf::curve_from(1.0 - player.text_fade_time, 0.9)
            };
            let [width, height] = measure(text, font_scale, Some(100.0));
            draw.color = Color {
                a: 0.3 * alpha,
                ..Color::BLACK
            };
            centered_rect(
                draw,
                unit.x,
                unit.y + TEXT_HEIGHT + height - height / 2.0,
                width + 2.0,
                height + 3.0,
            );
            draw.color = Color {
                a: alpha,
                ..Color::WHITE
            };
            draw.text_wrapped(
                text,
                [unit.x, unit.y + TEXT_HEIGHT + height],
                100.0,
                0.25,
                align::CENTER | align::TOP,
                FontKind::Outline,
            );
        }

        draw.reset();
        draw.text_integer_positions = integers;
        draw.z = z;
    }
}

fn centered_rect(draw: &mut DrawList, x: f32, y: f32, width: f32, height: f32) {
    draw.rect(x - width / 2.0, y - height / 2.0, width, height);
}

/// UnitComp.inFogTo is based on the viewer and current fog, not the cached
/// hidden flag used by other unit passes.
fn unit_in_fog(unit: &Unit, context: &PlayerDrawContext<'_>) -> bool {
    if unit.team == context.player_team || !context.rules.fog {
        return false;
    }
    let visible = |x, y| {
        context.fog.is_visible(
            Some(context.player_team),
            x,
            y,
            context.rules,
            context.campaign,
        )
    };
    if unit.hit_size <= 16.0 {
        !visible(unit.x, unit.y)
    } else {
        let translation = unit.hit_size / 2.0;
        !Geometry::D8.iter().any(|point| {
            visible(
                unit.x + point.x as f32 * translation,
                unit.y + point.y as f32 * translation,
            )
        })
    }
}
