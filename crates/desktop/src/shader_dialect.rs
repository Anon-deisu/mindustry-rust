// Source: Arc arc-core/src/arc/graphics/gl/Shader.java (GL30 preprocessing)
//! Shader dialect follows the host-created GL context, never compilation retries.
use glow::HasContext;
use std::borrow::Cow;

#[derive(Clone, Copy)]
enum ShaderDialect {
    Desktop330,
    Gles300,
}

impl ShaderDialect {
    fn of(gl: &glow::Context) -> Self {
        if gl.version().is_embedded { Self::Gles300 } else { Self::Desktop330 }
    }
}

/// Precision families map to original fragment defaults and explicit qualifiers.
#[derive(Clone, Copy)]
pub(crate) enum InlinePrecision { Medium, High, SpriteBatch, EditorCache, ShadowFill }

pub(crate) fn inline_source<'a>(gl: &glow::Context, kind: u32, source: &'a str, precision: InlinePrecision) -> Cow<'a, str> {
    match ShaderDialect::of(gl) {
        ShaderDialect::Desktop330 => Cow::Borrowed(source),
        ShaderDialect::Gles300 => {
            let mut text = source.replacen("#version 330 core", "#version 300 es", 1);
            if kind == glow::FRAGMENT_SHADER {
                let float_precision = if matches!(precision, InlinePrecision::High) { "highp" } else { "mediump" };
                text = text.replacen("#version 300 es", &format!("#version 300 es\nprecision {float_precision} float;\nprecision mediump int;"), 1);
                text = text.replace("out vec4 out_color;", "out lowp vec4 out_color;");
                match precision {
                    InlinePrecision::SpriteBatch => {
                        text = text.replace("in vec2 uv;", "in highp vec2 uv;")
                            .replace("in vec4 tint;", "in lowp vec4 tint;")
                            .replace("in vec4 mixed;", "in lowp vec4 mixed;")
                            .replace("uniform vec4 mix_color;", "uniform lowp vec4 mix_color;")
                            .replace("uniform sampler2D image;", "uniform highp sampler2D image;");
                    }
                    InlinePrecision::EditorCache | InlinePrecision::ShadowFill => {
                        text = text.replace("in vec4 tint;", "in lowp vec4 tint;");
                    }
                    InlinePrecision::Medium | InlinePrecision::High => {}
                }
            }
            // Arc leaves vertex defaults highp; retain its stage-specific precision.
            Cow::Owned(text)
        }
    }
}

/// Original asset preprocessing. Keep the accepted desktop text byte-for-byte;
/// mobile retains qualifiers and Arc's HIGHP-dependent fragment precision.
pub(crate) fn asset_source(gl: &glow::Context, kind: u32, source: &str) -> String {
    let fragment = kind == glow::FRAGMENT_SHADER;
    let dialect = ShaderDialect::of(gl);
    let source = match dialect {
        ShaderDialect::Desktop330 => source.replace("lowp ", "").replace("mediump ", "").replace("highp ", ""),
        ShaderDialect::Gles300 => source.to_owned(),
    };
    let precision = if source.contains("#define HIGHP") && !source.contains("//#define HIGHP") {
        "highp"
    } else {
        "mediump"
    };
    let source = source
        .replace("attribute ", "in ")
        .replace("varying ", if fragment { "in " } else { "out " })
        .replace("texture2D(", "texture(")
        .replace("textureCube(", "texture(")
        .replace("gl_FragColor", "out_color");
    match dialect {
        ShaderDialect::Desktop330 => format!(
            "#version 330 core\n{}\n{source}",
            if fragment { "out vec4 out_color;" } else { "" }
        ),
        ShaderDialect::Gles300 if fragment => format!(
            "#version 300 es\nout lowp vec4 out_color;\nprecision {precision} float;\nprecision mediump int;\n{source}"
        ),
        ShaderDialect::Gles300 => format!("#version 300 es\n{source}"),
    }
}
