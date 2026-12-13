//! Draws the notice on the CPU, so showing it never wakes the dGPU.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, PremultipliedColorU8, Rect, Stroke, Transform};

/// Side of the box at 100 % scaling.
const BOX: f32 = 270.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    Standard,
    Eco,
    Warning,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub icon: Icon,
    pub title: String,
    /// One or two lines.
    pub body: String,
    pub ms: u64,
}

pub struct Fonts {
    regular: Option<FontVec>,
    bold: Option<FontVec>,
}

impl Fonts {
    /// Segoe UI from Windows. Without it the icon alone is drawn.
    #[cfg(windows)]
    pub fn load() -> Self {
        let windows = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        let open = |name: &str| FontVec::try_from_vec(std::fs::read(format!(r"{windows}\Fonts\{name}")).ok()?).ok();
        Self { regular: open("segoeui.ttf"), bold: open("segoeuib.ttf") }
    }

    /// The system's default sans-serif font.
    #[cfg(target_os = "linux")]
    pub fn load() -> Self {
        let open = |pattern: &str| {
            let found = std::process::Command::new("fc-match").args(["-f", "%{file}", pattern]).output().ok()?;
            FontVec::try_from_vec(std::fs::read(String::from_utf8(found.stdout).ok()?).ok()?).ok()
        };
        Self { regular: open("sans-serif"), bold: open("sans-serif:bold") }
    }
}

struct Canvas {
    pixels: Pixmap,
    scale: f32,
}

impl Canvas {
    fn paint(color: Color) -> Paint<'static> {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(color);
        paint
    }

    fn fill(&mut self, path: &Path, color: Color) {
        let t = Transform::from_scale(self.scale, self.scale);
        self.pixels.fill_path(path, &Self::paint(color), FillRule::Winding, t, None);
    }

    fn stroke(&mut self, path: &Path, color: Color, width: f32) {
        let t = Transform::from_scale(self.scale, self.scale);
        self.pixels.stroke_path(path, &Self::paint(color), &Stroke { width, ..Stroke::default() }, t, None);
    }

    /// Centred text. Shortened with "…" when it does not fit.
    fn text(&mut self, font: Option<&FontVec>, text: &str, size: f32, baseline: f32, color: Color) {
        let Some(font) = font else { return };
        let px = PxScale::from(size * self.scale);
        let scaled = font.as_scaled(px);
        let width = |s: &str| s.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum::<f32>();
        let mut text = text.to_owned();
        let room = (BOX - 20.0) * self.scale;
        if width(&text) > room {
            while !text.is_empty() && width(&text) + width("…") > room {
                text.pop();
            }
            text.push('…');
        }
        let mut x = (BOX * self.scale - width(&text)) / 2.0;
        for c in text.chars() {
            let id = font.glyph_id(c);
            let glyph = id.with_scale_and_position(px, point(x, baseline * self.scale));
            x += scaled.h_advance(id);
            let Some(outline) = font.outline_glyph(glyph) else { continue };
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                self.blend(bounds.min.x as i32 + gx as i32, bounds.min.y as i32 + gy as i32, color, coverage);
            });
        }
    }

    fn blend(&mut self, x: i32, y: i32, color: Color, coverage: f32) {
        let (w, h) = (self.pixels.width() as i32, self.pixels.height() as i32);
        if x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let i = (y * w + x) as usize;
        let alpha = coverage.clamp(0.0, 1.0) * color.alpha();
        let below = self.pixels.pixels()[i];
        let mix = |top: f32, under: u8| ((top * alpha + f32::from(under) / 255.0 * (1.0 - alpha)) * 255.0).round() as u8;
        let a = mix(1.0, below.alpha());
        let (r, g, b) = (mix(color.red(), below.red()), mix(color.green(), below.green()), mix(color.blue(), below.blue()));
        if let Some(p) = PremultipliedColorU8::from_rgba(r.min(a), g.min(a), b.min(a), a) {
            self.pixels.pixels_mut()[i] = p;
        }
    }
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let (right, bottom, k) = (x + w, y + h, r * 0.447_715_2);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(right - r, y);
    p.cubic_to(right - k, y, right, y + k, right, y + r);
    p.line_to(right, bottom - r);
    p.cubic_to(right, bottom - k, right - k, bottom, right - r, bottom);
    p.line_to(x + r, bottom);
    p.cubic_to(x + k, bottom, x, bottom - k, x, bottom - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish()
}

pub fn render(notice: &Notice, fonts: &Fonts, scale: f32) -> Option<Pixmap> {
    render_on(notice, fonts, scale, true)
}

fn render_on(notice: &Notice, fonts: &Fonts, scale: f32, with_panel: bool) -> Option<Pixmap> {
    let side = (BOX * scale).round() as u32;
    let mut c = Canvas { pixels: Pixmap::new(side, side)?, scale };
    let black = Color::from_rgba8(8, 8, 8, 255);
    let main = match notice.icon {
        Icon::Standard => Color::from_rgba8(226, 190, 96, 255),
        Icon::Eco => Color::from_rgba8(120, 205, 120, 255),
        Icon::Warning => Color::from_rgba8(150, 150, 150, 255),
    };

    if with_panel {
        let panel = rounded(0.5, 0.5, BOX - 1.0, BOX - 1.0, 8.0)?;
        c.fill(&panel, Color::from_rgba8(8, 8, 8, 225));
        c.stroke(&panel, Color::from_rgba8(255, 255, 255, 60), 1.0);
    }
    chip(&mut c, fonts, notice.icon, main, black)?;

    c.text(fonts.regular.as_ref(), &notice.title, 29.0, 200.0, Color::WHITE);
    for (line, baseline) in notice.body.lines().zip([225.0, 245.0]) {
        c.text(fonts.regular.as_ref(), line, 18.5, baseline, Color::from_rgba8(185, 185, 185, 255));
    }
    Some(c.pixels)
}

/// Just the chip on a transparent background, for desktop notifications.
#[cfg_attr(windows, allow(dead_code))]
pub fn render_icon(icon: Icon, fonts: &Fonts) -> Option<Pixmap> {
    let notice = Notice { icon, title: String::new(), body: String::new(), ms: 0 };
    // The chip and its badge fit in the square from (63, 24) to (215, 176).
    let full = render_on(&notice, fonts, 1.0, false)?;
    full.clone_rect(tiny_skia::IntRect::from_xywh(63, 24, 152, 152)?)
}

fn chip(c: &mut Canvas, fonts: &Fonts, icon: Icon, main: Color, black: Color) -> Option<()> {
    let (cx, cy) = (BOX / 2.0, 96.0);
    for i in 0..5 {
        let o = -33.0 + i as f32 * 15.0;
        for (x, y, w, h) in [(o, -60.0, 6.0, 12.0), (o, 48.0, 6.0, 12.0), (-60.0, o, 12.0, 6.0), (48.0, o, 12.0, 6.0)] {
            c.fill(&PathBuilder::from_rect(Rect::from_xywh(cx + x, cy + y, w, h)?), main);
        }
    }
    let body = rounded(cx - 46.0, cy - 46.0, 92.0, 92.0, 9.0)?;
    if icon == Icon::Standard {
        c.fill(&body, main);
        c.text(fonts.bold.as_ref(), "GPU", 40.0, cy + 11.0, black);
        return Some(());
    }
    c.stroke(&body, main, 5.0);
    c.text(fonts.bold.as_ref(), "GPU", 40.0, cy + 11.0, main);

    // Badge: "off" sign for Eco, exclamation mark for warnings.
    let (bx, by) = (cx + 46.0, cy + 46.0);
    c.fill(&PathBuilder::from_circle(bx, by, 31.0)?, black);
    if icon == Icon::Eco {
        c.stroke(&PathBuilder::from_circle(bx, by, 22.0)?, main, 7.0);
        let d = 22.0 * std::f32::consts::FRAC_1_SQRT_2;
        let mut slash = PathBuilder::new();
        slash.move_to(bx - d, by + d);
        slash.line_to(bx + d, by - d);
        c.stroke(&slash.finish()?, main, 7.0);
    } else {
        c.fill(&PathBuilder::from_circle(bx, by, 25.0)?, Color::from_rgba8(240, 170, 60, 255));
        c.fill(&PathBuilder::from_rect(Rect::from_xywh(bx - 3.5, by - 15.0, 7.0, 18.0)?), black);
        c.fill(&PathBuilder::from_circle(bx, by + 11.0, 4.0)?, black);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_at_every_scale_without_fonts_too() {
        let none = Fonts { regular: None, bold: None };
        for icon in [Icon::Standard, Icon::Eco, Icon::Warning] {
            for scale in [1.0, 1.25, 1.5, 3.0] {
                let n = Notice { icon, title: "A very long title that can never fit ".repeat(5), body: "a\nb\nc".into(), ms: 0 };
                assert_eq!(render(&n, &Fonts::load(), scale).unwrap().width(), (BOX * scale).round() as u32);
                assert!(render(&n, &none, scale).is_some());
            }
            assert_eq!(render_icon(icon, &none).unwrap().width(), 152);
        }
    }
}
