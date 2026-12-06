//! Identity supplied by an embedding application; catalog and command names stay stable.

/// A host-owned display name, PNG icon and attribution.
#[derive(Clone, Copy, Debug)]
pub struct Branding {
    pub name: &'static str,
    pub icon_png: &'static [u8],
    pub attribution: &'static str,
}

/// Optional embedding customization. Set `app.hooks.branding` before its first frame.
/// Existing desktop and web `Services` constructors need no changes.
#[derive(Default)]
pub struct HostHooks {
    pub branding: Option<Branding>,
}

impl craft::ui::contract::MemoProps for Branding {
    fn key(&self, key: &mut craft::ui::contract::MemoKey) {
        // The glyph only paints these immutable PNG bytes.
        self.icon_key().key(key);
    }
}

impl craft::ui::primitives::Glyph for Branding {
    fn paint(&self, painter: &egui::Painter, _: &craft::ui::style::UiTokens, rect: egui::Rect, _: egui::Color32, _: bool) {
        (*self).paint(painter, rect);
    }
}

impl Branding {
    fn icon_key(self) -> egui::Id {
        egui::Id::unique(("lightcraft-host-brand", self.icon_png.as_ptr(), self.icon_png.len()))
    }

    /// Decode once per host icon. Invalid or oversized icons are simply omitted.
    pub(crate) fn paint(self, painter: &egui::Painter, rect: egui::Rect) {
        let ctx = painter.ctx();
        let key = self.icon_key();
        let texture = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(key)).unwrap_or_else(|| {
            let texture = decode_icon(self.icon_png).map(|image| ctx.load_texture("host-brand", image, egui::TextureOptions::LINEAR));
            ctx.data_mut(|d| d.insert_temp(key, texture.clone()));
            texture
        });
        if let Some(texture) = texture {
            let size = texture.size_vec2();
            let scale = (rect.width() / size.x).min(rect.height() / size.y);
            painter.image(
                texture.id(),
                egui::Rect::from_center_size(rect.center(), size * scale),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
    }
}

fn decode_icon(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: 8 * 1024 * 1024 });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.width == 0 || info.height == 0 || info.width > 1024 || info.height > 1024 {
        return None;
    }
    let len = reader.output_buffer_size().filter(|n| *n <= 4 * 1024 * 1024)?;
    let mut data = vec![0; len];
    let info = reader.next_frame(&mut data).ok()?;
    let data = data.get(..info.buffer_size())?;
    let size = [usize::try_from(info.width).ok()?, usize::try_from(info.height).ok()?];
    let pixels = data
        .chunks_exact(info.color_type.samples())
        .map(|pixel| match pixel {
            [r, g, b, a] => egui::Color32::from_rgba_unmultiplied(*r, *g, *b, *a),
            [r, g, b] => egui::Color32::from_rgb(*r, *g, *b),
            [g, a] => egui::Color32::from_rgba_unmultiplied(*g, *g, *g, *a),
            [g] => egui::Color32::from_gray(*g),
            _ => egui::Color32::TRANSPARENT,
        })
        .collect();
    Some(egui::ColorImage::new(size, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_icon() -> &'static [u8] {
        static PNG: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        PNG.get_or_init(|| {
            let mut bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                encoder.write_header().unwrap().write_image_data(&[255, 0, 0, 255, 0, 255, 0, 128]).unwrap();
            }
            bytes
        })
    }

    #[test]
    fn host_identity_controls_titles_and_about() {
        let mut app = crate::LightcraftApp::new(lightcraft_engine::Session::new(), crate::Services::default());
        assert_eq!(app.display_name(), "LightCraft");
        assert_eq!(app.window_title(), "LightCraft");
        let brand = Branding { name: "Lutrune", icon_png: test_icon(), attribution: "Powered by LightCraft" };
        app.hooks.branding = Some(brand);
        assert_eq!(app.display_name(), "Lutrune");
        assert_eq!(app.window_title(), "Lutrune");
        assert_eq!(app.page_title(true), "Lutrune •");
        app.run("app.about", serde_json::json!({})).unwrap();
        // Start with the fresh context eframe gives the host. Forward the same three hooks as
        // Lutrune, without the framework installation the regular headless driver performs.
        let mut view = crate::headless::HeadlessView::new();
        view.ctx = egui::Context::default();
        for frame in 0..5 {
            let mut raw = crate::headless::HeadlessView::raw_input(egui::vec2(1200.0, 800.0), 1.0, f64::from(frame) / 60.0, vec![]);
            app.raw_input_hook(&view.ctx, &mut raw);
            view.run(raw, |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            });
        }
        let text = view.painted_text().join("\n");
        assert!(text.contains("Lutrune"), "{text}");
        assert!(text.contains("Powered by LightCraft"), "{text}");
        assert!(!text.contains("Join the ArtCraft Discord"), "{text}");
        let texture = view.ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(brand.icon_key())).flatten().unwrap();
        let icons =
            view.painted_shapes().into_iter().filter(|shape| matches!(shape, egui::Shape::Mesh(mesh) if mesh.texture_id == texture.id())).count();
        assert_eq!(icons, 2, "the top bar and About both paint the host PNG");
    }

    #[test]
    fn png_icon_preserves_colour_and_alpha_and_rejects_oversized_images() {
        let image = decode_icon(test_icon()).unwrap();
        assert_eq!(image.size, [2, 1]);
        assert_eq!(image.pixels, [egui::Color32::RED, egui::Color32::from_rgba_unmultiplied(0, 255, 0, 128)]);
        let mut bytes = Vec::new();
        png::Encoder::new(&mut bytes, 1025, 1).write_header().unwrap().write_image_data(&[0; 1025]).unwrap();
        assert!(decode_icon(&bytes).is_none());
    }

    #[test]
    fn invalid_icons_are_omitted_and_hosts_have_distinct_cache_keys() {
        assert!(decode_icon(b"not a png").is_none());
        let a = Branding { name: "A", icon_png: b"a", attribution: "" };
        let b = Branding { name: "B", icon_png: b"b", attribution: "" };
        assert_ne!(a.icon_key(), b.icon_key());
    }
}
