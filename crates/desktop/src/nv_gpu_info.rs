// Source: core/src/mindustry/graphics/NvGpuInfo.java
// Source: core/src/mindustry/ClientLauncher.java:71
//! Nvidia's adapter-wide VRAM counters, not current-process memory usage.

use crate::gl_profiler as glow;
use std::sync::OnceLock;

const GL_GPU_MEM_INFO_TOTAL_AVAILABLE_MEM_NVX: u32 = 0x9048;
const GL_GPU_MEM_INFO_CURRENT_AVAILABLE_MEM_NVX: u32 = 0x9049;

static SUPPORTED: OnceLock<bool> = OnceLock::new();

pub fn has_memory_info(gl: &glow::Context) -> bool {
    *SUPPORTED.get_or_init(|| gl.supported_extensions().contains("GL_NVX_gpu_memory_info"))
}

pub fn get_max_memory_kb(gl: &glow::Context) -> i32 {
    if has_memory_info(gl) {
        unsafe { gl.get_parameter_i32(GL_GPU_MEM_INFO_TOTAL_AVAILABLE_MEM_NVX) }
    } else {
        0
    }
}

pub fn get_available_memory_kb(gl: &glow::Context) -> i32 {
    if has_memory_info(gl) {
        unsafe { gl.get_parameter_i32(GL_GPU_MEM_INFO_CURRENT_AVAILABLE_MEM_NVX) }
    } else {
        0
    }
}

pub fn log_startup(gl: &glow::Context) {
    if has_memory_info(gl) {
        crate::native_log::info!(
            "[GL] Total available VRAM: {}",
            format_byte_count(i64::from(get_max_memory_kb(gl)) * 1000)
        );
    }
}

// Source: Arc/arc-core/src/arc/util/Strings.java:formatByteCount
fn format_byte_count(mut bytes: i64) -> String {
    if -1000 < bytes && bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut unit = 0;
    while bytes <= -999_950 || bytes >= 999_950 {
        bytes /= 1000;
        unit += 1;
    }
    // The normalized integer represents exact thousandths. Java Formatter's
    // one-decimal HALF_UP rounding therefore rounds at fifty byte units.
    let tenths = (bytes.abs() + 50) / 100;
    format!(
        "{}{}.{} {}B",
        if bytes < 0 { "-" } else { "" },
        tenths / 10,
        tenths % 10,
        ['k', 'M', 'G', 'T', 'P', 'E'][unit]
    )
}
