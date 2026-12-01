//! Application icon rasterization and caching.

use std::sync::OnceLock;

const ICON_SVG: &[u8] = include_bytes!("../../../assets/icon.svg");

pub fn app_icon() -> egui::IconData {
    static CACHE: OnceLock<egui::IconData> = OnceLock::new();
    CACHE.get_or_init(|| rasterize(ICON_SVG, 256)).clone()
}

pub fn app_icon_at(size: u32) -> egui::IconData {
    rasterize(ICON_SVG, size)
}

fn rasterize(svg: &[u8], size: u32) -> egui::IconData {
    let opt = resvg::usvg::Options::default();
    let tree = match resvg::usvg::Tree::from_data(svg, &opt) {
        Ok(t) => t,
        Err(e) => {
            log::error!("app icon: SVG parse failed: {}", e);
            return egui::IconData {
                rgba: vec![0, 0, 0, 0],
                width: 1,
                height: 1,
            };
        }
    };
    let mut pixmap = match resvg::tiny_skia::Pixmap::new(size, size) {
        Some(p) => p,
        None => {
            return egui::IconData {
                rgba: vec![0, 0, 0, 0],
                width: 1,
                height: 1,
            };
        }
    };
    let tree_size = tree.size();
    let scale_x = size as f32 / tree_size.width();
    let scale_y = size as f32 / tree_size.height();
    let transform = resvg::tiny_skia::Transform::from_scale(scale_x, scale_y);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    egui::IconData {
        rgba: pixmap.data().to_vec(),
        width: size,
        height: size,
    }
}
