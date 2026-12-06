// Source: Arc/arc-core/src/arc/graphics/g2d/PixmapPacker.java
// Source: Arc/arc-core/src/arc/graphics/Pixmap.java (disposed pixel storage)
use crate::graphics::unit_icons::RgbaImage;
use std::collections::HashMap;

/// CPU page published to a native texture owner.
pub struct PackedPage {
    pub image: RgbaImage,
    pub regions: Vec<PackedRegion>,
}

#[derive(Clone, Debug)]
pub struct PackedRegion {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub original: [u32; 2],
    pub offset: [i32; 2],
    pub splits: Option<[i32; 4]>,
    pub pads: Option<[i32; 4]>,
}

/// PixmapPacker's default GuillotineStrategy, with padding=2 and duplicateBorder.
/// The insertion tree searches only the last page, exactly as the Arc strategy.
pub struct PixmapPacker {
    width: u32,
    height: u32,
    pages: Vec<PackingPage>,
    disposed: bool,
}

struct PackingPage {
    image: RgbaImage,
    root: PackingNode,
    rects: HashMap<String, PackedRegion>,
    added: Vec<String>,
}

struct PackingNode {
    bounds: [u32; 4],
    children: Option<Box<[PackingNode; 2]>>,
    full: bool,
}

impl PackingNode {
    fn new(bounds: [u32; 4]) -> Self {
        Self {
            bounds,
            children: None,
            full: false,
        }
    }

    fn insert(&mut self, width: u32, height: u32) -> Option<[u32; 4]> {
        if self.full {
            return None;
        }
        if let Some(children) = &mut self.children {
            return children[0]
                .insert(width, height)
                .or_else(|| children[1].insert(width, height));
        }
        let [x, y, node_width, node_height] = self.bounds;
        if node_width == width && node_height == height {
            self.full = true;
            return Some(self.bounds);
        }
        if node_width < width || node_height < height {
            return None;
        }
        let (left, right) = if node_width - width > node_height - height {
            (
                [x, y, width, node_height],
                [x + width, y, node_width - width, node_height],
            )
        } else {
            (
                [x, y, node_width, height],
                [x, y + height, node_width, node_height - height],
            )
        };
        self.children = Some(Box::new([Self::new(left), Self::new(right)]));
        self.children.as_mut().unwrap()[0].insert(width, height)
    }
}

impl PixmapPacker {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pages: Vec::new(),
            disposed: false,
        }
    }

    fn push_page(&mut self) {
        self.pages.push(PackingPage {
            image: RgbaImage::new(self.width, self.height),
            root: PackingNode::new([2, 2, self.width - 4, self.height - 4]),
            rects: HashMap::new(),
            added: Vec::new(),
        });
    }

    pub fn has(&self, name: &str) -> bool {
        self.get_region(name).is_some()
    }

    /// PixmapPacker.getRegion returns a view into the original packed page.
    /// Callers borrow that page and rectangle rather than duplicate the packer.
    pub fn get_region(&self, name: &str) -> Option<(&RgbaImage, &PackedRegion)> {
        self.pages.iter().find_map(|page| {
            page.rects.get(name).map(|rect| (&page.image, rect))
        })
    }

    pub fn pack(&mut self, name: String, image: RgbaImage) -> Result<(), String> {
        let original = [image.width, image.height];
        self.pack_region(name, image, None, None, original, [0, 0])
    }

    /// The canonical pack entry shared by network assets and Mods MultiPacker.
    /// Supplied split/pad metadata denotes an already cropped nine-patch.
    pub fn pack_region(
        &mut self,
        mut name: String,
        mut image: RgbaImage,
        splits: Option<[i32; 4]>,
        pads: Option<[i32; 4]>,
        original: [u32; 2],
        offset: [i32; 2],
    ) -> Result<(), String> {
        // PixmapPacker.pack returns without inserting once forceDispose ran.
        if self.disposed { return Ok(()); }
        let previous = self
            .pages
            .iter()
            .enumerate()
            .find_map(|(page, state)| state.rects.get(&name).map(|rect| (page, rect.clone())))
            .filter(|(_, rect)| rect.width == image.width && rect.height == image.height);
        let nine_patch = name.ends_with(".9");
        let mut rect = PackedRegion {
            name: name.clone(),
            x: 0,
            y: 0,
            width: image.width,
            height: image.height,
            original,
            offset,
            splits,
            pads,
        };
        if nine_patch && splits.is_none() {
            let width = image
                .width
                .checked_sub(2)
                .ok_or("Nine-patch image has negative interior width")?;
            let height = image
                .height
                .checked_sub(2)
                .ok_or("Nine-patch image has negative interior height")?;
            let mut cropped = RgbaImage::new(width, height);
            rect.splits = nine_splits(&image);
            rect.pads = nine_pads(&image, rect.splits);
            cropped.draw_region(&image, 1, 1, width as i32, height as i32, 0, 0, false);
            image = cropped;
            rect.width = width;
            rect.height = height;
            rect.original = [width, height];
            rect.offset = [0, 0];
        }
        if nine_patch {
            name = name.split('.').next().unwrap().to_owned();
            rect.name = name.clone();
        }
        if rect.width > self.width || rect.height > self.height {
            return Err(format!("Page size too small for pixmap: {name}"));
        }
        let page_index = if let Some((page, old)) = previous.filter(|_| !nine_patch) {
            rect = old;
            page
        } else {
            if self.pages.is_empty() {
                self.push_page();
            }
            let mut packed = self
                .pages
                .last_mut()
                .unwrap()
                .root
                .insert(rect.width + 2, rect.height + 2);
            if packed.is_none() {
                self.push_page();
                packed = self
                    .pages
                    .last_mut()
                    .unwrap()
                    .root
                    .insert(rect.width + 2, rect.height + 2);
            }
            let [x, y, width, height] = packed.ok_or_else(|| {
                format!(
                    "Failed to pack sprite '{name}' of size {}x{} into page of size {}x{}",
                    rect.width + 2,
                    rect.height + 2,
                    self.width - 4,
                    self.height - 4
                )
            })?;
            rect.x = x;
            rect.y = y;
            rect.width = width - 2;
            rect.height = height - 2;
            let page = self.pages.last_mut().unwrap();
            page.rects.insert(name.clone(), rect.clone());
            page.added.push(name);
            self.pages.len() - 1
        };
        let page = &mut self.pages[page_index].image;
        page.draw(&image, rect.x as i32, rect.y as i32, false);
        // Copy all four edges and corners into the one-pixel duplicate border.
        // Arc leaves the other pixel of padding transparent.
        if image.width > 0 && image.height > 0 {
            for x in -1..=image.width as i32 {
                let source_x = x.clamp(0, image.width as i32 - 1) as u32;
                for (source_y, target_y) in
                    [(0, rect.y - 1), (image.height - 1, rect.y + rect.height)]
                {
                    page.set_raw(
                        (rect.x as i32 + x) as u32,
                        target_y,
                        image.get_raw(source_x, source_y),
                    );
                }
            }
            for y in 0..image.height {
                page.set_raw(rect.x - 1, rect.y + y, image.get_raw(0, y));
                page.set_raw(
                    rect.x + rect.width,
                    rect.y + y,
                    image.get_raw(image.width - 1, y),
                );
            }
        }
        Ok(())
    }

    /// Borrow the actual packed images; flushing the atlas does not consume them.
    pub fn pages(&self) -> impl Iterator<Item = (&RgbaImage, Vec<&PackedRegion>)> {
        self.pages.iter().map(|page| (
            &page.image,
            page.added.iter().map(|name| &page.rects[name]).collect(),
        ))
    }

    pub fn is_disposed(&self) -> bool { self.disposed }

    pub fn force_dispose(&mut self) {
        for page in &mut self.pages {
            page.image.pixels = Vec::new();
        }
        self.disposed = true;
    }

    pub fn into_pages(self) -> Vec<PackedPage> {
        self.pages
            .into_iter()
            .map(|page| PackedPage {
                image: page.image,
                regions: page
                    .added
                    .iter()
                    .map(|name| page.rects[name].clone())
                    .collect(),
            })
            .collect()
    }
}

fn split_point(
    image: &RgbaImage,
    start_x: u32,
    start_y: u32,
    start: bool,
    horizontal: bool,
) -> i32 {
    let end = if horizontal {
        image.width
    } else {
        image.height
    };
    let first = if horizontal { start_x } else { start_y };
    let alpha = if start { 255 } else { 0 };
    (first..end)
        .find(|&next| {
            let (x, y) = if horizontal {
                (next, start_y)
            } else {
                (start_x, next)
            };
            image.get_raw(x, y)[3] == alpha
        })
        .map_or(0, |value| value as i32)
}

pub fn nine_splits(image: &RgbaImage) -> Option<[i32; 4]> {
    let mut start_x = split_point(image, 1, 0, true, true);
    let mut end_x = split_point(image, start_x as u32, 0, false, true);
    let mut start_y = split_point(image, 0, 1, true, false);
    let mut end_y = split_point(image, 0, start_y as u32, false, false);
    split_point(image, (end_x + 1) as u32, 0, true, true);
    split_point(image, 0, (end_y + 1) as u32, true, false);
    if [start_x, end_x, start_y, end_y] == [0; 4] {
        return None;
    }
    if start_x != 0 {
        start_x -= 1;
        end_x = image.width as i32 - 2 - (end_x - 1);
    } else {
        end_x = image.width as i32 - 2;
    }
    if start_y != 0 {
        start_y -= 1;
        end_y = image.height as i32 - 2 - (end_y - 1);
    } else {
        end_y = image.height as i32 - 2;
    }
    Some([start_x, end_x, start_y, end_y])
}

pub fn nine_pads(image: &RgbaImage, splits: Option<[i32; 4]>) -> Option<[i32; 4]> {
    let bottom = image.height - 1;
    let right = image.width - 1;
    let mut start_x = split_point(image, 1, bottom, true, true);
    let mut start_y = split_point(image, right, 1, true, false);
    let mut end_x = if start_x != 0 {
        split_point(image, start_x as u32 + 1, bottom, false, true)
    } else {
        0
    };
    let mut end_y = if start_y != 0 {
        split_point(image, right, start_y as u32 + 1, false, false)
    } else {
        0
    };
    split_point(image, end_x as u32 + 1, bottom, true, true);
    split_point(image, right, end_y as u32 + 1, true, false);
    if [start_x, end_x, start_y, end_y] == [0; 4] {
        return None;
    }
    if start_x == 0 && end_x == 0 {
        start_x = -1;
        end_x = -1;
    } else if start_x > 0 {
        start_x -= 1;
        end_x = image.width as i32 - 2 - (end_x - 1);
    } else {
        end_x = image.width as i32 - 2;
    }
    if start_y == 0 && end_y == 0 {
        start_y = -1;
        end_y = -1;
    } else if start_y > 0 {
        start_y -= 1;
        end_y = image.height as i32 - 2 - (end_y - 1);
    } else {
        end_y = image.height as i32 - 2;
    }
    let pads = [start_x, end_x, start_y, end_y];
    (Some(pads) != splits).then_some(pads)
}

