use izmir_assets::sprite::Sprite;

/// Normalized UV coordinates and pixel dimensions of a sprite inside the atlas.
#[derive(Debug, Clone, Copy)]
pub struct AtlasRegion {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub width: u16,
    pub height: u16,
}

/// Simple 1px-padded shelf packer producing an `R8Unorm` (`width x height`) index atlas.
#[derive(Clone)]
pub struct SpriteAtlasBuilder {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    cursor_x: u32,
    cursor_y: u32,
    shelf_h: u32,
}

impl SpriteAtlasBuilder {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0u8; (width * height) as usize],
            cursor_x: 1,
            cursor_y: 1,
            shelf_h: 0,
        }
    }

    pub fn insert(&mut self, w: u16, h: u16, data: &[u8]) -> AtlasRegion {
        let sw = u32::from(w);
        let sh = u32::from(h);
        if self.cursor_x + sw + 1 > self.width {
            self.cursor_x = 1;
            self.cursor_y += self.shelf_h + 1;
            self.shelf_h = 0;
        }
        assert!(
            self.cursor_y + sh + 1 <= self.height,
            "sprite atlas overflow ({}x{}) at ({}, {})",
            w,
            h,
            self.cursor_x,
            self.cursor_y
        );

        let dst_x = self.cursor_x;
        let dst_y = self.cursor_y;
        for row in 0..sh {
            let src_start = (row * sw) as usize;
            let dst_start = ((dst_y + row) * self.width + dst_x) as usize;
            self.pixels[dst_start..dst_start + sw as usize]
                .copy_from_slice(&data[src_start..src_start + sw as usize]);
        }

        self.cursor_x += sw + 1;
        if sh > self.shelf_h {
            self.shelf_h = sh;
        }

        let wf = self.width as f32;
        let hf = self.height as f32;
        AtlasRegion {
            u0: (dst_x as f32) / wf,
            v0: (dst_y as f32) / hf,
            u1: ((dst_x + sw) as f32) / wf,
            v1: ((dst_y + sh) as f32) / hf,
            width: w,
            height: h,
        }
    }

    pub fn insert_sprite(&mut self, spr: &Sprite) -> AtlasRegion {
        self.insert(spr.width, spr.height, &spr.pixels)
    }
}
