//! Offscreen rendering of the same egui geometry used by the editor.
//! Rasterize premultiplied texture samples over the paper color.
use super::*;
use epaint::{Primitive, Vertex};
use std::collections::HashMap;

pub struct Renderer {
    ctx: Context,
    handles: BTreeMap<usize, TextureHandle>,
    textures: HashMap<TextureId, Arc<ColorImage>>,
}

impl Renderer {
    pub fn new(d: &Deck, assets: &[Arc<files::Asset>]) -> Result<Self, String> {
        let ctx = Context::default();
        setup(&ctx);
        let mut handles = BTreeMap::new();
        for a in assets {
            handles.insert(a.id, a.texture(&ctx)?);
        }
        let mut renderer = Self {
            ctx,
            handles,
            textures: HashMap::new(),
        };
        let mut initial = renderer.ctx.run_ui(RawInput::default(), |ui| {
            resources::sync_fonts(ui.ctx(), &d.fonts)
        });
        renderer.upload(&mut initial);
        Ok(renderer)
    }
    fn upload(&mut self, out: &mut FullOutput) {
        for (id, changes) in out.textures_delta.set.drain() {
            for change in changes {
                let ImageData::Color(image) = change.image;
                if let Some([x, y]) = change.pos {
                    let dst = Arc::make_mut(self.textures.get_mut(&id).expect("initialized atlas"));
                    for (i, row) in image.pixels.chunks_exact(image.size[0]).enumerate() {
                        let start = (y + i) * dst.size[0] + x;
                        dst.pixels[start..start + row.len()].copy_from_slice(row);
                    }
                } else {
                    self.textures.insert(id, image);
                }
            }
        }
    }
    pub fn render(
        &mut self,
        d: &Deck,
        n: usize,
        back: bool,
        dpi: u32,
    ) -> Result<image::RgbImage, String> {
        let [w, h] = d.size_mm.map(|mm| (mm * dpi as f32 / 25.4).round() as u32);
        if w == 0 || h == 0 || w as u64 * h as u64 > 80_000_000 {
            return Err("Reduce export resolution or card dimensions.".into());
        }
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32));
        let mut out = self.ctx.run_ui(
            RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ui| {
                paint::card(ui.painter(), rect, d, n, back, &self.handles, None);
            },
        );
        self.upload(&mut out);
        let mut result = image::RgbImage::from_pixel(w, h, image::Rgb([255; 3]));
        for item in self.ctx.tessellate(out.shapes, out.pixels_per_point) {
            let Primitive::Mesh(mesh) = item.primitive else {
                continue;
            };
            let clip = item.clip_rect.intersect(rect);
            if let Some(tex) = self.textures.get(&mesh.texture_id) {
                for face in mesh.indices.as_chunks::<3>().0 {
                    triangle(
                        &mut result,
                        clip,
                        tex,
                        face.map(|i| mesh.vertices[i as usize]),
                    );
                }
            } else {
                out.textures_delta.clear();
                return Err("Missing export texture".into());
            }
        }
        for id in out.textures_delta.free.drain() {
            self.textures.remove(&id);
        }
        Ok(result)
    }
}
fn edge(a: Pos2, b: Pos2) -> (f32, f32, f32, bool) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    (
        -dy,
        dx,
        a.x * b.y - b.x * a.y,
        dy < 0. || (dy == 0. && dx > 0.),
    )
}
fn sample(tex: &ColorImage, uv: Pos2) -> [f32; 4] {
    let [w, h] = tex.size;
    let x = (uv.x * w as f32 - 0.5).clamp(0., (w - 1) as f32);
    let y = (uv.y * h as f32 - 0.5).clamp(0., (h - 1) as f32);
    let (ix, iy) = (x as usize, y as usize);
    let (fx, fy) = (x.fract(), y.fract());
    let row = |r: usize| {
        let a = tex.pixels[r * w + ix].to_array();
        let b = tex.pixels[r * w + (ix + 1).min(w - 1)].to_array();
        std::array::from_fn::<_, 4, _>(|i| a[i] as f32 * (1. - fx) + b[i] as f32 * fx)
    };
    let a = row(iy);
    let b = row((iy + 1).min(h - 1));
    std::array::from_fn(|i| a[i] * (1. - fy) + b[i] * fy)
}
fn triangle(dst: &mut image::RgbImage, clip: Rect, texture: &ColorImage, mut v: [Vertex; 3]) {
    // Use a consistent winding and the top-left rule for shared edges.
    let [a, b, c] = v.map(|v| v.pos);
    let mut area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if area.abs() < 1e-6 {
        return;
    }
    if area < 0. {
        v.swap(1, 2);
        area = -area;
    }
    let [a, b, c] = v.map(|v| v.pos);
    let bounds = Rect::from_min_max(a.min(b).min(c), a.max(b).max(c)).intersect(clip);
    if !bounds.is_positive() {
        return;
    }
    let edges = [edge(b, c), edge(c, a), edge(a, b)];
    let colors = v.map(|v| v.color.to_array().map(f32::from));
    let plain = v.iter().all(|p| p.uv == Pos2::ZERO);
    for y in bounds.top().round() as u32..bounds.bottom().round() as u32 {
        for x in bounds.left().round() as u32..bounds.right().round() as u32 {
            let weights =
                edges.map(|(dx, dy, k, _)| dx * (x as f32 + 0.5) + dy * (y as f32 + 0.5) + k);
            if (0..3).any(|i| weights[i] < 0. || (weights[i] == 0. && !edges[i].3)) {
                continue;
            }
            let [u, v1, w] = weights.map(|k| k / area);
            let tex = if plain {
                [255.; 4]
            } else {
                sample(
                    texture,
                    pos2(
                        u * v[0].uv.x + v1 * v[1].uv.x + w * v[2].uv.x,
                        u * v[0].uv.y + v1 * v[1].uv.y + w * v[2].uv.y,
                    ),
                )
            };
            let src = |i: usize| {
                tex[i] * (u * colors[0][i] + v1 * colors[1][i] + w * colors[2][i]) / 255.
            };
            let pixel = dst.get_pixel_mut(x, y);
            let alpha = 1. - src(3) / 255.;
            for i in 0..3 {
                pixel[i] = (src(i) + alpha * pixel[i] as f32).round() as u8;
            }
        }
    }
}
