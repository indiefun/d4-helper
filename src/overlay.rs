//! Compact, click-through game status. The editor preview uses the same GDI painter.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::model::{Plan, key};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

const WIDTH: i32 = 244;
const HEADER: i32 = 34;
const SCALE: i32 = 4;
const STRIDE: i32 = 36;
const LIMIT: usize = 10;
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}
const BACK: u32 = rgb(18, 20, 23);
const TEXT: u32 = rgb(245, 243, 235);
const GOLD: u32 = rgb(244, 203, 137);
const GREEN: u32 = rgb(88, 226, 158);
const RED: u32 = rgb(255, 99, 89);

pub struct Entry {
    hot: String,
    name: String,
    active: bool,
}
pub struct LockHint {
    hot: u16,
    locked: bool,
}
pub enum Overlay {
    Keys(String, Vec<Entry>, Option<LockHint>),
    Recording(String, String),
}
impl Overlay {
    pub fn keys(plan: &Plan, active: impl Fn(usize) -> bool) -> Self {
        let mut rows = Vec::new();
        for (i, b) in plan.binds.iter().enumerate() {
            let running = active(i);
            if !b.on && !running {
                continue;
            }
            if rows.len() == LIMIT {
                if !running {
                    continue;
                }
                // Prefer a running shortcut over a standby shortcut beyond the display limit.
                let Some(index) = rows.iter().rposition(|row: &Entry| !row.active) else {
                    break;
                };
                rows.remove(index);
            }
            rows.push(Entry {
                hot: key(b.hot),
                name: b.display_name().to_owned(),
                active: running,
            });
        }
        Self::Keys(plan.name.clone(), rows, None)
    }
    pub fn show_lock(&mut self, hot: u16, locked: bool, show_keys: bool) {
        if let Self::Keys(_, rows, lock) = self {
            *lock = Some(LockHint { hot, locked });
            if !show_keys {
                rows.clear();
            }
        }
    }
    pub fn size(&self) -> (i32, i32) {
        let count = match self {
            Self::Keys(_, rows, Some(_)) if rows.is_empty() => return (WIDTH, HEADER),
            Self::Keys(_, rows, _) => rows.len(),
            _ => 1,
        } as i32;
        (
            WIDTH,
            if count == 0 {
                0
            } else {
                HEADER + 8 + count * STRIDE
            },
        )
    }
    pub fn scaled_size(&self, scale: f32) -> (i32, i32) {
        let (w, h) = self.size();
        (
            (w as f32 * scale).round() as i32,
            (h as f32 * scale).round() as i32,
        )
    }
    // Draw only on invalidation. Supersample into a temporary surface, then
    // filter down to the native pixels of the target display in one blit.
    pub unsafe fn paint(&self, dc: HDC, width: i32, height: i32) {
        let (w, h) = self.size();
        if h == 0 || width <= 0 || height <= 0 {
            return;
        }
        let src = CreateCompatibleDC(dc);
        if src.is_null() {
            return;
        }
        let bitmap = CreateCompatibleBitmap(dc, w * SCALE, h * SCALE);
        if bitmap.is_null() {
            DeleteDC(src);
            return;
        }
        let old = SelectObject(src, bitmap);
        if !old.is_null() {
            self.draw_high_res(src);
            let saved = SaveDC(dc);
            SetStretchBltMode(dc, HALFTONE);
            SetBrushOrgEx(dc, 0, 0, null_mut());
            StretchBlt(
                dc,
                0,
                0,
                width,
                height,
                src,
                0,
                0,
                w * SCALE,
                h * SCALE,
                SRCCOPY,
            );
            if saved != 0 {
                RestoreDC(dc, saved);
            }
            SelectObject(src, old);
        }
        DeleteObject(bitmap);
        DeleteDC(src);
    }
    unsafe fn draw_high_res(&self, dc: HDC) {
        let saved = SaveDC(dc);
        if saved == 0 {
            return;
        }
        SelectObject(dc, GetStockObject(NULL_PEN));
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SetBkMode(dc, TRANSPARENT as i32);
        let font = CreateFontW(
            -15 * SCALE,
            0,
            0,
            0,
            550,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            windows_sys::w!("Microsoft YaHei UI"),
        );
        if !font.is_null() {
            SelectObject(dc, font);
        }
        let fill = |x: i32, y: i32, w: i32, h: i32, r: i32, color| {
            SetDCBrushColor(dc, color);
            RoundRect(
                dc,
                x * SCALE,
                y * SCALE,
                (x + w) * SCALE + 1,
                (y + h) * SCALE + 1,
                r * SCALE,
                r * SCALE,
            );
        };
        let text = |s: &str, left: i32, right: i32, cy: i32, color, align| {
            let mut area = RECT {
                left: left * SCALE,
                top: (cy - 15) * SCALE,
                right: right * SCALE,
                bottom: (cy + 15) * SCALE,
            };
            let wide: Vec<_> = s.encode_utf16().collect();
            SetTextColor(dc, color);
            DrawTextW(
                dc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut area,
                DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | align,
            );
        };
        let (w, h) = self.size();
        fill(0, 0, w, h, 0, BACK);
        let (Self::Keys(title, _, _) | Self::Recording(title, _)) = self;
        fill(13, 11, 3, 14, 3, GOLD);
        if let Self::Keys(_, _, Some(hint)) = self {
            let label = if hint.hot == 0 {
                "未设锁窗键".to_owned()
            } else {
                format!(
                    "{} {}",
                    key(hint.hot),
                    if hint.locked { "解锁" } else { "锁窗" }
                )
            };
            let color = if hint.locked {
                GREEN
            } else {
                rgb(190, 196, 203)
            };
            let wide: Vec<_> = label.encode_utf16().collect();
            let mut size = windows_sys::Win32::Foundation::SIZE::default();
            GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut size);
            let x = w - 12 - (size.cx / SCALE).clamp(45, 108) - 20;
            text(title, 24, x - 9, 18, GOLD, DT_LEFT);
            fill(x, 9, 10, 12, 10, color);
            fill(x + 2, 11, 6, 10, 6, BACK);
            if !hint.locked {
                fill(x + 7, 13, 4, 5, 0, BACK);
            }
            fill(x - 2, 16, 14, 10, 4, color);
            fill(x + 4, 19, 2, 4, 2, BACK);
            text(&label, x + 15, w - 12, 18, color, DT_RIGHT);
        } else {
            text(title, 24, w - 12, 18, GOLD, DT_LEFT);
        }
        fill(12, HEADER - 1, w - 24, 1, 0, rgb(55, 55, 58));
        match self {
            Self::Keys(_, rows, _) => {
                for (i, row) in rows.iter().enumerate() {
                    let cy = HEADER + 22 + STRIDE * i as i32;
                    let on = row.active;
                    let bright = if on { GREEN } else { GOLD };
                    if on {
                        fill(4, cy - 17, w - 8, 34, 12, rgb(23, 52, 43));
                    }
                    let kw = if row.hot.len() > 7 { 78 } else { 54 };
                    fill(
                        11,
                        cy - 12,
                        kw,
                        24,
                        9,
                        if on { rgb(34, 78, 60) } else { rgb(58, 49, 39) },
                    );
                    text(&row.hot, 11, 11 + kw, cy, bright, DT_CENTER);
                    text(
                        &row.name,
                        21 + kw,
                        w - 55,
                        cy,
                        if on { TEXT } else { rgb(198, 200, 205) },
                        DT_LEFT,
                    );
                    fill(
                        w - 47,
                        cy - 10,
                        36,
                        20,
                        20,
                        if on { GREEN } else { rgb(81, 86, 94) },
                    );
                    let x = if on { w - 28 } else { w - 44 };
                    fill(
                        x,
                        cy - 7,
                        14,
                        14,
                        14,
                        if on { rgb(10, 41, 30) } else { TEXT },
                    );
                }
            }
            Self::Recording(_, hot) => {
                fill(15, HEADER + 15, 14, 14, 14, RED);
                text(
                    &format!("录制中 · 按 {hot} 结束"),
                    41,
                    w - 8,
                    HEADER + 22,
                    TEXT,
                    DT_LEFT,
                );
            }
        }
        RestoreDC(dc, saved);
        if !font.is_null() {
            DeleteObject(font);
        }
    }
    // Called only when starting a preview, never on a scheduler tick.
    pub fn image(&self, scale: f32) -> Option<eframe::egui::ColorImage> {
        let (width, height) = self.scaled_size(scale);
        if height == 0 {
            return None;
        }
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            if old.is_null() || bits.is_null() {
                DeleteDC(dc);
                DeleteObject(bitmap);
                return None;
            }
            self.paint(dc, width, height);
            GdiFlush();
            let pixels =
                std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize)
                    .chunks_exact(4)
                    .map(|p| eframe::egui::Color32::from_rgb(p[2], p[1], p[0]))
                    .collect();
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            Some(eframe::egui::ColorImage::new(
                [width as usize, height as usize],
                pixels,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Bind;
    use eframe::egui::Color32;
    #[test]
    fn overlay_shows_state_and_switch_direction() {
        let mut plan = Plan::new("电球法师");
        assert!(Overlay::keys(&plan, |_| false).image(1.).is_none());
        plan.binds = vec![
            Bind::preset(0, 112),
            Bind::preset(1, 4),
            Bind::preset(2, 113),
        ];
        plan.binds[2].on = false;
        let mut hud = Overlay::keys(&plan, |i| i == 0);
        hud.show_lock(122, false, true);
        let image = hud.image(1.).unwrap();
        assert_eq!(image.size, [244, 114]);
        assert_eq!(image[(204, 56)], Color32::from_rgb(88, 226, 158));
        assert_eq!(image[(223, 56)], Color32::from_rgb(10, 41, 30));
        assert_eq!(image[(208, 92)], Color32::from_rgb(245, 243, 235));
        assert_eq!(image[(223, 92)], Color32::from_rgb(81, 86, 94));
        for (name, img) in [
            ("switches", image),
            ("switches-150", hud.image(1.5).unwrap()),
            ("switches-200", hud.image(2.).unwrap()),
            ("locked", {
                let mut locked = Overlay::keys(&plan, |i| i == 0);
                locked.show_lock(122, true, true);
                let image = locked.image(1.).unwrap();
                locked.show_lock(122, true, false);
                assert_eq!(locked.size(), (244, HEADER));
                image
            }),
            (
                "record",
                Overlay::Recording(plan.name.clone(), "F12".into())
                    .image(1.)
                    .unwrap(),
            ),
        ] {
            let folder = std::path::Path::new("target/verification/desktop");
            std::fs::create_dir_all(folder).unwrap();
            let rgba: Vec<_> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
            image::save_buffer(
                folder.join(format!("{name}.png")),
                &rgba,
                img.width() as u32,
                img.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
    #[test]
    fn lock_hint_tracks_state_and_custom_binding_without_changing_rows() {
        let mut hud = Overlay::keys(
            &Plan::new("很长的方案名称要给锁窗快捷键留出空间"),
            |_| false,
        );
        let render = |hud: &mut Overlay, k, locked| {
            hud.show_lock(k, locked, true);
            assert_eq!(hud.size(), (WIDTH, HEADER));
            hud.image(1.).unwrap().pixels
        };
        let open = render(&mut hud, 122, false);
        let locked = render(&mut hud, 122, true);
        assert_ne!(open, render(&mut hud, 5, false));
        assert_ne!(open, render(&mut hud, 0, false));
        assert!(!open.iter().any(|c| c.g().saturating_sub(c.r()) > 40));
        assert!(locked.iter().any(|c| c.g().saturating_sub(c.r()) > 40));
    }
    #[test]
    fn switch_edges_are_filtered_at_display_scale() {
        let mut plan = Plan::new("速刷方案");
        plan.binds.push(Bind::preset(0, 112));
        let overlay = Overlay::keys(&plan, |_| true);
        for scale in [1., 1.25, 1.5, 2.] {
            let image = overlay.image(scale).unwrap();
            let mut edge_colors = std::collections::HashSet::new();
            for y in (44. * scale) as usize..(68. * scale) as usize {
                for x in (196. * scale) as usize..(234. * scale) as usize {
                    edge_colors.insert(image[(x, y)]);
                }
            }
            assert!(edge_colors.len() > 8, "unsmoothed switch at {scale}x");
            assert!(
                (0..(HEADER as f32 * scale) as usize)
                    .any(|y| (24..image.width()).any(|x| image[(x, y)].r() > 150))
            );
        }
    }
    #[test]
    fn visible_keys_prioritize_active_over_idle() {
        let mut p = Plan::new("电球法师");
        p.binds = (112..124).map(|vk| Bind::preset(0, vk)).collect();
        let Overlay::Keys(_, rows, _) = Overlay::keys(&p, |i| i == 11) else {
            panic!()
        };
        assert_eq!(rows.len(), 10);
        assert!(rows.last().unwrap().active);
        assert_eq!(rows.last().unwrap().hot, "F12");
    }
}
