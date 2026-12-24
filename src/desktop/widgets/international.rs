// System font fallback and shaping for song metadata. Keep ordinary Latin text
// on egui's atlas and cache only a small number of shaped lines per context.
use super::*;
use std::ffi::{CString, c_char, c_void};
type Ptr = *mut c_void;
#[link(name = "libcairo.so.2", kind = "dylib", modifiers = "+verbatim")]
#[link(
    name = "libpangocairo-1.0.so.0",
    kind = "dylib",
    modifiers = "+verbatim"
)]
#[link(name = "libpango-1.0.so.0", kind = "dylib", modifiers = "+verbatim")]
#[link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn cairo_image_surface_create(format: i32, w: i32, h: i32) -> Ptr;
    fn cairo_surface_destroy(s: Ptr);
    fn cairo_create(s: Ptr) -> Ptr;
    fn cairo_destroy(cr: Ptr);
    fn cairo_set_source_rgba(cr: Ptr, r: f64, g: f64, b: f64, a: f64);
    fn cairo_surface_flush(s: Ptr);
    fn cairo_image_surface_get_data(s: Ptr) -> *mut u8;
    fn cairo_image_surface_get_stride(s: Ptr) -> i32;
    fn pango_cairo_create_layout(cr: Ptr) -> Ptr;
    fn pango_cairo_show_layout(cr: Ptr, l: Ptr);
    fn pango_font_description_from_string(s: *const c_char) -> Ptr;
    fn pango_font_description_set_absolute_size(d: Ptr, size: f64);
    fn pango_font_description_free(d: Ptr);
    fn pango_layout_set_font_description(l: Ptr, d: Ptr);
    fn pango_layout_set_single_paragraph_mode(l: Ptr, on: i32);
    fn pango_layout_set_text(l: Ptr, s: *const c_char, len: i32);
    fn pango_layout_set_width(l: Ptr, w: i32);
    fn pango_layout_set_ellipsize(l: Ptr, mode: i32);
    fn pango_layout_get_pixel_size(l: Ptr, w: *mut i32, h: *mut i32);
    fn pango_layout_get_unknown_glyphs_count(l: Ptr) -> i32;
    fn g_object_unref(obj: Ptr);
}
struct Owned(Ptr, unsafe extern "C" fn(Ptr));
impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { (self.1)(self.0) }
        }
    }
}
fn raster(
    label: &str,
    px: f32,
    bold: bool,
    color: Color32,
    max: i32,
) -> Option<(egui::ColorImage, i32)> {
    let label = CString::new(label.replace(['\n', '\r', '\0'], " ")).ok()?;
    // All Pango strings are plain text. Cairo owns the pixel buffer until
    // the surface is dropped. Read only the measured rows, respecting stride.
    unsafe {
        let surface = Owned(
            cairo_image_surface_create(0, max, (px * 4.0).ceil() as i32),
            cairo_surface_destroy,
        );
        let cr = Owned(cairo_create(surface.0), cairo_destroy);
        let layout = Owned(pango_cairo_create_layout(cr.0), g_object_unref);
        let font = Owned(
            pango_font_description_from_string(
                if bold {
                    c"DejaVu Sans Bold"
                } else {
                    c"DejaVu Sans"
                }
                .as_ptr(),
            ),
            pango_font_description_free,
        );
        if layout.0.is_null() || font.0.is_null() {
            return None;
        }
        pango_font_description_set_absolute_size(font.0, px as f64 * 1024.);
        pango_layout_set_font_description(layout.0, font.0);
        pango_layout_set_single_paragraph_mode(layout.0, 1);
        pango_layout_set_text(layout.0, label.as_ptr(), -1);
        pango_layout_set_ellipsize(layout.0, 3);
        let (mut w, mut h) = (0, 0);
        pango_layout_get_pixel_size(layout.0, &mut w, &mut h);
        if w > max {
            pango_layout_set_width(layout.0, max * 1024);
            pango_layout_get_pixel_size(layout.0, &mut w, &mut h);
        }
        let missing = pango_layout_get_unknown_glyphs_count(layout.0);
        if w <= 0 || h <= 0 || w > max || h > (px * 4.0).ceil() as i32 {
            return None;
        }
        let [r, g, b, a] = color.to_srgba_unmultiplied().map(|v| v as f64 / 255.);
        cairo_set_source_rgba(cr.0, r, g, b, a);
        pango_cairo_show_layout(cr.0, layout.0);
        cairo_surface_flush(surface.0);
        let stride = cairo_image_surface_get_stride(surface.0);
        let data = cairo_image_surface_get_data(surface.0);
        if data.is_null() || stride < w * 4 {
            return None;
        }
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            let row =
                std::slice::from_raw_parts(data.add(y as usize * stride as usize), w as usize * 4);
            for v in row.chunks_exact(4) {
                let [a, r, g, b] = u32::from_ne_bytes(v.try_into().unwrap()).to_be_bytes();
                pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
            }
        }
        Some((
            egui::ColorImage::new([w as usize, h as usize], pixels),
            missing,
        ))
    }
}
#[derive(Default, Clone)]
struct Cache(std::collections::VecDeque<(egui::Id, egui::TextureHandle)>);
pub(super) fn paint(
    ui: &Ui,
    at: Pos2,
    label: &str,
    size: f32,
    color: Color32,
    bold: bool,
    width: f32,
    center: bool,
) -> bool {
    if !label.chars().any(|c| c > '\u{024f}') {
        return false;
    }
    let scale = ui.ctx().pixels_per_point();
    let px = (size * scale).clamp(5., 128.);
    let max = (width * scale).floor().clamp(1., 4096.) as i32;
    let key = egui::Id::new((label, px.to_bits(), bold, color, max));
    let cache = egui::Id::new("surco-shaped-lines");
    let hit = ui.ctx().data_mut(|d| {
        let entries = &mut d.get_temp_mut_or_default::<Cache>(cache).0;
        let i = entries.iter().position(|(k, _)| *k == key)?;
        let entry = entries.remove(i)?;
        let handle = entry.1.clone();
        entries.push_back(entry);
        Some(handle)
    });
    let texture = if let Some(t) = hit {
        t
    } else {
        let Some((image, _)) = raster(label, px, bold, color, max) else {
            return false;
        };
        let t = ui
            .ctx()
            .load_texture("Surco · texto", image, egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| {
            let entries = &mut d.get_temp_mut_or_default::<Cache>(cache).0;
            entries.push_back((key, t.clone()));
            let mut bytes = entries.iter().map(|(_, v)| v.byte_size()).sum::<usize>();
            while entries.len() > 64 || (bytes > 3 * 1024 * 1024 && entries.len() > 1) {
                bytes -= entries.pop_front().unwrap().1.byte_size();
            }
        });
        t
    };
    let dims = texture.size_vec2() / scale;
    let pos = at - vec2(if center { dims.x / 2. } else { 0. }, dims.y / 2.);
    ui.painter().image(
        texture.id(),
        Rect::from_min_size((pos * scale).round() / scale, dims),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    true
}

#[test]
fn multilingual_metadata() {
    if !std::path::Path::new("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc").exists() {
        return;
    }
    for label in [
        "བོད་སྐད་","東京の夜 カタカナ",
        "音樂与爱",
        "한국 음악",
        "Ελλάδα",
        "Москва",
        "أغنية",
        "שלום",
        "हिन्दी",
        "বাংলা",
        "தமிழ்",
        "తెలుగు",
        " ಕನ್ನಡ",
        "ગુજરાતી",
        "ਪੰਜਾਬੀ",
        "മലയാളം",
        "ไทย",
        "ລາວ",
        "မြန်မာ",
        "ភាសាខ្មែរ",
        "සිංහල",
        "መዝሙር",
        "Հայերեն",
        "ქართული",
        "Tiếng Việt",
        "♪ ♫ 𝄞 ★ ♥ 🎵",
    ] {
        for bold in [true, false] {
            let (image, missing) = raster(label, 16., bold, Color32::WHITE, 480).unwrap();
            assert_eq!(missing, 0, "{label}");
            assert!(image.pixels.iter().any(|c| c.a() > 0), "{label}");
        }
    }
}
