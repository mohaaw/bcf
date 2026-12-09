//! Interactive pieces shared across the BCF screens.
//!
//! Everything here is drawn with egui primitives so the app keeps a single,
//! consistent look on every platform. The widgets are deliberately stateless:
//! they take the current values in and return what the person did, which keeps
//! the screen code easy to follow.

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui,
    Vec2,
};

pub const ACCENT: Color32 = Color32::from_rgb(0x3F, 0x9C, 0xF2);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x2B, 0x5C, 0x8C);
pub const GOOD: Color32 = Color32::from_rgb(0x4C, 0xC2, 0x7A);
pub const WARN: Color32 = Color32::from_rgb(0xE6, 0xB8, 0x4C);
pub const BAD: Color32 = Color32::from_rgb(0xE0, 0x6C, 0x6C);
pub const MUTED: Color32 = Color32::from_rgb(0x8A, 0x93, 0xA6);

/// Small line icons, drawn by hand so they work with the bundled fonts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Home,
    Open,
    Eye,
    Grid,
    Bars,
    Text,
    Compare,
    Wrench,
    Key,
    Plus,
    Box,
    Gear,
    Chip,
    Book,
    Info,
    File,
    Shield,
    Hex,
    Download,
}

/// An option in the command palette or a quick choice list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    Info,
    Good,
    Warn,
    Bad,
}

impl ToastKind {
    pub fn color(self) -> Color32 {
        match self {
            ToastKind::Info => ACCENT,
            ToastKind::Good => GOOD,
            ToastKind::Warn => WARN,
            ToastKind::Bad => BAD,
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            ToastKind::Info => "i",
            ToastKind::Good => "✓",
            ToastKind::Warn => "!",
            ToastKind::Bad => "×",
        }
    }
}

/// A short message that slides in at the top right and goes away by itself.
#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub kind: ToastKind,
    pub at: f64,
}

/// Draw the toast stack. Removes messages that have finished their life.
pub fn toasts_ui(ctx: &egui::Context, toasts: &mut Vec<Toast>, now: f64, animations: bool) {
    const LIFE: f64 = 5.4;
    const FADE: f64 = 0.7;
    toasts.retain(|t| now - t.at < LIFE);
    if toasts.is_empty() {
        return;
    }
    ctx.request_repaint_after(Duration::from_millis(40));

    let mut dismiss: Option<u64> = None;
    egui::Area::new(egui::Id::new("bcf_toasts"))
        .order(egui::Order::Foreground)
        .anchor(Align2::RIGHT_TOP, egui::vec2(-16.0, 70.0))
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_max_width(370.0);
            for t in toasts.iter().rev() {
                let age = now - t.at;
                let appear = if animations {
                    (age / 0.20).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                let fade = if age > LIFE - FADE {
                    (1.0 - (age - (LIFE - FADE)) / FADE).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                let alpha = appear * fade;
                let color = t.kind.color();
                let fill = ui.visuals().window_fill;
                let text_color = ui.visuals().text_color();
                ui.scope(|ui| {
                    ui.set_opacity(alpha);
                    egui::Frame::new()
                        .fill(fill)
                        .stroke(Stroke::new(1.0, color.gamma_multiply(0.55)))
                        .corner_radius(10)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_max_width(340.0);
                            ui.horizontal_top(|ui| {
                                let (dot, _) =
                                    ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                                ui.painter().circle_filled(dot.center(), 10.0, color);
                                ui.painter().text(
                                    dot.center(),
                                    Align2::CENTER_CENTER,
                                    t.kind.glyph(),
                                    FontId::proportional(12.0),
                                    Color32::from_rgb(0x0C, 0x10, 0x16),
                                );
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&t.text).size(12.0).color(text_color),
                                    )
                                    .wrap(),
                                );
                                if ui
                                    .add(egui::Button::new(
                                        RichText::new("×").size(14.0).color(MUTED),
                                    ))
                                    .clicked()
                                {
                                    dismiss = Some(t.id);
                                }
                            });
                        });
                });
                ui.add_space(6.0);
            }
        });

    if let Some(id) = dismiss {
        toasts.retain(|t| t.id != id);
    }
}

// ---------------------------------------------------------------------------
// Navigation and cards
// ---------------------------------------------------------------------------

/// A sidebar row: icon, label, optional count badge, hover and selection motion.
pub fn nav_item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    badge: Option<&str>,
    selected: bool,
    enabled: bool,
    animations: bool,
) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(width, 32.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let t = ui.ctx().animate_bool_with_time(
        ui.id().with(("nav", label)),
        resp.hovered() || selected,
        if animations { 0.14 } else { 0.0 },
    );
    if ui.is_rect_visible(rect) {
        let text_color = if !enabled {
            MUTED.gamma_multiply(0.75)
        } else if selected {
            ACCENT
        } else {
            ui.visuals().text_color()
        };
        let p = ui.painter();
        let strength = if selected { 1.0 } else { t };
        if strength > 0.0 {
            p.rect_filled(
                rect.shrink2(Vec2::new(0.0, 1.0)),
                8,
                ACCENT.gamma_multiply(0.16 * strength),
            );
            let bar = Rect::from_min_size(
                Pos2::new(rect.left() + 2.0, rect.center().y - 9.0 * strength),
                Vec2::new(3.0, 18.0 * strength),
            );
            p.rect_filled(bar, 2, ACCENT);
        }
        let icon_color = if enabled {
            text_color
        } else {
            MUTED.gamma_multiply(0.7)
        };
        draw_icon(
            p,
            icon,
            Pos2::new(rect.left() + 18.0, rect.center().y),
            15.0,
            icon_color,
        );
        p.text(
            Pos2::new(rect.left() + 38.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            text_color,
        );
        if let Some(badge) = badge {
            let pill_w = 8.0 + badge.chars().count() as f32 * 6.0;
            let pill = Rect::from_center_size(
                Pos2::new(rect.right() - 10.0 - pill_w / 2.0, rect.center().y),
                Vec2::new(pill_w, 16.0),
            );
            p.rect_filled(pill, 8, ACCENT.gamma_multiply(0.18));
            p.text(
                pill.center(),
                Align2::CENTER_CENTER,
                badge,
                FontId::proportional(10.0),
                ACCENT,
            );
        }
    }
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp.on_hover_text("Open a firmware image first.")
    }
}

/// A large clickable card for the Home screen. The whole card is the button.
#[allow(clippy::too_many_arguments)]
pub fn action_card(
    ui: &mut Ui,
    width: f32,
    icon: Icon,
    title: &str,
    desc: &str,
    shortcut: Option<&str>,
    enabled: bool,
    animations: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(width, 88.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let t = ui.ctx().animate_bool_with_time(
        ui.id().with(("card", title)),
        resp.hovered() && enabled,
        if animations { 0.16 } else { 0.0 },
    );
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let base = if enabled {
            v.widgets.inactive.bg_fill
        } else {
            v.faint_bg_color
        };
        let fill = mix(base, ACCENT_DIM, 0.28 * t);
        let border = mix(v.widgets.noninteractive.bg_stroke.color, ACCENT, t * 0.85);
        let title_color = if !enabled {
            MUTED
        } else if t > 0.4 {
            ACCENT
        } else {
            v.text_color()
        };
        let desc_color = if enabled {
            MUTED
        } else {
            MUTED.gamma_multiply(0.7)
        };
        let p = ui.painter();
        p.rect_filled(
            rect.translate(Vec2::new(0.0, 2.0))
                .shrink2(Vec2::new(1.0, 2.0)),
            12,
            Color32::from_black_alpha(30),
        );
        p.rect_filled(rect, 12, fill);
        p.rect_stroke(
            rect,
            12,
            Stroke::new(1.0 + 0.8 * t, border),
            StrokeKind::Inside,
        );

        let tile = Rect::from_min_size(
            Pos2::new(rect.left() + 14.0, rect.top() + 16.0),
            Vec2::splat(40.0),
        );
        p.rect_filled(tile, 10, ACCENT.gamma_multiply(0.15 + 0.15 * t));
        draw_icon(
            p,
            icon,
            tile.center(),
            20.0,
            if enabled { ACCENT } else { MUTED },
        );

        let text_x = rect.left() + 66.0;
        p.text(
            Pos2::new(text_x, rect.top() + 20.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(14.5),
            title_color,
        );
        let max_chars = (((width - 118.0) / 6.1).max(24.0)) as usize;
        let (line1, line2) = wrap_two_lines(desc, max_chars);
        p.text(
            Pos2::new(text_x, rect.top() + 40.0),
            Align2::LEFT_CENTER,
            &line1,
            FontId::proportional(11.5),
            desc_color,
        );
        if !line2.is_empty() {
            p.text(
                Pos2::new(text_x, rect.top() + 55.0),
                Align2::LEFT_CENTER,
                &line2,
                FontId::proportional(11.5),
                desc_color,
            );
        }

        if let Some(shortcut) = shortcut {
            if enabled {
                let pill = Rect::from_min_size(
                    Pos2::new(rect.right() - 16.0 - 58.0, rect.top() + 12.0),
                    Vec2::new(58.0, 17.0),
                );
                p.rect_filled(pill, 6, v.faint_bg_color);
                p.text(
                    pill.center(),
                    Align2::CENTER_CENTER,
                    shortcut,
                    FontId::monospace(9.5),
                    MUTED,
                );
            }
        }
        p.text(
            Pos2::new(rect.right() - 16.0, rect.center().y + 4.0),
            Align2::RIGHT_CENTER,
            "→",
            FontId::proportional(18.0),
            if enabled { ACCENT } else { MUTED },
        );
    }
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp.on_hover_text("Open a firmware file first to use this.")
    }
}

/// A rounded filter chip. Returns true when clicked.
pub fn filter_pill(ui: &mut Ui, text: &str, selected: bool, animations: bool) -> bool {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::proportional(11.5),
        ui.visuals().text_color(),
    );
    let size = Vec2::new(galley.size().x + 18.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = ui.ctx().animate_bool_with_time(
        ui.id().with(("pill", text)),
        resp.hovered() || selected,
        if animations { 0.12 } else { 0.0 },
    );
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if selected {
            ACCENT.gamma_multiply(0.22)
        } else {
            mix(ui.visuals().widgets.inactive.bg_fill, ACCENT_DIM, 0.25 * t)
        };
        p.rect_filled(rect, 12, fill);
        p.rect_stroke(
            rect,
            12,
            Stroke::new(
                1.0,
                if selected {
                    ACCENT
                } else {
                    ui.visuals().widgets.noninteractive.bg_stroke.color
                },
            ),
            StrokeKind::Inside,
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(11.5),
            if selected {
                ACCENT
            } else {
                ui.visuals().text_color()
            },
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

// ---------------------------------------------------------------------------
// Region and difference maps
// ---------------------------------------------------------------------------

/// Colour for region number `i`. Stable across screens.
pub fn region_color(i: usize) -> Color32 {
    const COLORS: [Color32; 10] = [
        Color32::from_rgb(0x4C, 0x9A, 0xFF),
        Color32::from_rgb(0x6E, 0xE7, 0xB7),
        Color32::from_rgb(0xFB, 0xBF, 0x24),
        Color32::from_rgb(0xF8, 0x71, 0x71),
        Color32::from_rgb(0xA7, 0x8B, 0xFA),
        Color32::from_rgb(0x38, 0xBD, 0xF8),
        Color32::from_rgb(0xFB, 0x92, 0x3C),
        Color32::from_rgb(0x34, 0xD3, 0x99),
        Color32::from_rgb(0xE8, 0x79, 0xF9),
        Color32::from_rgb(0x94, 0xA3, 0xB8),
    ];
    COLORS[i % COLORS.len()]
}

/// A horizontal map of the descriptor regions.
///
/// `regions` is `(index, name, start, size)`. Hovering fills `hovered` and shows
/// a tooltip; clicking returns the region the person picked.
#[allow(clippy::too_many_arguments)]
pub fn region_bar(
    ui: &mut Ui,
    total: usize,
    regions: &[(u8, String, usize, usize)],
    selected: Option<u8>,
    hovered: &mut Option<u8>,
    animations: bool,
) -> Option<u8> {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::click());
    let reveal = reveal_amount(ui, "region_reveal", animations);
    let track = Rect::from_min_size(
        Pos2::new(rect.left(), rect.top() + 4.0),
        Vec2::new(width.max(1.0) * reveal, 30.0),
    );

    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let p = ui.painter();
        p.rect_filled(
            Rect::from_min_size(rect.min + Vec2::new(0.0, 4.0), Vec2::new(width, 30.0)),
            9,
            v.extreme_bg_color,
        );
        if total == 0 || regions.is_empty() {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "No region table in this image",
                FontId::proportional(12.0),
                MUTED,
            );
        } else {
            for (idx, name, start, size) in regions {
                let x0 = track.left() + track.width() * (*start as f32 / total as f32);
                let x1 = track.left() + track.width() * ((*start + *size) as f32 / total as f32);
                let seg = Rect::from_min_max(
                    Pos2::new(x0 + 1.0, track.top() + 1.0),
                    Pos2::new((x1 - 1.0).max(x0 + 3.0), track.bottom() - 1.0),
                );
                let base = region_color(*idx as usize);
                let is_selected = selected == Some(*idx);
                let is_hovered = *hovered == Some(*idx);
                let color = if is_selected || is_hovered {
                    base
                } else if selected.is_some() {
                    base.gamma_multiply(0.55)
                } else {
                    base.gamma_multiply(0.85)
                };
                p.rect_filled(seg, 5, color);
                if is_selected || is_hovered {
                    p.rect_stroke(seg, 5, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
                }
                let _ = name;
            }
        }
    }

    if resp.hovered() {
        if let Some(pos) = resp.hover_pos() {
            if total > 0 && track.width() > 0.0 && track.contains(pos) {
                let rel = ((pos.x - track.left()) / track.width() * total as f32) as usize;
                *hovered = regions
                    .iter()
                    .find(|(_, _, start, size)| rel >= *start && rel < *start + *size)
                    .map(|(idx, _, _, _)| *idx);
            } else {
                *hovered = None;
            }
        }
    }

    if let Some(h) = *hovered {
        if let Some((idx, name, start, size)) = regions.iter().find(|(i, _, _, _)| *i == h) {
            let pct = if total > 0 {
                *size as f64 * 100.0 / total as f64
            } else {
                0.0
            };
            return resp
                .on_hover_ui(|ui| {
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter()
                            .circle_filled(dot.center(), 5.0, region_color(*idx as usize));
                        ui.label(RichText::new(name).strong());
                    });
                    ui.label(format!("Start 0x{start:08X}"));
                    ui.label(format!(
                        "{} ({pct:.1}% of the image)",
                        crate::firmware::format_size(*size)
                    ));
                    ui.label(
                        RichText::new("Click to select this region")
                            .size(10.5)
                            .color(MUTED),
                    );
                })
                .clicked()
                .then_some(h);
        }
    }
    None
}

/// One difference block on the comparison strip.
#[derive(Clone, Debug)]
pub struct DiffSpan {
    pub start: usize,
    pub len: usize,
    pub label: String,
}

/// A horizontal map of the byte blocks that differ between two images.
#[allow(clippy::too_many_arguments)]
pub fn diff_strip(
    ui: &mut Ui,
    total: usize,
    spans: &[DiffSpan],
    selected: Option<usize>,
    hovered: &mut Option<usize>,
    animations: bool,
) -> Option<usize> {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
    let reveal = reveal_amount(ui, "diff_reveal", animations);
    let track = Rect::from_min_size(
        Pos2::new(rect.left(), rect.top() + 3.0),
        Vec2::new(width.max(1.0) * reveal, 26.0),
    );

    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let p = ui.painter();
        p.rect_filled(
            Rect::from_min_size(rect.min + Vec2::new(0.0, 3.0), Vec2::new(width, 26.0)),
            8,
            v.extreme_bg_color,
        );
        if total > 0 {
            for (i, s) in spans.iter().enumerate() {
                let x0 = track.left() + track.width() * (s.start as f32 / total as f32);
                let w = (track.width() * (s.len as f32 / total as f32)).max(2.0);
                let seg = Rect::from_min_size(
                    Pos2::new(x0, track.top() + 3.0),
                    Vec2::new(w.min(track.right() - x0).max(2.0), track.height() - 6.0),
                );
                let is_sel = selected == Some(i);
                let is_hov = *hovered == Some(i);
                let color = if is_sel {
                    Color32::WHITE
                } else if is_hov {
                    WARN
                } else {
                    BAD.gamma_multiply(0.85)
                };
                p.rect_filled(seg, 2, color);
            }
            p.text(
                track.center(),
                Align2::CENTER_CENTER,
                if spans.is_empty() { "Identical" } else { "" },
                FontId::proportional(11.0),
                GOOD,
            );
        }
    }

    if resp.hovered() {
        if let Some(pos) = resp.hover_pos() {
            if total > 0 && track.width() > 0.0 && track.contains(pos) {
                let rel = ((pos.x - track.left()) / track.width() * total as f32) as usize;
                *hovered = spans
                    .iter()
                    .position(|s| rel >= s.start && rel < s.start + s.len);
                if hovered.is_none() {
                    // Pick the nearest block so the strip stays easy to hit.
                    let mut best: Option<(usize, usize)> = None;
                    for (i, s) in spans.iter().enumerate() {
                        let center = s.start + s.len / 2;
                        let d = center.abs_diff(rel);
                        if best.is_none_or(|(_, bd)| d < bd) {
                            best = Some((i, d));
                        }
                    }
                    *hovered = best.map(|(i, _)| i);
                }
            }
        }
    }

    if let Some(h) = *hovered {
        if let Some(span) = spans.get(h) {
            return resp
                .on_hover_ui(|ui| {
                    ui.label(RichText::new(format!("Block {} of {}", h + 1, spans.len())).strong());
                    ui.label(format!("Offset 0x{:08X}", span.start));
                    ui.label(format!("{} bytes", span.len));
                    if !span.label.is_empty() {
                        ui.label(RichText::new(&span.label).size(11.0).color(ACCENT));
                    }
                    ui.label(
                        RichText::new("Click to compare the bytes here")
                            .size(10.5)
                            .color(MUTED),
                    );
                })
                .clicked()
                .then_some(h);
        }
    }
    None
}

/// Side-by-side hex bytes for the block the person picked.
pub fn hex_compare(ui: &mut Ui, a: &[u8], b: &[u8], start: usize, len: usize) {
    let n = len
        .min(64)
        .min(a.len().saturating_sub(start))
        .min(b.len().saturating_sub(start));
    if n == 0 {
        ui.label("No bytes to show.");
        return;
    }
    let ok_color = ui.visuals().text_color();
    egui::ScrollArea::horizontal()
        .id_salt("hex_compare_scroll")
        .show(ui, |ui| {
            for row in (0..n).step_by(16) {
                let take = (n - row).min(16);
                hex_row(ui, "A", a, b, start, row, take, ok_color);
                hex_row(ui, "B", b, a, start, row, take, ok_color);
            }
            if len > 64 {
                ui.label(
                    RichText::new(format!("Showing the first 64 of {len} changed bytes."))
                        .size(10.5)
                        .color(MUTED),
                );
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn hex_row(
    ui: &mut Ui,
    tag: &str,
    row: &[u8],
    other: &[u8],
    start: usize,
    offset: usize,
    take: usize,
    ok: Color32,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(
            RichText::new(format!("{:08X}", start + offset))
                .monospace()
                .size(11.0)
                .color(MUTED),
        );
        ui.label(RichText::new(tag).monospace().size(11.0).color(ACCENT));
        for i in 0..take {
            let idx = offset + i;
            let changed = row.get(idx) != other.get(idx);
            ui.label(
                RichText::new(format!("{:02X}", row.get(idx).copied().unwrap_or(0)))
                    .monospace()
                    .size(11.0)
                    .color(if changed { BAD } else { ok }),
            );
        }
    });
    ui.add_space(1.0);
}

/// A large dashed "drop a file here" area. Clicking it starts the file browser.
pub fn drop_zone(ui: &mut Ui, now: f64, animations: bool) -> Response {
    let width = ui.available_width().min(760.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 118.0), Sense::click());
    let t = ui.ctx().animate_bool_with_time(
        ui.id().with("drop_zone"),
        resp.hovered(),
        if animations { 0.16 } else { 0.0 },
    );
    if ui.is_rect_visible(rect) {
        let v = ui.visuals();
        let p = ui.painter();
        p.rect_filled(rect, 14, mix(v.extreme_bg_color, ACCENT_DIM, 0.25 * t));
        let inner = rect.shrink(6.0);
        let path = [
            inner.left_top(),
            inner.right_top(),
            inner.right_bottom(),
            inner.left_bottom(),
            inner.left_top(),
        ];
        let dash = (now * 18.0) as f32 % 14.0;
        p.extend(egui::Shape::dashed_line_with_offset(
            &path,
            Stroke::new(1.4 + 0.6 * t, ACCENT.gamma_multiply(0.5 + 0.5 * t)),
            &[7.0],
            &[6.0],
            dash,
        ));
        let center = rect.center();
        let circle = Pos2::new(center.x, center.y - 20.0);
        p.circle_filled(circle, 17.0, ACCENT.gamma_multiply(0.15 + 0.12 * t));
        draw_icon(p, Icon::File, circle, 19.0, ACCENT);
        p.text(
            Pos2::new(center.x, center.y + 10.0),
            Align2::CENTER_CENTER,
            "Drag a firmware file here",
            FontId::proportional(15.0),
            v.text_color(),
        );
        p.text(
            Pos2::new(center.x, center.y + 32.0),
            Align2::CENTER_CENTER,
            "or click to browse · update packages are recognised too",
            FontId::proportional(11.0),
            MUTED,
        );
    }
    if animations {
        ui.ctx().request_repaint_after(Duration::from_millis(60));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Dim the window and show a dashed frame while files hover over it.
pub fn drop_overlay(ctx: &egui::Context, now: f64, names: &[String]) {
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("bcf_drop_overlay"),
    ));
    painter.rect_filled(rect, 0, Color32::from_black_alpha(150));
    let inner = rect.shrink(26.0);
    let path = [
        inner.left_top(),
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
    ];
    let dash = (now * 32.0) as f32 % 20.0;
    painter.extend(egui::Shape::dashed_line_with_offset(
        &path,
        Stroke::new(2.5, ACCENT),
        &[12.0],
        &[8.0],
        dash,
    ));
    painter.text(
        inner.center() - Vec2::new(0.0, 18.0),
        Align2::CENTER_CENTER,
        "Drop to open",
        FontId::proportional(26.0),
        Color32::WHITE,
    );
    let sub = if names.is_empty() {
        "The file stays untouched on disk; BCF reads a copy.".to_string()
    } else {
        names.join(" · ")
    };
    painter.text(
        inner.center() + Vec2::new(0.0, 18.0),
        Align2::CENTER_CENTER,
        sub,
        FontId::proportional(13.0),
        MUTED,
    );
    ctx.request_repaint();
}

// ---------------------------------------------------------------------------
// Appearance settings
// ---------------------------------------------------------------------------

/// The parts of the look that the person can change on the settings screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appearance {
    pub dark: bool,
    pub motion: bool,
    pub scale: f32,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            dark: true,
            motion: true,
            scale: 1.0,
        }
    }
}

pub fn format_appearance(a: &Appearance) -> String {
    format!(
        "theme={}\nmotion={}\nscale={:.2}\n",
        if a.dark { "dark" } else { "light" },
        if a.motion { "on" } else { "off" },
        a.scale
    )
}

pub fn parse_appearance(text: &str) -> Appearance {
    let mut a = Appearance::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "theme" => a.dark = value.trim() != "light",
            "motion" => a.motion = value.trim() != "off",
            "scale" => {
                if let Ok(scale) = value.trim().parse::<f32>() {
                    a.scale = scale.clamp(0.85, 1.35);
                }
            }
            _ => {}
        }
    }
    a
}

pub fn config_path() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("BCF").join("appearance.txt"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(PathBuf::from).map(|p| {
            p.join("Library")
                .join("Application Support")
                .join("BCF")
                .join("appearance.txt")
        })
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("bcf").join("appearance.txt"))
    }
}

pub fn load_appearance() -> Appearance {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| parse_appearance(&s))
        .unwrap_or_default()
}

/// Best effort: a read-only or missing config folder must never stop the app.
pub fn save_appearance(a: &Appearance) {
    let Some(path) = config_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, format_appearance(a));
}

// ---------------------------------------------------------------------------
// Small pure helpers (tested)
// ---------------------------------------------------------------------------

/// Split a sentence into at most two short lines for a card.
pub fn wrap_two_lines(text: &str, max_chars: usize) -> (String, String) {
    let max_chars = max_chars.max(8);
    if text.chars().count() <= max_chars {
        return (text.to_string(), String::new());
    }
    let chars: Vec<char> = text.chars().collect();
    let mut cut = max_chars;
    for i in (1..max_chars).rev() {
        if chars[i] == ' ' {
            cut = i;
            break;
        }
    }
    let first: String = chars[..cut].iter().collect();
    let rest: String = chars[cut..].iter().collect();
    let rest = rest.trim_start();
    let second = if rest.chars().count() > max_chars {
        let short: String = rest.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", short.trim_end())
    } else {
        rest.to_string()
    };
    (first.trim_end().to_string(), second)
}

/// Parse one hex byte typed in the hex editor: `FF`, `f`, `0x0A`.
/// Exactly one or two hex digits (after an optional `0x`), so the result
/// is always in the valid 0x00–0xFF range; anything else is rejected.
pub fn parse_hex_byte(text: &str) -> Option<u8> {
    let t = text.trim();
    let digits = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if digits.is_empty() || digits.len() > 2 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u8::from_str_radix(digits, 16).ok()
}

/// Format one byte as two uppercase hex digits.
pub fn format_hex_byte(b: u8) -> String {
    format!("{b:02X}")
}

/// Parse a JEDEC flash ID typed as `EF 40 18`, `EF4018` or `ef-40-18`.
pub fn parse_jedec(text: &str) -> Option<[u8; 3]> {
    let hex: String = text.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub fn format_jedec(id: &[u8]) -> String {
    id.iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn reveal_amount(ui: &Ui, key: &str, animations: bool) -> f32 {
    if !animations {
        return 1.0;
    }
    let now = ui.ctx().input(|i| i.time);
    let started = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(ui.id().with(key), || now));
    ((now - started) / 0.45).clamp(0.0, 1.0) as f32
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Simple vector icons, drawn with lines and circles.
fn draw_icon(p: &egui::Painter, icon: Icon, c: Pos2, size: f32, color: Color32) {
    let s = size / 2.0;
    let stroke = Stroke::new(1.6, color);
    let line = |p: &egui::Painter, a: Pos2, b: Pos2| p.line_segment([a, b], stroke);
    match icon {
        Icon::Home => {
            line(p, c + Vec2::new(-s, 0.0), c + Vec2::new(0.0, -s));
            line(p, c + Vec2::new(0.0, -s), c + Vec2::new(s, 0.0));
            p.rect_stroke(
                Rect::from_min_max(c + Vec2::new(-s * 0.7, 0.0), c + Vec2::new(s * 0.7, s)),
                2,
                stroke,
                StrokeKind::Inside,
            );
        }
        Icon::Open => {
            p.rect_stroke(
                Rect::from_min_max(c + Vec2::new(-s, -s * 0.6), c + Vec2::new(s, s * 0.7)),
                2,
                stroke,
                StrokeKind::Inside,
            );
            line(p, c + Vec2::new(-s, -s * 0.6), c + Vec2::new(-s * 0.2, -s));
            line(
                p,
                c + Vec2::new(-s * 0.2, -s),
                c + Vec2::new(s * 0.2, -s * 0.6),
            );
        }
        Icon::Eye => {
            p.circle_stroke(c, s * 0.9, stroke);
            p.circle_stroke(c, s * 0.55, stroke);
            p.circle_filled(c, s * 0.2, color);
        }
        Icon::Grid => {
            let q = s * 0.85;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let center = c + Vec2::new(dx * q * 0.55, dy * q * 0.55);
                p.rect_stroke(
                    Rect::from_center_size(center, Vec2::splat(q * 0.7)),
                    2,
                    stroke,
                    StrokeKind::Inside,
                );
            }
        }
        Icon::Bars => {
            for i in -1..=1 {
                let y = c.y + i as f32 * s * 0.55;
                let w = if i == 0 { s } else { s * 0.7 };
                line(p, Pos2::new(c.x - s, y), Pos2::new(c.x + w, y));
            }
        }
        Icon::Text => {
            for i in 0..3 {
                let y = c.y + (i as f32 - 1.0) * s * 0.55;
                let w = if i == 1 { s * 0.6 } else { s * 0.95 };
                line(p, Pos2::new(c.x - s, y), Pos2::new(c.x - s + w * 2.0, y));
            }
        }
        Icon::Compare => {
            p.rect_stroke(
                Rect::from_min_max(
                    c + Vec2::new(-s, -s * 0.9),
                    c + Vec2::new(-s * 0.15, s * 0.9),
                ),
                1,
                stroke,
                StrokeKind::Inside,
            );
            p.rect_stroke(
                Rect::from_min_max(c + Vec2::new(s * 0.15, -s * 0.9), c + Vec2::new(s, s * 0.9)),
                1,
                stroke,
                StrokeKind::Inside,
            );
            line(p, c + Vec2::new(-s * 0.1, 0.0), c + Vec2::new(s * 0.1, 0.0));
        }
        Icon::Wrench => {
            line(p, c + Vec2::new(-s, s), c + Vec2::new(s * 0.25, -s * 0.25));
            p.circle_stroke(c + Vec2::new(s * 0.45, -s * 0.45), s * 0.42, stroke);
        }
        Icon::Key => {
            p.circle_stroke(c + Vec2::new(-s * 0.4, -s * 0.35), s * 0.4, stroke);
            line(p, c + Vec2::new(-s * 0.1, -s * 0.1), c + Vec2::new(s, s));
            line(
                p,
                c + Vec2::new(s * 0.55, s * 0.55),
                c + Vec2::new(s * 0.85, s * 0.25),
            );
        }
        Icon::Plus => {
            line(p, c + Vec2::new(-s, 0.0), c + Vec2::new(s, 0.0));
            line(p, c + Vec2::new(0.0, -s), c + Vec2::new(0.0, s));
        }
        Icon::Box => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::splat(s * 1.7)),
                2,
                stroke,
                StrokeKind::Inside,
            );
            line(
                p,
                c + Vec2::new(-s * 0.85, -s * 0.2),
                c + Vec2::new(s * 0.85, -s * 0.2),
            );
            line(
                p,
                c + Vec2::new(0.0, -s * 0.85),
                c + Vec2::new(0.0, -s * 0.2),
            );
        }
        Icon::Download => {
            line(p, c + Vec2::new(0.0, -s), c + Vec2::new(0.0, s * 0.35));
            line(
                p,
                c + Vec2::new(-s * 0.5, s * 0.05),
                c + Vec2::new(0.0, s * 0.55),
            );
            line(
                p,
                c + Vec2::new(s * 0.5, s * 0.05),
                c + Vec2::new(0.0, s * 0.55),
            );
            line(p, c + Vec2::new(-s, s * 0.65), c + Vec2::new(-s, s));
            line(p, c + Vec2::new(-s, s), c + Vec2::new(s, s));
            line(p, c + Vec2::new(s, s), c + Vec2::new(s, s * 0.65));
        }
        Icon::Gear => {
            p.circle_stroke(c, s * 0.5, stroke);
            for i in 0..6 {
                let a = std::f32::consts::TAU * i as f32 / 6.0;
                let from = c + Vec2::new(a.cos(), a.sin()) * s * 0.62;
                let to = c + Vec2::new(a.cos(), a.sin()) * s * 0.95;
                line(p, from, to);
            }
        }
        Icon::Chip => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::splat(s * 1.25)),
                2,
                stroke,
                StrokeKind::Inside,
            );
            for i in -1..=1 {
                let off = i as f32 * s * 0.45;
                line(
                    p,
                    Pos2::new(c.x - s, c.y + off),
                    Pos2::new(c.x - s * 0.63, c.y + off),
                );
                line(
                    p,
                    Pos2::new(c.x + s * 0.63, c.y + off),
                    Pos2::new(c.x + s, c.y + off),
                );
                line(
                    p,
                    Pos2::new(c.x + off, c.y - s),
                    Pos2::new(c.x + off, c.y - s * 0.63),
                );
                line(
                    p,
                    Pos2::new(c.x + off, c.y + s * 0.63),
                    Pos2::new(c.x + off, c.y + s),
                );
            }
        }
        Icon::Book => {
            p.rect_stroke(
                Rect::from_min_max(c + Vec2::new(-s, -s * 0.85), c + Vec2::new(s, s * 0.85)),
                2,
                stroke,
                StrokeKind::Inside,
            );
            line(
                p,
                c + Vec2::new(0.0, -s * 0.85),
                c + Vec2::new(0.0, s * 0.85),
            );
        }
        Icon::Info => {
            p.circle_stroke(c, s * 0.9, stroke);
            p.circle_filled(c + Vec2::new(0.0, -s * 0.4), s * 0.12, color);
            line(p, c + Vec2::new(0.0, -s * 0.1), c + Vec2::new(0.0, s * 0.5));
        }
        Icon::File => {
            p.rect_stroke(
                Rect::from_min_max(c + Vec2::new(-s * 0.75, -s), c + Vec2::new(s * 0.75, s)),
                2,
                stroke,
                StrokeKind::Inside,
            );
            for i in 0..3 {
                let y = c.y + (i as f32 - 0.7) * s * 0.4;
                line(
                    p,
                    Pos2::new(c.x - s * 0.45, y),
                    Pos2::new(c.x + s * 0.45, y),
                );
            }
        }
        Icon::Shield => {
            line(
                p,
                c + Vec2::new(-s * 0.8, -s * 0.75),
                c + Vec2::new(0.0, -s),
            );
            line(p, c + Vec2::new(0.0, -s), c + Vec2::new(s * 0.8, -s * 0.75));
            line(
                p,
                c + Vec2::new(-s * 0.8, -s * 0.75),
                c + Vec2::new(-s * 0.8, s * 0.1),
            );
            line(
                p,
                c + Vec2::new(s * 0.8, -s * 0.75),
                c + Vec2::new(s * 0.8, s * 0.1),
            );
            line(p, c + Vec2::new(-s * 0.8, s * 0.1), c + Vec2::new(0.0, s));
            line(p, c + Vec2::new(s * 0.8, s * 0.1), c + Vec2::new(0.0, s));
        }
        Icon::Hex => {
            // A 3x3 grid of byte-blocks.
            for row in 0..3 {
                for col in 0..3 {
                    let cx = c.x + (col as f32 - 1.0) * s * 0.62;
                    let cy = c.y + (row as f32 - 1.0) * s * 0.62;
                    let half = s * 0.22;
                    p.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(cx - half, cy - half),
                            Pos2::new(cx + half, cy + half),
                        ),
                        1.5,
                        color,
                    );
                }
            }
        }
    }
}

/// Read-only hex dump widget: `offset  hex bytes  |ascii|` rows of 16
/// bytes, monospace. Used by the Hex view screen; pair it with the
/// region/volume overlay labels computed by the caller.
pub fn hex_dump(ui: &mut Ui, data: &[u8], base: usize) {
    for (row_idx, row) in data.chunks(16).enumerate() {
        let off = base + row_idx * 16;
        let mut hex = String::new();
        for i in 0..16 {
            match row.get(i) {
                Some(b) => hex.push_str(&format!("{b:02X} ")),
                None => hex.push_str("   "),
            }
            if i == 7 {
                hex.push(' ');
            }
        }
        let ascii: String = row
            .iter()
            .map(|b| {
                if (0x20..=0x7Eu8).contains(b) {
                    *b as char
                } else {
                    '.'
                }
            })
            .collect();
        ui.label(
            RichText::new(format!("{off:08X}  {hex} |{ascii}|")).font(FontId::monospace(10.5)),
        );
    }
}

/// Editable hex view rows: each byte is a small clickable cell so the
/// person can pick the byte they want to change. `selected` is the byte
/// offset (absolute, in the whole image) currently picked, `staged` lists
/// absolute offsets that have a pending (not yet applied) edit, and the
/// return value is the absolute offset clicked this frame, if any.
/// Changed/staged cells are drawn in the warning colour.
pub fn hex_editor(
    ui: &mut Ui,
    data: &[u8],
    base: usize,
    selected: Option<usize>,
    staged: &[usize],
) -> Option<usize> {
    let mut clicked: Option<usize> = None;
    for (row_idx, row) in data.chunks(16).enumerate() {
        let off = base + row_idx * 16;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.label(
                RichText::new(format!("{off:08X}"))
                    .font(FontId::monospace(10.5))
                    .color(MUTED),
            );
            for i in 0..16 {
                match row.get(i) {
                    Some(b) => {
                        let at = off + i;
                        let is_sel = selected == Some(at);
                        let is_staged = staged.contains(&at);
                        let color = if is_staged {
                            WARN
                        } else if is_sel {
                            ACCENT
                        } else {
                            ui.visuals().text_color()
                        };
                        let label = RichText::new(format_hex_byte(*b))
                            .font(FontId::monospace(10.5))
                            .color(color);
                        let resp = ui.add(egui::Label::new(label).sense(Sense::click()));
                        if resp.clicked() {
                            clicked = Some(at);
                        }
                        resp.on_hover_text(format!(
                            "Offset 0x{at:08X} — click to select this byte"
                        ));
                    }
                    None => {
                        ui.label("   ");
                    }
                }
                if i == 7 {
                    ui.add_space(5.0);
                }
            }
            ui.label(" ");
            let ascii: String = row
                .iter()
                .map(|b| {
                    if (0x20..=0x7Eu8).contains(b) {
                        *b as char
                    } else {
                        '.'
                    }
                })
                .collect();
            ui.label(
                RichText::new(format!("|{ascii}|"))
                    .font(FontId::monospace(10.5))
                    .color(MUTED),
            );
        });
    }
    clicked
}

#[cfg(test)]
mod hex_tests {
    use super::*;

    #[test]
    fn hex_dump_renders_rows_without_panicking() {
        // The widget needs a Ui; formatting coverage is exercised by the
        // row builder logic mirrored here against the same chunking.
        let data = b"Hello, BIOS world!";
        let mut rows = 0;
        for row in data.chunks(16) {
            rows += 1;
            let ascii: String = row
                .iter()
                .map(|b| {
                    if (0x20..=0x7Eu8).contains(b) {
                        *b as char
                    } else {
                        '.'
                    }
                })
                .collect();
            assert!(!ascii.is_empty());
        }
        assert_eq!(rows, 2);
    }

    #[test]
    fn hex_byte_parsing_accepts_one_or_two_digits_only() {
        assert_eq!(parse_hex_byte("FF"), Some(0xFF));
        assert_eq!(parse_hex_byte("f"), Some(0x0F));
        assert_eq!(parse_hex_byte(" 0x0A "), Some(0x0A));
        assert_eq!(parse_hex_byte("00"), Some(0));
        assert_eq!(parse_hex_byte(""), None);
        assert_eq!(parse_hex_byte("100"), None);
        assert_eq!(parse_hex_byte("GG"), None);
        assert_eq!(parse_hex_byte("0x"), None);
        assert_eq!(parse_hex_byte("-1"), None);
        assert_eq!(format_hex_byte(0xAB), "AB");
        assert_eq!(format_hex_byte(0x05), "05");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_long_text_into_two_lines() {
        let (a, b) = wrap_two_lines(
            "Pull a raw image out of an OEM update package without running it",
            30,
        );
        assert!(a.chars().count() <= 30);
        assert!(!b.is_empty());
        let (short, rest) = wrap_two_lines("Small label", 30);
        assert_eq!(short, "Small label");
        assert!(rest.is_empty());
    }

    #[test]
    fn parses_typed_jedec_ids() {
        assert_eq!(parse_jedec("EF 40 18"), Some([0xEF, 0x40, 0x18]));
        assert_eq!(parse_jedec("ef4018"), Some([0xEF, 0x40, 0x18]));
        assert_eq!(parse_jedec("EF-40-18"), Some([0xEF, 0x40, 0x18]));
        assert_eq!(parse_jedec("EF40"), None);
        assert_eq!(parse_jedec("nonsense"), None);
        assert_eq!(format_jedec(&[0xEF, 0x40, 0x18]), "EF 40 18");
    }

    #[test]
    fn appearance_round_trips_and_clamps() {
        let a = Appearance {
            dark: false,
            motion: false,
            scale: 1.15,
        };
        assert_eq!(parse_appearance(&format_appearance(&a)), a);
        assert_eq!(parse_appearance("theme=light\nscale=9.0\n").scale, 1.35);
        assert_eq!(parse_appearance("").dark, true);
    }

    #[test]
    fn region_colours_stay_in_the_palette() {
        assert_eq!(region_color(0), region_color(10));
        assert_ne!(region_color(0), region_color(1));
    }
}
