// Source: Arc/arc-core/src/arc/graphics/g2d/SpriteBatch.java
// Source: Arc/arc-core/src/arc/graphics/{Color,VertexAttribute}.java
//! Both the load screen and game use the same packed SpriteBatch vertices.
//! Geometry is in viewport pixels after the caller's projection.
use crate::gl_profiler as glow;
use mindustry::arc::graphics::Color;

#[repr(C)]
pub(crate) struct Vertex {
    position: [f32; 2],
    color: [u8; 4],
    uv: [f32; 2],
    mix: [u8; 4],
}

impl Vertex {
    pub(crate) fn new(position: [f32; 2], color: Color, uv: [f32; 2], mix: f32) -> Self {
        Self {
            position,
            color: color.to_float_bits().to_le_bytes(),
            uv,
            mix: mix.to_le_bytes(),
        }
    }

    pub(crate) fn quad(
        points: [[f32; 2]; 4],
        colors: [Color; 4],
        [u, v, u2, v2]: [f32; 4],
        mix: f32,
    ) -> [Self; 6] {
        let uv = [[u, v2], [u2, v2], [u2, v], [u, v]];
        // DrawList enumerates BL, BR, TR, TL. SpriteBatch starts BL, TL, TR.
        [0, 3, 2, 2, 1, 0].map(|i| Self::new(points[i], colors[i], uv[i], mix))
    }

    pub(crate) unsafe fn attributes(gl: &glow::Context) {
        let stride = size_of::<Self>() as i32;
        for (index, count, ty, normalized, offset) in [
            (0, 2, glow::FLOAT, false, 0),
            (2, 4, glow::UNSIGNED_BYTE, true, 8),
            (1, 2, glow::FLOAT, false, 12),
            (3, 4, glow::UNSIGNED_BYTE, true, 20),
        ] {
            unsafe {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, ty, normalized, stride, offset);
            }
        }
    }
}

pub(crate) fn program(gl: &glow::Context) -> Result<glow::Program, String> {
    crate::planet_gpu::program(gl, VERTEX, FRAGMENT, true)
}

// Color.intToFloatColor masks bit 24. Restore the alpha range after GL
// normalizes the bytes, before interpolation, for both tint and mix color.
const VERTEX: &str = r#"
attribute vec2 a_position;
attribute vec4 a_color;
attribute vec2 a_texCoord0;
attribute vec4 a_mix_color;
uniform vec2 u_viewport;
uniform mat3 u_transform;
varying vec4 v_color;
varying vec4 v_mix_color;
varying vec2 v_texCoords;
void main(){
    v_color = a_color;
    v_color.a *= (255.0 / 254.0);
    v_mix_color = a_mix_color;
    v_mix_color.a *= (255.0 / 254.0);
    v_texCoords = a_texCoord0;
    vec2 p = (u_transform * vec3(a_position, 1.0)).xy;
    gl_Position = vec4(p / u_viewport * 2.0 - 1.0, 0.0, 1.0);
}
"#;
const FRAGMENT: &str = r#"
varying lowp vec4 v_color;
varying lowp vec4 v_mix_color;
varying highp vec2 v_texCoords;
uniform highp sampler2D u_texture0;
void main(){
    vec4 c = texture2D(u_texture0, v_texCoords);
    gl_FragColor = v_color * mix(c, vec4(v_mix_color.rgb, c.a), v_mix_color.a);
}
"#;
