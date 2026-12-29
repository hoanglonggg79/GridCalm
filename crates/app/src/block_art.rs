//! Classic: nạp texture một lần, tự vẽ lại nếu thiếu PNG.
use crate::media::Textures;
use crate::theme;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use gridcalm_core::piece::ColorId;

/// Resource giữ handle texture Classic cho bàn, khay và các khối màu.
#[derive(Resource, Clone)]
pub struct BlockArt {
    blocks: [Handle<Image>; 7],
    pub empty: Handle<Image>,
    pub backdrop: Handle<Image>,
    pub board: Handle<Image>,
    pub tray: Handle<Image>,
    pub crown: Handle<Image>,
    pub rim: Handle<Image>,
    pub flash: Handle<Image>,
    pub card: Handle<Image>,
}

impl BlockArt {
    /// Texture theo `ColorId` (1..=7 ↔ 7 màu catalog).
    pub fn block(&self, color: ColorId) -> Handle<Image> {
        let idx = color_index(color);
        self.blocks[idx].clone()
    }
}

/// Chỉ số mảng 0..7 của `ColorId` (không phải giá trị lưu trên bàn 1..=7).
pub fn color_index(color: ColorId) -> usize {
    (color.as_u8() as usize).saturating_sub(1).min(6)
}

pub fn load(images: &mut Textures) -> BlockArt {
    BlockArt {
        blocks: ColorId::ALL.map(|id| {
            let name = format!("block_{}", id.as_u8());
            images.load(&name, || make_block_image(id))
        }),
        empty: images.load("empty", make_empty_cell_image),
        backdrop: images.dynamic(texture(256, |x, y| {
            // Hai quầng sáng chéo nhau, giữ vùng quanh bàn tối để nổi khối.
            let glow = |cx: f32, cy: f32| {
                (1. - ((x - cx) / 205.).powi(2) - ((y - cy) / 205.).powi(2))
                    .max(0.)
                    .powi(2)
            };
            let blue = glow(35., 0.);
            let teal = glow(225., 256.);
            (
                [
                    (20. + 36. * blue) as u8,
                    (32. + 54. * blue + 62. * teal) as u8,
                    (77. + 92. * blue + 48. * teal) as u8,
                ],
                1.,
            )
        })),
        board: images.load("board", || panel(512, [13, 21, 49], 18.0)),
        tray: images.load("tray", || panel(192, [37, 60, 107], 21.0)),
        card: images.load("card", || panel(256, [30, 46, 87], 18.0)),
        crown: images.load("crown", crown),
        rim: images.load("rim", || {
            texture(96, |x, y| {
                let d = rounded(x, y, 48., 11.);
                ([255; 3], cov(d) * cov(-d - 3.5))
            })
        }),
        flash: images.load("flash", || {
            texture(96, |x, y| ([255; 3], cov(rounded(x, y, 48., 9.))))
        }),
    }
}

fn texture(size: u32, pixel: impl Fn(f32, f32) -> ([u8; 3], f32)) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (rgb, alpha) = pixel(x as f32 + 0.5, y as f32 + 0.5);
            data.extend(rgb);
            data.push((alpha * 255.).round() as u8);
        }
    }
    into_image(size, size, data)
}

fn rounded(x: f32, y: f32, half: f32, r: f32) -> f32 {
    sd_rounded_rect(x, y, half, half, half, half, r)
}

#[inline]
fn sd_rounded_rect(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    let out = qx.max(0.0).hypot(qy.max(0.0));
    let inn = qx.max(qy).min(0.0);
    out + inn - r
}

#[inline]
fn cov(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

fn into_image(w: u32, h: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn make_block_image(color: ColorId) -> Image {
    let base = theme::block_color(color).to_srgba();
    texture(96, |x, y| {
        let d = rounded(x, y, 48., 9.);
        // Bốn mặt vát riêng biệt quanh mặt trên bóng, ánh sáng từ góc trái.
        let edge = x.min(y).min(96. - x).min(96. - y);
        let light = if edge < 10. {
            if edge == y {
                0.54
            } else if edge == x {
                0.30
            } else if edge == 96. - y {
                -0.36
            } else {
                -0.23
            }
        } else {
            let sheen = cov(sd_rounded_rect(x, y, 48., 29., 36., 17., 6.));
            let inset = cov(sd_rounded_rect(x, y, 48., 48., 21., 21., 5.));
            0.12 - 0.20 * y / 96. + 0.14 * sheen - 0.10 * inset
        };
        let rgb = [base.red, base.green, base.blue].map(|c| {
            let v = if light >= 0. {
                c + (1. - c) * light
            } else {
                c * (1. + light)
            };
            (v * 255.).round() as u8
        });
        (rgb, cov(d))
    })
}

fn make_empty_cell_image() -> Image {
    texture(96, |x, y| {
        let d = rounded(x, y, 48., 7.);
        let rgb = if d > -2. && y < 48. {
            [22, 34, 64]
        } else {
            [27, 40, 72]
        };
        (rgb, cov(d))
    })
}

fn panel(size: u32, color: [u8; 3], radius: f32) -> Image {
    texture(size, |x, y| {
        let d = rounded(x, y, size as f32 / 2., radius);
        let t = y / size as f32;
        let light = if d > -2.5 {
            58. - 44. * t
        } else if d > -6. && t > 0.94 {
            -12.
        } else {
            12. * (1. - t).powi(2)
        };
        let rgb = color.map(|c| (c as f32 + light) as u8);
        (rgb, cov(d))
    })
}

fn crown() -> Image {
    texture(96, |x, y| {
        let dx = (x - 48.).abs();
        let top = (10. + dx * 1.55).min(25. + (42. - dx) * 0.95);
        let body = cov((top - y).max(y - 69.).max(dx + 0.18 * (y - 25.) - 42.));
        let band = cov(sd_rounded_rect(x, y, 48., 78., 34., 5., 3.));
        let dot = cov(dx.hypot(y - 10.) - 6.).max(cov((dx - 42.).hypot(y - 24.) - 5.5));
        ([255, (245. - y * 0.95) as u8, 49], body.max(band).max(dot))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_data(img: &Image) -> &Vec<u8> {
        img.data.as_ref().expect("texture phải có dữ liệu pixel")
    }

    fn alpha_at(img: &Image, x: u32, y: u32, w: u32) -> u8 {
        image_data(img)[((y * w + x) * 4 + 3) as usize]
    }

    #[test]
    fn color_index_covers_all_seven_colors_uniquely() {
        let mut seen = [false; 7];
        for c in ColorId::ALL {
            let i = color_index(c);
            assert!(i < 7);
            assert!(!seen[i], "ColorId {c:?} trùng chỉ số {i}");
            seen[i] = true;
        }
        assert!(seen.iter().all(|&v| v));
    }

    #[test]
    fn block_image_round_corners_and_opaque_center() {
        let img = make_block_image(ColorId::Blue);
        let data = image_data(&img);
        assert_eq!(data.len(), 96 * 96 * 4);
        assert_eq!(alpha_at(&img, 48, 48, 96), 255, "tâm khối phải đục");
        assert_eq!(alpha_at(&img, 0, 0, 96), 0, "góc ngoài bo phải trong suốt");
    }

    #[test]
    fn block_textures_are_deterministic_and_distinct_per_color() {
        let a = make_block_image(ColorId::Red);
        let b = make_block_image(ColorId::Red);
        assert_eq!(image_data(&a), image_data(&b), "cùng màu phải cùng pixel");
        let c = make_block_image(ColorId::Green);
        assert_ne!(image_data(&a), image_data(&c), "khác màu phải khác pixel");
    }

    #[test]
    fn bevel_light_comes_from_upper_left() {
        let img = make_block_image(ColorId::Blue);
        let red = |x: usize, y: usize| image_data(&img)[4 * (96 * y + x)];
        assert!(red(48, 4) > red(48, 48) && red(48, 48) > red(48, 92));
        assert!(red(4, 48) > red(92, 48));
    }

    #[test]
    fn empty_cell_is_darker_than_colored_block() {
        let empty = make_empty_cell_image();
        let block = make_block_image(ColorId::Yellow);
        let e = image_data(&empty);
        let b = image_data(&block);
        let mid = ((48 * 96 + 48) * 4) as usize;
        let sum_e = e[mid] as u32 + e[mid + 1] as u32 + e[mid + 2] as u32;
        let sum_b = b[mid] as u32 + b[mid + 1] as u32 + b[mid + 2] as u32;
        assert!(sum_e < sum_b, "hốc trống phải tối hơn khối vàng");
    }

    #[test]
    fn panel_image_has_opaque_center_and_transparent_corner() {
        let img = panel(64, [13, 21, 49], 10.0);
        assert_eq!(alpha_at(&img, 32, 32, 64), 255);
        assert_eq!(alpha_at(&img, 0, 0, 64), 0);
    }
}
