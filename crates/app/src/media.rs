//! Tài nguyên portable luôn đi cùng EXE, không phụ thuộc thư mục làm việc.
use bevy::prelude::*;
use std::path::PathBuf;

fn portable_root() -> PathBuf {
    std::env::current_exe().unwrap().with_file_name("assets")
}

pub fn asset_root() -> PathBuf {
    let root = portable_root();
    #[cfg(any(debug_assertions, test))]
    if !root.is_dir() {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    }
    root
}

pub struct Textures<'a> {
    images: &'a mut Assets<Image>,
    dir: PathBuf,
    export: bool,
}

impl<'a> Textures<'a> {
    pub fn new(images: &'a mut Assets<Image>, dir: PathBuf) -> Self {
        Self {
            images,
            dir,
            export: false,
        }
    }

    pub fn dynamic(&mut self, image: Image) -> Handle<Image> {
        self.images.add(image)
    }

    pub fn load(&mut self, name: &str, generate: impl FnOnce() -> Image) -> Handle<Image> {
        let path = self.dir.join(format!("{name}.png"));
        if !self.export {
            return match image::open(&path) {
                Ok(png) => self.images.add(Image::from_dynamic(png, true, default())),
                Err(_) => self.images.add(generate()),
            };
        }

        let image = generate();
        image::save_buffer(
            path,
            image.data.as_deref().unwrap(),
            image.width(),
            image.height(),
            image::ColorType::Rgba8,
        )
        .expect("export PNG");
        self.images.add(image)
    }
}

/// Dùng trong bước đóng gói, không khởi tạo cửa sổ, mixer hay đăng nhập.
pub fn export_images() {
    let dir = portable_root().join("images");
    std::fs::create_dir_all(portable_root()).unwrap();
    std::fs::create_dir(&dir).expect("assets/images must not already exist");
    let mut images = Assets::default();
    let mut textures = Textures::new(&mut images, dir);
    textures.export = true;
    crate::menu_art::load_menu_assets(&mut textures);
    crate::block_art::load(&mut textures);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_png_preserves_pixels_and_overrides_generator() {
        let dir = std::env::temp_dir().join(format!("gridcalm-png-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut images = Assets::default();
        let mut textures = Textures::new(&mut images, dir.clone());
        textures.export = true;
        let original = textures.load("sample", crate::menu_art::create_gradient_image);
        textures.export = false;
        let loaded = textures.load("sample", || panic!("PNG ignored"));
        let fallback = textures.load("missing", crate::menu_art::create_gradient_image);
        for handle in [loaded, fallback] {
            let expected = images.get(&original).unwrap();
            let actual = images.get(&handle).unwrap();
            assert_eq!(actual.size(), expected.size());
            assert_eq!(actual.data, expected.data);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
