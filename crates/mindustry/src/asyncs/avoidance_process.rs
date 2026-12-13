// Source: core/src/mindustry/async/AvoidanceProcess.java
/// One ground-unit contribution, populated only for AI teams without RTS AI.
#[derive(Debug, Clone, Copy)]
pub struct AvoidanceRequest {
    pub tile_x: i16,
    pub tile_y: i16,
    pub radius: f32,
    pub entity_id: i32,
}

#[derive(Debug, Default)]
pub struct AvoidanceProcess {
    pub width: i32,
    pub height: i32,
    buffers: Option<[Vec<i32>; 2]>,
    swap: bool,
    visible: Option<usize>,
    modified: bool,
    active: bool,
    requests: Vec<AvoidanceRequest>,
}

impl AvoidanceProcess {
    pub fn init(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    pub fn reset(&mut self) {
        self.buffers = None;
        self.visible = None;
        self.swap = false;
        self.modified = false;
        self.active = false;
        self.requests.clear();
    }

    /// Lazily activates processing; before the first begin there is no completed buffer.
    pub fn get_avoidance(&mut self) -> Option<&[i32]> {
        if !self.active {
            let len = (self.width * self.height) as usize;
            self.buffers = Some([vec![0; len], vec![0; len]]);
            self.active = true;
        }
        self.visible
            .map(|index| self.buffers.as_ref().unwrap()[index].as_slice())
    }

    pub fn should_process(&self) -> bool {
        self.active
    }

    pub fn begin(&mut self, requests: impl IntoIterator<Item = AvoidanceRequest>) {
        if !self.active {
            return;
        }
        self.requests.clear();
        self.visible = Some(if self.swap { 1 } else { 0 });
        self.requests.extend(requests);
    }

    pub fn process(&mut self) {
        let index = if self.swap { 0 } else { 1 };
        self.swap = !self.swap;
        let Some(buffers) = self.buffers.as_mut() else {
            return;
        };
        let buffer = &mut buffers[index];
        if self.modified {
            buffer.fill(0);
        }
        self.modified = !self.requests.is_empty();
        for request in &self.requests {
            let radius_squared = request.radius * request.radius;
            // The argument order is retained from Mathf.clamp(1, ceil(rad), 20).
            let radius = 1_i32.min(20).max(request.radius.ceil() as i32);
            for dx in -radius..=radius {
                for dy in -radius..=radius {
                    let x = dx + request.tile_x as i32;
                    let y = dy + request.tile_y as i32;
                    if x >= 0
                        && y >= 0
                        && x < self.width
                        && y < self.height
                        && (dx * dx + dy * dy) as f32 <= radius_squared
                    {
                        let cell = &mut buffer[(x + y * self.width) as usize];
                        *cell = (*cell).max(i32::MAX.wrapping_sub(request.entity_id));
                    }
                }
            }
        }
    }
}
