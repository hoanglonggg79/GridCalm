//! Procedural art & animation cho Menu chính:
//! - Nền gradient dọc nội suy màu trong hệ **HSL** (đường cung ngắn nhất,
//!   smoothstep easing, 12 s/chu kỳ) — luôn tươi, không pha nâu bùn.
//! - Texture nút khối 3D bo tròn + bóng đổ + highlight bóng (glossy).
//! - Icon trắng vẽ bằng SDF chống răng cưa (KHÔNG dùng emoji Unicode — D-024):
//!   vô cực (`Classic`), bánh răng (`Setting`), mũi tên thoát (`Exit`).

use crate::media::Textures;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;

/// Thời gian chuyển từ cặp palette A sang cặp palette B (giây) — dải 8–15 s.
pub const PALETTE_CYCLE_SECS: f32 = 12.0;

/// Độ phân giải dọc của ảnh gradient nền (1 × GRADIENT_HEIGHT).
const GRADIENT_HEIGHT: usize = 128;

/// Màu biểu diễn trong hệ HSL: `h ∈ [0, 360)`, `s ∈ [0, 1]`, `l ∈ [0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsl {
    pub h: f32,
    pub s: f32,
    pub l: f32,
}

impl Hsl {
    pub const fn new(h: f32, s: f32, l: f32) -> Self {
        Self { h, s, l }
    }
}

/// Cặp màu gradient `(top, bottom)`: `top` đậm hơn, `bottom` sáng dần xuống dưới.
#[derive(Clone, Copy, Debug)]
pub struct GradientPair {
    pub top: Hsl,
    pub bottom: Hsl,
}

/// Danh sách bảng màu dịu — góc hue chỉ xoay nhẹ quanh dải lam → lục lam → chàm → tím
/// để màu luôn tươi và thư giãn, tuyệt đối không băng qua đỏ-xanh lá gây nâu bùn.
pub const MENU_PALETTES: [GradientPair; 5] = [
    // Deep Cobalt → Bright Azure
    GradientPair {
        top: Hsl::new(220.0, 0.78, 0.31),
        bottom: Hsl::new(206.0, 0.88, 0.56),
    },
    // Deep Ocean → Sky Cyan
    GradientPair {
        top: Hsl::new(198.0, 0.74, 0.30),
        bottom: Hsl::new(186.0, 0.82, 0.54),
    },
    // Deep Indigo → Bright Periwinkle
    GradientPair {
        top: Hsl::new(236.0, 0.70, 0.33),
        bottom: Hsl::new(222.0, 0.80, 0.57),
    },
    // Deep Royal Violet → Soft Lavender-Blue
    GradientPair {
        top: Hsl::new(256.0, 0.64, 0.34),
        bottom: Hsl::new(238.0, 0.75, 0.58),
    },
    // Deep Sapphire → Clear Pool Blue
    GradientPair {
        top: Hsl::new(210.0, 0.78, 0.31),
        bottom: Hsl::new(196.0, 0.86, 0.55),
    },
];

/// Smoothstep easing `3t² - 2t³` (đầu/cuối chậm mượt).
#[inline]
pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Nội suy góc hue theo đường cung ngắn nhất trong `[0, 360)`.
#[inline]
pub fn lerp_hue(a: f32, b: f32, t: f32) -> f32 {
    let mut delta = (b - a).rem_euclid(360.0);
    if delta > 180.0 {
        delta -= 360.0;
    }
    (a + delta * t).rem_euclid(360.0)
}

/// Nội suy hai màu trong hệ HSL (giữ tươi S & L, chỉ xoay nhẹ góc màu H).
#[inline]
pub fn lerp_hsl(a: Hsl, b: Hsl, t: f32) -> Hsl {
    Hsl {
        h: lerp_hue(a.h, b.h, t),
        s: a.s + (b.s - a.s) * t,
        l: a.l + (b.l - a.l) * t,
    }
}

/// Chuyển HSL (`h ∈ [0, 360)`, `s, l ∈ [0, 1]`) sang RGB tuyến tính `[0, 1]`.
pub fn hsl_to_rgb(c: Hsl) -> [f32; 3] {
    let h = c.h.rem_euclid(360.0);
    let s = c.s.clamp(0.0, 1.0);
    let l = c.l.clamp(0.0, 1.0);
    let chroma = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = chroma * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - chroma * 0.5;
    let (r, g, b) = match h {
        h if h < 60.0 => (chroma, x, 0.0),
        h if h < 120.0 => (x, chroma, 0.0),
        h if h < 180.0 => (0.0, chroma, x),
        h if h < 240.0 => (0.0, x, chroma),
        h if h < 300.0 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    [r + m, g + m, b + m]
}

/// Lấy cặp `(top, bottom)` tại thời điểm `elapsed_secs`.
pub fn sample_gradient_pair(elapsed_secs: f32) -> GradientPair {
    let count = MENU_PALETTES.len();
    let phase = (elapsed_secs / PALETTE_CYCLE_SECS).rem_euclid(count as f32);
    let idx = phase.floor() as usize % count;
    let next = (idx + 1) % count;
    let t = smoothstep(phase.fract());
    let a = MENU_PALETTES[idx];
    let b = MENU_PALETTES[next];
    GradientPair {
        top: lerp_hsl(a.top, b.top, t),
        bottom: lerp_hsl(a.bottom, b.bottom, t),
    }
}

/// Màu phụ đề (nhạt hơn nền, hơi xanh sáng dịu).
pub fn subtitle_color(pair: GradientPair) -> Color {
    let c = Hsl::new(
        lerp_hue(pair.top.h, pair.bottom.h, 0.5),
        (pair.bottom.s * 0.65).clamp(0.0, 1.0),
        0.83,
    );
    let [r, g, b] = hsl_to_rgb(c);
    Color::srgb(r, g, b)
}

/// Tạo `Image` `1 × GRADIENT_HEIGHT` để cập nhật mượt mỗi frame.
pub fn create_gradient_image() -> Image {
    let mut data = vec![0u8; GRADIENT_HEIGHT * 4];
    fill_gradient_bytes(&mut data, sample_gradient_pair(0.0));
    Image::new(
        Extent3d {
            width: 1,
            height: GRADIENT_HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Ghi lại pixel cho gradient dọc: hàng 0 là **đỉnh** (đậm), hàng cuối là **đáy** (sáng).
pub fn fill_gradient_bytes(data: &mut [u8], pair: GradientPair) {
    let max_y = (GRADIENT_HEIGHT - 1) as f32;
    for y in 0..GRADIENT_HEIGHT {
        // Thêm slight ease nhẹ cho dải chuyển mềm mại, đậm trên → sáng dưới.
        let t = y as f32 / max_y;
        let curved = t.powf(0.92);
        let col = lerp_hsl(pair.top, pair.bottom, curved);
        let [r, g, b] = hsl_to_rgb(col);
        let i = y * 4;
        data[i] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        data[i + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        data[i + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        data[i + 3] = 255;
    }
}

/// Resource giữ handle ảnh gradient và đồng hồ nội suy.
#[derive(Resource)]
pub struct MenuGradientRes {
    pub image: Handle<Image>,
    pub elapsed: f32,
}

/// Resource giữ handle texture nút 3D + icon trắng cho Menu.
#[derive(Resource)]
pub struct MenuArtAssets {
    pub btn_classic: Handle<Image>,
    pub btn_setting: Handle<Image>,
    pub btn_exit: Handle<Image>,
    pub btn_small: Handle<Image>,
    pub provider_google: Handle<Image>,
    pub provider_discord: Handle<Image>,
    pub icon_infinity: Handle<Image>,
    pub icon_gear: Handle<Image>,
    pub icon_exit: Handle<Image>,
    pub youtube: Handle<Image>,
    pub discord: Handle<Image>,
}

pub fn load_menu_assets(images: &mut Textures) -> (MenuGradientRes, MenuArtAssets) {
    let grad = MenuGradientRes {
        image: images.dynamic(create_gradient_image()),
        elapsed: 0.0,
    };

    let art = MenuArtAssets {
        btn_classic: images.load("btn_classic", || {
            make_button_texture(440, 116, [14, 198, 162], [7, 134, 112], 24.0, 10.0, 255)
        }),
        btn_setting: images.load("btn_setting", || {
            make_button_texture(440, 116, [255, 164, 24], [196, 108, 6], 24.0, 10.0, 255)
        }),
        btn_exit: images.load("btn_exit", || {
            make_button_texture(220, 68, [40, 74, 134], [22, 44, 86], 16.0, 6.0, 235)
        }),
        btn_small: images.load("btn_small", || {
            make_button_texture(180, 68, [52, 130, 232], [26, 82, 168], 16.0, 6.0, 255)
        }),
        provider_google: images.dynamic(make_button_texture(
            520,
            76,
            [248, 250, 255],
            [205, 216, 236],
            16.,
            6.,
            255,
        )),
        provider_discord: images.dynamic(make_button_texture(
            520,
            76,
            [113, 123, 255],
            [67, 72, 190],
            16.,
            6.,
            255,
        )),
        icon_infinity: images.load("icon_infinity", || make_infinity_icon(96)),
        icon_gear: images.load("icon_gear", || make_gear_icon(96)),
        icon_exit: images.load("icon_exit", || make_exit_icon(64)),
        youtube: images.load("youtube", || social_icon(false)),
        discord: images.load("discord", || social_icon(true)),
    };
    (grad, art)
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
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

#[inline]
fn cov(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

#[inline]
fn blend_over(dst: &mut [f32; 4], src: [f32; 4]) {
    let sa = src[3];
    let da = dst[3];
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-6 {
        *dst = [0.0; 4];
        return;
    }
    for i in 0..3 {
        dst[i] = (src[i] * sa + dst[i] * da * (1.0 - sa)) / out_a;
    }
    dst[3] = out_a;
}

/// Tạo texture nút khối 3D bo tròn: drop shadow, cạnh dưới 3D, mặt chính có
/// dải sáng dọc, glossy highlight ở mép trên.
fn make_button_texture(
    w: u32,
    h: u32,
    face: [u8; 3],
    lip: [u8; 3],
    radius: f32,
    depth: f32,
    alpha_max: u8,
) -> Image {
    let wf = w as f32;
    let hf = h as f32;
    let a_scale = alpha_max as f32 / 255.0;
    let mut data = vec![0u8; (w * h * 4) as usize];

    let cx = wf * 0.5;
    let hw = wf * 0.5 - 4.0;
    let hh = (hf - depth - 8.0) * 0.5;
    let face_cy = 4.0 + hh;
    let lip_cy = face_cy + depth;
    let shadow_cy = lip_cy + 4.0;

    for y in 0..h {
        let py = y as f32 + 0.5;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let mut out = [0.0f32; 4];

            // Bóng đổ mềm dưới cùng.
            let d_shadow = sd_rounded_rect(px, py, cx, shadow_cy, hw - 1.0, hh, radius);
            let a_shadow = cov(d_shadow - 1.0) * 0.28 * a_scale;
            if a_shadow > 0.0 {
                blend_over(&mut out, [0.02, 0.05, 0.12, a_shadow]);
            }

            // Cạnh 3D phía dưới.
            let d_lip = sd_rounded_rect(px, py, cx, lip_cy, hw, hh, radius);
            let a_lip = cov(d_lip) * a_scale;
            if a_lip > 0.0 {
                blend_over(
                    &mut out,
                    [
                        lip[0] as f32 / 255.0,
                        lip[1] as f32 / 255.0,
                        lip[2] as f32 / 255.0,
                        a_lip,
                    ],
                );
            }

            // Mặt chính bo tròn với gradient sáng nhẹ từ trên xuống.
            let d_face = sd_rounded_rect(px, py, cx, face_cy, hw, hh, radius);
            let a_face = cov(d_face) * a_scale;
            if a_face > 0.0 {
                let v = ((py - (face_cy - hh)) / (hh * 2.0)).clamp(0.0, 1.0);
                let sheen = 1.08 - 0.16 * v;
                let fr = (face[0] as f32 / 255.0 * sheen).clamp(0.0, 1.0);
                let fg = (face[1] as f32 / 255.0 * sheen).clamp(0.0, 1.0);
                let fb = (face[2] as f32 / 255.0 * sheen).clamp(0.0, 1.0);
                blend_over(&mut out, [fr, fg, fb, a_face]);

                // Glossy highlight band ở nửa trên.
                let gloss_hh = hh * 0.40;
                let gloss_cy = face_cy - hh + gloss_hh + 5.0;
                let d_gloss = sd_rounded_rect(
                    px,
                    py,
                    cx,
                    gloss_cy,
                    hw - 10.0,
                    gloss_hh,
                    (radius - 6.0).max(6.0),
                );
                let a_gloss = cov(d_gloss) * (1.0 - (v * 1.9).clamp(0.0, 1.0)) * 0.30 * a_face;
                if a_gloss > 0.0 {
                    blend_over(&mut out, [1.0, 1.0, 1.0, a_gloss]);
                }

                // Viền sáng mảnh mép trong trên cùng.
                if d_face > -2.5 && py < face_cy - hh * 0.1 {
                    let rim = 0.28 * a_face;
                    blend_over(&mut out, [1.0, 1.0, 1.0, rim]);
                }
            }

            let idx = ((y * w + x) * 4) as usize;
            data[idx] = (out[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            data[idx + 1] = (out[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            data[idx + 2] = (out[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            data[idx + 3] = (out[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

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

/// Icon vô cực trắng `∞` (Classic Endless).
fn make_infinity_icon(size: u32) -> Image {
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let offset_x = s * 0.205;
    let ring_r = s * 0.195;
    let stroke = s * 0.068;
    let mut data = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        let py = y as f32 + 0.5;
        for x in 0..size {
            let px = x as f32 + 0.5;
            let dl = ((px - (cx - offset_x)).hypot(py - cy) - ring_r).abs() - stroke;
            let dr = ((px - (cx + offset_x)).hypot(py - cy) - ring_r).abs() - stroke;
            let a = cov(dl.min(dr));
            let idx = ((y * size + x) * 4) as usize;
            data[idx] = 255;
            data[idx + 1] = 255;
            data[idx + 2] = 255;
            data[idx + 3] = (a * 255.0).round() as u8;
        }
    }

    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Icon bánh răng trắng 8 răng (`Setting`).
fn make_gear_icon(size: u32) -> Image {
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let outer_r = s * 0.34;
    let hole_r = s * 0.15;
    let teeth = 8.0;
    let mut data = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        let py = y as f32 + 0.5;
        for x in 0..size {
            let px = x as f32 + 0.5;
            let dx = px - cx;
            let dy = py - cy;
            let dist = dx.hypot(dy);
            let angle = dy.atan2(dx);
            let wave = (angle * teeth).cos();
            let tooth_r = outer_r + (wave * 2.2).clamp(-0.6, 1.0) * (s * 0.085);
            let d_outer = dist - tooth_r;
            let d_hole = hole_r - dist;
            let a = cov(d_outer.max(d_hole));
            let idx = ((y * size + x) * 4) as usize;
            data[idx] = 255;
            data[idx + 1] = 255;
            data[idx + 2] = 255;
            data[idx + 3] = (a * 255.0).round() as u8;
        }
    }

    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Hai biểu tượng cộng đồng, vẽ một lần khi khởi động.
fn social_icon(discord: bool) -> Image {
    let mut data = Vec::with_capacity(96 * 96 * 4);
    for row in 0..96 {
        for col in 0..96 {
            let x = col as f32 - 47.5;
            let y = row as f32 - 47.5;
            let (bg, mark) = if discord {
                // Tay cầm trắng với hai mắt và hai rãnh đối xứng.
                let u = x.abs();
                let eye = ((u - 11.) * 1.15).hypot(y - 2.) - 5.;
                let top = -18. - 0.32 * u.min(17.);
                let edge = 32. - 0.012 * (y - 10.).powi(2);
                let bottom = 16. + (u - 12.).clamp(0., 7.) - 0.7 * (u - 21.).max(0.);
                let notch = sd_segment(u, y, 13., 16., 22., 12.) - 1.3;
                (
                    [88, 101, 242],
                    (top - y)
                        .max(y - bottom)
                        .max(u - edge)
                        .max(-eye)
                        .max(-notch),
                )
            } else {
                ([235, 30, 45], (-11. - x).max(y.abs() - (17. - x) * 0.59))
            };
            let alpha = cov(sd_rounded_rect(
                x,
                y,
                0.,
                0.,
                46.,
                if discord { 45. } else { 34. },
                16.,
            ));
            for c in bg {
                data.push((c as f32 + (255. - c as f32) * cov(mark)) as u8);
            }
            data.push((255. * alpha) as u8);
        }
    }
    Image::new(
        Extent3d {
            width: 96,
            height: 96,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Khung cửa và mũi tên cho nút Thoát.
fn make_exit_icon(size: u32) -> Image {
    let s = size as f32;
    let thick = s * 0.055;
    let mut data = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        let py = y as f32 + 0.5;
        for x in 0..size {
            let px = x as f32 + 0.5;
            // Khung cửa chữ U bên trái.
            let left = sd_segment(px, py, s * 0.22, s * 0.20, s * 0.22, s * 0.80);
            let top = sd_segment(px, py, s * 0.22, s * 0.20, s * 0.50, s * 0.20);
            let bot = sd_segment(px, py, s * 0.22, s * 0.80, s * 0.50, s * 0.80);
            // Mũi tên hướng ra bên phải.
            let shaft = sd_segment(px, py, s * 0.42, s * 0.50, s * 0.80, s * 0.50);
            let head_u = sd_segment(px, py, s * 0.66, s * 0.34, s * 0.82, s * 0.50);
            let head_d = sd_segment(px, py, s * 0.66, s * 0.66, s * 0.82, s * 0.50);
            let d = left.min(top).min(bot).min(shaft).min(head_u).min(head_d) - thick;
            let a = cov(d);
            let idx = ((y * size + x) * 4) as usize;
            data[idx] = 255;
            data[idx + 1] = 255;
            data[idx + 2] = 255;
            data[idx + 3] = (a * 255.0).round() as u8;
        }
    }

    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Dữ liệu cho từng chữ cái 3D của logo `GRIDCALM`: màu riêng (cam, xanh dương
/// nhạt, đỏ, vàng, tím), góc nghiêng nhẹ và độ nhấp nhô (offset y).
pub struct LogoLetterSpec {
    pub ch: &'static str,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub tilt_deg: f32,
    pub color: [u8; 3],
    pub phase: f32,
}

/// 2 hàng chữ khối đồ chơi 3D (cụm logo căn giữa canvas tối thiểu, đúng trên
/// cửa sổ PC mọi tỉ lệ vì `AutoMin` chỉ mở rộng vùng nền hai bên):
/// - Hàng trên: `G R I D`
/// - Hàng dưới: `C A L M`
pub const LOGO_LETTERS: [LogoLetterSpec; 8] = [
    LogoLetterSpec {
        ch: "G",
        x: -200.0,
        y: 448.0,
        size: 138.0,
        tilt_deg: 6.0,
        color: [255, 146, 22], // cam
        phase: 0.0,
    },
    LogoLetterSpec {
        ch: "R",
        x: -68.0,
        y: 462.0,
        size: 138.0,
        tilt_deg: -4.5,
        color: [48, 186, 255], // xanh dương nhạt
        phase: 0.7,
    },
    LogoLetterSpec {
        ch: "I",
        x: 42.0,
        y: 454.0,
        size: 138.0,
        tilt_deg: 4.0,
        color: [246, 68, 66], // đỏ
        phase: 1.4,
    },
    LogoLetterSpec {
        ch: "D",
        x: 162.0,
        y: 444.0,
        size: 138.0,
        tilt_deg: -5.5,
        color: [255, 206, 26], // vàng
        phase: 2.1,
    },
    LogoLetterSpec {
        ch: "C",
        x: -186.0,
        y: 318.0,
        size: 122.0,
        tilt_deg: -5.0,
        color: [174, 92, 248], // tím
        phase: 2.8,
    },
    LogoLetterSpec {
        ch: "A",
        x: -66.0,
        y: 306.0,
        size: 122.0,
        tilt_deg: 5.5,
        color: [255, 152, 28], // cam
        phase: 3.5,
    },
    LogoLetterSpec {
        ch: "L",
        x: 56.0,
        y: 316.0,
        size: 122.0,
        tilt_deg: -4.0,
        color: [56, 200, 255], // xanh dương nhạt
        phase: 4.2,
    },
    LogoLetterSpec {
        ch: "M",
        x: 178.0,
        y: 308.0,
        size: 122.0,
        tilt_deg: 4.8,
        color: [248, 76, 86], // đỏ
        phase: 4.9,
    },
];

/// Làm tối màu RGB theo hệ số `k ∈ (0, 1]` để tạo độ dày 3D / bóng đổ.
pub fn darken_rgb(c: [u8; 3], k: f32) -> Color {
    Color::srgb(
        (c[0] as f32 / 255.0 * k).clamp(0.0, 1.0),
        (c[1] as f32 / 255.0 * k).clamp(0.0, 1.0),
        (c[2] as f32 / 255.0 * k).clamp(0.0, 1.0),
    )
}

/// Làm sáng màu RGB theo hướng trắng (`amount ∈ [0, 1]`) cho glossy highlight.
pub fn highlight_rgb(c: [u8; 3], amount: f32, alpha: f32) -> Color {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    Color::srgba(
        r + (1.0 - r) * amount,
        g + (1.0 - g) * amount,
        b + (1.0 - b) * amount,
        alpha,
    )
}

/// Tính góc nghiêng nhấp nhô nhẹ theo thời gian (giữ trong radian).
#[inline]
pub fn logo_bob_offset(phase: f32, elapsed: f32) -> (f32, f32) {
    let dy = (elapsed * 1.4 + phase).sin() * 5.0;
    let dr = (elapsed * 1.0 + phase * 1.3).cos() * (1.2 * PI / 180.0);
    (dy, dr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lerp_hue_takes_shortest_arc() {
        assert!((lerp_hue(350.0, 10.0, 0.5) - 0.0).abs() < 1e-4);
        assert!((lerp_hue(10.0, 350.0, 0.5) - 0.0).abs() < 1e-4);
        assert!((lerp_hue(200.0, 240.0, 0.5) - 220.0).abs() < 1e-4);
    }

    #[test]
    fn smoothstep_bounds_and_midpoint() {
        assert_eq!(smoothstep(-1.0), 0.0);
        assert_eq!(smoothstep(0.0), 0.0);
        assert_eq!(smoothstep(0.5), 0.5);
        assert_eq!(smoothstep(1.0), 1.0);
        assert_eq!(smoothstep(2.0), 1.0);
    }

    #[test]
    fn hsl_to_rgb_primary_and_gray() {
        let red = hsl_to_rgb(Hsl::new(0.0, 1.0, 0.5));
        assert!((red[0] - 1.0).abs() < 1e-4 && red[1] < 1e-4 && red[2] < 1e-4);
        let gray = hsl_to_rgb(Hsl::new(120.0, 0.0, 0.5));
        assert!((gray[0] - 0.5).abs() < 1e-4 && (gray[1] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn gradient_top_is_darker_than_bottom_and_stays_calm() {
        for sample in [0.0, 6.0, 12.0, 25.0, 59.0] {
            let pair = sample_gradient_pair(sample);
            assert!(
                pair.top.l < pair.bottom.l,
                "t={sample}: top phải đậm hơn bottom"
            );
            assert!(
                pair.top.h >= 170.0 && pair.top.h <= 270.0,
                "t={sample}: hue {} nằm ngoài dải dịu",
                pair.top.h
            );
        }
    }

    #[test]
    fn palette_cycle_is_between_8_and_15_seconds() {
        assert!((8.0..=15.0).contains(&PALETTE_CYCLE_SECS));
    }
}
