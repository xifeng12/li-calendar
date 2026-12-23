//! Shared calendar painter for popup/desktop HWNDs.
//! Layout follows the original Windows calendar chrome: date header, toolbar,
//! month nav, compact circular cells, and a sectioned footer.

use super::d2d::{color, D2dCtx};
use crate::app::DualEventAnim;
use crate::calendar::{BadgeVariant, DayEventKind, MonthModel, SelectedDetail};
use crate::weather::WeatherIcon;
use chrono::NaiveDate;
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::Vector2;

const PAD: f32 = 16.0;
const HEADER_H: f32 = 52.0;
const HEADER_GAP: f32 = 16.0;
const NAV_H: f32 = 28.0;
const NAV_GAP: f32 = 8.0;
const WEEK_H: f32 = 28.0;
/// Reserved footer band — tall enough for per-item festival rows + wrapped 宜/忌.
const FOOTER_H: f32 = 200.0;
const BTN: f32 = 28.0;
const TOOL_BTN: f32 = 26.0;
const TOOL_STEP: f32 = 30.0;
const CELL_CIRCLE: f32 = 40.0;
const MARK_SIZE: f32 = 9.0;
const MARK_INSET: f32 = MARK_SIZE * 0.5 + 2.0;
/// Tint over the DWM backdrop. Worst cases for small captions: dark over a white
/// window, and light over a black one, which turns light acrylic mid-gray.
const BACKDROP_TINT_DARK: f32 = 0.75;
const BACKDROP_TINT_LIGHT: f32 = 0.85;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    None,
    JumpDate,
    Theme,
    Pin,
    Notifications,
    Settings,
    Close,
    Today,
    Prev,
    Next,
    Cell(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    None,
    JumpDate,
    Theme,
    Pin,
    Notifications,
    Settings,
    Close,
    Today,
    Prev,
    Next,
    Cell(usize),
}

pub struct ChromeLayout {
    pub pad: f32,
    pub header_top: f32,
    pub header_h: f32,
    pub nav_top: f32,
    pub nav_h: f32,
    pub week_top: f32,
    pub week_h: f32,
    pub grid_top: f32,
    pub grid_bottom: f32,
    pub cell_w: f32,
    pub cell_h: f32,
    pub footer_top: f32,
    pub footer_h: f32,
}

impl ChromeLayout {
    pub fn compute(width: f32, height: f32, footer_visible: bool, interactive: bool) -> Self {
        let header_h = if interactive { HEADER_H } else { 44.0 };
        let nav_h = NAV_H;
        let footer_h = if footer_visible { FOOTER_H } else { 0.0 };
        let header_top = 12.0;
        let nav_top = header_top + header_h + if interactive { HEADER_GAP } else { 8.0 };
        let week_top = nav_top + nav_h + NAV_GAP;
        let grid_top = week_top + WEEK_H;
        let footer_top = if footer_visible {
            height - PAD - footer_h
        } else {
            height - 8.0
        };
        let grid_bottom = if footer_visible {
            footer_top - 12.0
        } else {
            height - 8.0
        };
        let cell_w = ((width - PAD * 2.0) / 7.0).max(1.0);
        let cell_h = ((grid_bottom - grid_top) / 6.0).max(1.0);
        Self {
            pad: PAD,
            header_top,
            header_h,
            nav_top,
            nav_h,
            week_top,
            week_h: WEEK_H,
            grid_top,
            grid_bottom,
            cell_w,
            cell_h,
            footer_top,
            footer_h,
        }
    }

    fn toolbar_centers(&self, width: f32) -> [(Hover, f32, f32); 5] {
        let cy = self.header_top + self.header_h * 0.5;
        let close_cx = width - self.pad - TOOL_BTN * 0.5;
        let settings_cx = close_cx - TOOL_STEP;
        let bell_cx = settings_cx - TOOL_STEP;
        let pin_cx = bell_cx - TOOL_STEP;
        let theme_cx = pin_cx - TOOL_STEP;
        [
            (Hover::Theme, theme_cx, cy),
            (Hover::Pin, pin_cx, cy),
            (Hover::Notifications, bell_cx, cy),
            (Hover::Settings, settings_cx, cy),
            (Hover::Close, close_cx, cy),
        ]
    }

    fn nav_centers(&self, width: f32) -> [(Hover, f32, f32); 3] {
        let cy = self.nav_top + self.nav_h * 0.5;
        let next_cx = width - self.pad - BTN * 0.5;
        let prev_cx = next_cx - BTN - 4.0;
        let today_cx = prev_cx - BTN - 4.0;
        [
            (Hover::Today, today_cx, cy),
            (Hover::Prev, prev_cx, cy),
            (Hover::Next, next_cx, cy),
        ]
    }
}

pub struct PaintView<'a> {
    pub dark: bool,
    pub interactive: bool,
    /// Let the DWM backdrop show through the background.
    pub translucent: bool,
    pub pinned: bool,
    pub hover: Hover,
    pub footer_visible: bool,
    pub footer_festival: bool,
    pub footer_yiji: bool,
    pub footer_countdown: bool,
    pub reduce_motion: bool,
    pub now_ms: u64,
    pub dual_anim: DualEventAnim,
    pub weather: Option<&'a HashMap<NaiveDate, WeatherIcon>>,
    /// Real Open-Meteo max/min for the selected day; None when weather off or no data.
    pub weather_status: &'a str,
    pub selected_temp: Option<(f64, f64)>,
}

pub unsafe fn paint_month(
    ctx: &D2dCtx,
    model: &MonthModel,
    width: f32,
    height: f32,
    view: &PaintView<'_>,
) -> Result<()> {
    let Some(rt) = ctx.render.as_ref() else {
        return Ok(());
    };
    let footer_draw = view.footer_visible && view.interactive;
    let layout = ChromeLayout::compute(width, height, footer_draw, view.interactive);

    rt.BeginDraw();
    let palette = Palette::new(view.dark);
    let tint = match (view.translucent, view.dark) {
        (false, _) => palette.bg.a,
        (true, true) => BACKDROP_TINT_DARK,
        (true, false) => BACKDROP_TINT_LIGHT,
    };
    let background = D2D1_COLOR_F { a: tint, ..palette.bg };
    rt.Clear(Some(&background as *const _));
    // ClearType needs an opaque surface behind the text.
    rt.SetTextAntialiasMode(if view.translucent {
        D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
    } else {
        D2D1_TEXT_ANTIALIAS_MODE_DEFAULT
    });

    let brush_text = rt.CreateSolidColorBrush(&palette.text, None)?;
    let brush_muted = rt.CreateSolidColorBrush(&palette.muted, None)?;
    let brush_sec = rt.CreateSolidColorBrush(&palette.sec, None)?;
    let brush_accent = rt.CreateSolidColorBrush(&palette.accent, None)?;
    let brush_on_accent = rt.CreateSolidColorBrush(&palette.on_accent, None)?;
    let brush_other = rt.CreateSolidColorBrush(&palette.other, None)?;
    let brush_hover = rt.CreateSolidColorBrush(&palette.hover, None)?;
    let brush_btn = rt.CreateSolidColorBrush(&palette.btn, None)?;
    let brush_jieqi = rt.CreateSolidColorBrush(&palette.jieqi, None)?;
    let brush_footer = rt.CreateSolidColorBrush(&palette.footer_bg, None)?;
    let brush_line = rt.CreateSolidColorBrush(&palette.line, None)?;
    let brush_yi = rt.CreateSolidColorBrush(&palette.yi, None)?;
    let brush_yi_bg = rt.CreateSolidColorBrush(&palette.yi_bg, None)?;
    let brush_ji = rt.CreateSolidColorBrush(&palette.ji, None)?;
    let brush_ji_bg = rt.CreateSolidColorBrush(&palette.ji_bg, None)?;

    let title_fmt = make_format(
        &ctx.dwrite,
        16.0,
        DWRITE_FONT_WEIGHT_MEDIUM,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let sub_fmt = make_format(
        &ctx.dwrite,
        13.0,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let nav_fmt = make_format(
        &ctx.dwrite,
        14.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let week_fmt = make_format(
        &ctx.dwrite,
        13.0,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let day_fmt = make_format(
        &ctx.dwrite,
        13.0,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let cap_fmt = make_format(
        &ctx.dwrite,
        10.0,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let cap_bold_fmt = make_format(
        &ctx.dwrite,
        10.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let badge_fmt = make_format(
        &ctx.dwrite,
        8.0,
        DWRITE_FONT_WEIGHT_BOLD,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let today_fmt = make_format(
        &ctx.dwrite,
        12.0,
        DWRITE_FONT_WEIGHT_MEDIUM,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let foot_fmt = make_format(
        &ctx.dwrite,
        13.0,
        DWRITE_FONT_WEIGHT_MEDIUM,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let yi_fmt = make_format(
        &ctx.dwrite,
        12.0,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    )?;
    let badge_label_fmt = make_format(
        &ctx.dwrite,
        11.0,
        DWRITE_FONT_WEIGHT_BOLD,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;

    let toolbar_reserve = if view.interactive {
        TOOL_BTN + TOOL_STEP * 4.0 + 6.0
    } else {
        0.0
    };
    draw_text(
        rt,
        &ctx.dwrite,
        &model.selected_title,
        &title_fmt,
        &brush_text,
        layout.pad,
        layout.header_top,
        (width - layout.pad * 2.0 - toolbar_reserve).max(120.0),
        22.0,
    )?;
    draw_text(
        rt,
        &ctx.dwrite,
        &model.lunar_subtitle,
        &sub_fmt,
        &brush_sec,
        layout.pad,
        layout.header_top + 24.0,
        (width - layout.pad * 2.0 - toolbar_reserve).max(120.0),
        20.0,
    )?;

    if view.interactive {
        for (kind, cx, cy) in layout.toolbar_centers(width) {
            let hovered = view.hover == kind;
            let button_bg = if hovered { &brush_hover } else { &brush_btn };
            fill_circle(rt, cx, cy, TOOL_BTN * 0.5, button_bg);
            let icon_brush = if kind == Hover::Pin && view.pinned {
                &brush_accent
            } else {
                &brush_text
            };
            match kind {
                Hover::Theme => {
                    if view.dark {
                        draw_sun(rt, cx, cy, icon_brush)?;
                    } else {
                        draw_moon(rt, &ctx.factory, cx, cy, icon_brush)?;
                    }
                }
                Hover::Pin => draw_pin(rt, cx, cy, icon_brush, view.pinned)?,
                Hover::Notifications => draw_bell(rt, cx, cy, icon_brush),
                Hover::Settings => draw_gear(rt, cx, cy, icon_brush),
                Hover::Close => draw_chevron_down(rt, cx, cy, icon_brush),
                _ => {}
            }
        }
        let tip = match view.hover {
            Hover::Theme if view.dark => "切换到浅色主题",
            Hover::Theme => "切换到深色主题",
            Hover::Pin if view.pinned => "取消置顶",
            Hover::Pin => "置顶月历",
            Hover::Notifications => "打开 Windows 通知中心",
            Hover::Settings => "打开设置",
            Hover::Close => "收起到托盘",
            _ => view.weather_status,
        };
        if !tip.is_empty() {
            draw_text(rt, &ctx.dwrite, tip, &today_fmt, &brush_text,
                width - layout.pad - 164.0, layout.header_top + 42.0, 164.0, 21.0)?;
        }
    }

    draw_text(
        rt,
        &ctx.dwrite,
        &model.title,
        &nav_fmt,
        &brush_text,
        layout.pad + 4.0,
        layout.nav_top,
        width * 0.5,
        layout.nav_h,
    )?;
    if view.interactive {
        let arrow_x = layout.pad + if model.month < 10 { 92.0 } else { 101.0 };
        let highlight = view.hover == Hover::JumpDate;
        draw_chevron_down(rt, arrow_x, layout.nav_top + layout.nav_h * 0.5,
            if highlight { &brush_accent } else { &brush_sec });
        if highlight {
            draw_text(rt, &ctx.dwrite, "跳转日期", &week_fmt, &brush_accent,
                arrow_x + 12.0, layout.nav_top, 68.0, layout.nav_h)?;
        }
        for (kind, cx, cy) in layout.nav_centers(width) {
            if view.hover == kind {
                fill_circle(rt, cx, cy, BTN * 0.5, &brush_hover);
            }
            match kind {
                Hover::Today => {
                    draw_text(
                        rt,
                        &ctx.dwrite,
                        "今",
                        &today_fmt,
                        &brush_text,
                        cx - BTN * 0.5,
                        cy - BTN * 0.5,
                        BTN,
                        BTN,
                    )?;
                }
                Hover::Prev => draw_caret(rt, cx, cy, true, &brush_text),
                Hover::Next => draw_caret(rt, cx, cy, false, &brush_text),
                _ => {}
            }
        }
    }

    for (i, label) in model.weekday_labels.iter().enumerate() {
        let x = layout.pad + i as f32 * layout.cell_w;
        draw_text(
            rt,
            &ctx.dwrite,
            label,
            &week_fmt,
            &brush_text,
            x,
            layout.week_top,
            layout.cell_w,
            layout.week_h,
        )?;
    }

    for (idx, cell) in model.cells.iter().enumerate() {
        let row = (idx / 7) as f32;
        let col = (idx % 7) as f32;
        let slot_x = layout.pad + col * layout.cell_w;
        let slot_y = layout.grid_top + row * layout.cell_h;
        let weather = view.weather.and_then(|map| map.get(&cell.date));
        let mut cx = slot_x + layout.cell_w * 0.5;
        let mut cy = slot_y + layout.cell_h * 0.5;
        let mut radius = (CELL_CIRCLE * 0.5).min(layout.cell_w * 0.5 - 1.0).min(layout.cell_h * 0.5 - 1.0);
        // Keep the original text measure even when the compact desktop ring shrinks.
        let text_radius = radius;
        let dual = cell.events.len() > 1;
        if let Some(icon) = weather {
            // Reserve the slot corner, leaving room at right for the badge and below for marks.
            let size = 16.0_f32.min(layout.cell_h / 3.0);
            let inset = size * 0.5;
            cx += 3.0;
            if !dual {
                cy += 4.0;
            }
            radius = radius.min(slot_x + layout.cell_w - cx - 2.0)
                .min(slot_y + layout.cell_h - cy - 1.0)
                .min((cx - slot_x - inset).hypot(cy - slot_y - inset) - inset - 1.5);
            draw_weather_icon(rt, *icon, slot_x + inset, slot_y + inset, size, view.dark)?;
        }

        if dual {
            radius = radius.min(dual_ring_limit(layout.cell_w, layout.cell_h, cx - slot_x));
        }
        let hovered = view.hover == Hover::Cell(idx);
        if cell.is_today {
            fill_circle(rt, cx, cy, radius, &brush_accent);
        } else if hovered {
            fill_circle(rt, cx, cy, radius, &brush_hover);
        }
        if cell.is_selected && !cell.is_today {
            let ring: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&palette.accent, None)?;
            let el = D2D1_ELLIPSE {
                point: Vector2 { X: cx, Y: cy },
                radiusX: radius,
                radiusY: radius,
            };
            rt.DrawEllipse(&el, &ring, 1.4, None);
        }

        let day_brush = if cell.is_today {
            &brush_on_accent
        } else if cell.in_month {
            &brush_text
        } else {
            &brush_other
        };
        draw_text(
            rt,
            &ctx.dwrite,
            &cell.day.to_string(),
            &day_fmt,
            day_brush,
            cx - text_radius,
            cy - 14.0,
            text_radius * 2.0,
            16.0,
        )?;

        let cap_text = cell_caption(cell, view, model);
        if !cap_text.is_empty() {
            let fade = caption_fade_alpha(cell, view);
            let cap_brush = if cell.is_today {
                rt.CreateSolidColorBrush(
                    &color(palette.on_accent.r, palette.on_accent.g, palette.on_accent.b, fade),
                    None,
                )?
            } else if cell.has_jieqi {
                rt.CreateSolidColorBrush(&color(palette.jieqi.r, palette.jieqi.g, palette.jieqi.b, fade), None)?
            } else if cell.in_month {
                rt.CreateSolidColorBrush(&color(palette.lunar.r, palette.lunar.g, palette.lunar.b, fade), None)?
            } else {
                rt.CreateSolidColorBrush(&color(palette.other.r, palette.other.g, palette.other.b, fade), None)?
            };
            let fmt = if cell.has_jieqi { &cap_bold_fmt } else { &cap_fmt };
            // Lift caption slightly when dual marks sit under the circle.
            let cap_y = if dual { cy - 1.0 } else { cy + 1.0 };
            draw_text(
                rt,
                &ctx.dwrite,
                &cap_text,
                fmt,
                &cap_brush,
                cx - text_radius,
                cap_y,
                text_radius * 2.0,
                14.0,
            )?;
        }

        if !cell.badge_text.is_empty() {
            let (bg, fg) = match cell.badge_variant {
                BadgeVariant::Rest => (
                    rt.CreateSolidColorBrush(&palette.rest_bg, None)?,
                    rt.CreateSolidColorBrush(&palette.rest_fg, None)?,
                ),
                BadgeVariant::Work => (
                    rt.CreateSolidColorBrush(&palette.work_bg, None)?,
                    rt.CreateSolidColorBrush(&palette.work_fg, None)?,
                ),
                BadgeVariant::None => (
                    rt.CreateSolidColorBrush(&palette.btn, None)?,
                    rt.CreateSolidColorBrush(&palette.muted, None)?,
                ),
            };
            let bx = cx + radius - 4.0;
            let by = cy - radius + 4.0;
            fill_circle(rt, bx, by, 6.0, &bg);
            draw_text(
                rt,
                &ctx.dwrite,
                &cell.badge_text,
                &badge_fmt,
                &fg,
                bx - 6.0,
                by - 6.0,
                12.0,
                12.0,
            )?;
        }

        // Dual-event marks: distinct festival / memorial / jieqi glyphs under the cell.
        if dual {
            paint_dual_event_marks(
                rt,
                cell,
                view,
                slot_x,
                slot_y + layout.cell_h - MARK_INSET,
                layout.cell_w,
                &palette,
            )?;
        }

    }

    if footer_draw {
        let fx = layout.pad;
        let fy = layout.footer_top;
        let fw = width - layout.pad * 2.0;
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: fx,
                top: fy,
                right: fx + fw,
                bottom: fy + layout.footer_h,
            },
            radiusX: 8.0,
            radiusY: 8.0,
        };
        rt.FillRoundedRectangle(&rr, &brush_footer);
        paint_footer(
            rt,
            &ctx.dwrite,
            &foot_fmt,
            &yi_fmt,
            &badge_label_fmt,
            &brush_text,
            &brush_sec,
            &brush_accent,
            &brush_line,
            &brush_yi,
            &brush_yi_bg,
            &brush_ji,
            &brush_ji_bg,
            &model.selected_detail,
            view,
            fx + 12.0,
            fy + 10.0,
            fw - 24.0,
        )?;
    }

    let _ = brush_muted;
    let _ = brush_jieqi;
    rt.EndDraw(None, None)?;
    Ok(())
}

pub(super) struct Palette {
    pub(super) bg: D2D1_COLOR_F,
    pub(super) text: D2D1_COLOR_F,
    pub(super) muted: D2D1_COLOR_F,
    sec: D2D1_COLOR_F,
    pub(super) accent: D2D1_COLOR_F,
    pub(super) on_accent: D2D1_COLOR_F,
    other: D2D1_COLOR_F,
    /// Switch background when off.
    pub(super) track: D2D1_COLOR_F,
    pub(super) hover: D2D1_COLOR_F,
    pub(super) btn: D2D1_COLOR_F,
    jieqi: D2D1_COLOR_F,
    lunar: D2D1_COLOR_F,
    footer_bg: D2D1_COLOR_F,
    line: D2D1_COLOR_F,
    yi: D2D1_COLOR_F,
    yi_bg: D2D1_COLOR_F,
    pub(super) ji: D2D1_COLOR_F,
    ji_bg: D2D1_COLOR_F,
    rest_bg: D2D1_COLOR_F,
    rest_fg: D2D1_COLOR_F,
    work_bg: D2D1_COLOR_F,
    work_fg: D2D1_COLOR_F,
}

impl Palette {
    pub(super) fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: color(0.12, 0.12, 0.13, 1.0),
                text: color(1.0, 1.0, 1.0, 1.0),
                muted: color(0.80, 0.80, 0.80, 1.0),
                sec: color(0.80, 0.80, 0.80, 1.0),
                accent: color(0.376, 0.804, 1.0, 1.0),
                on_accent: color(0.0, 0.0, 0.0, 1.0),
                other: color(0.56, 0.56, 0.56, 1.0),
                track: color(0.40, 0.40, 0.40, 1.0),
                hover: color(1.0, 1.0, 1.0, 0.10),
                btn: color(1.0, 1.0, 1.0, 0.05),
                jieqi: color(0.506, 0.780, 0.518, 1.0),
                lunar: color(0.72, 0.72, 0.72, 1.0),
                footer_bg: color(1.0, 1.0, 1.0, 0.05),
                line: color(1.0, 1.0, 1.0, 0.10),
                yi: color(0.506, 0.780, 0.518, 1.0),
                yi_bg: color(0.118, 0.227, 0.184, 1.0),
                ji: color(0.949, 0.545, 0.510, 1.0),
                ji_bg: color(0.235, 0.118, 0.118, 1.0),
                rest_bg: color(0.176, 0.302, 0.176, 1.0),
                rest_fg: color(0.60, 1.0, 0.60, 1.0),
                work_bg: color(0.302, 0.176, 0.184, 1.0),
                work_fg: color(1.0, 0.60, 0.60, 1.0),
            }
        } else {
            Self {
                bg: color(0.973, 0.973, 0.973, 1.0),
                text: color(0.110, 0.110, 0.110, 1.0),
                muted: color(0.365, 0.365, 0.365, 1.0),
                sec: color(0.365, 0.365, 0.365, 1.0),
                accent: color(0.0, 0.404, 0.753, 1.0),
                on_accent: color(1.0, 1.0, 1.0, 1.0),
                other: color(0.443, 0.443, 0.443, 1.0),
                track: color(0.749, 0.749, 0.749, 1.0),
                hover: color(0.0, 0.0, 0.0, 0.05),
                btn: color(0.0, 0.0, 0.0, 0.03),
                jieqi: color(0.180, 0.490, 0.196, 1.0),
                lunar: color(0.365, 0.365, 0.365, 1.0),
                footer_bg: color(0.0, 0.0, 0.0, 0.03),
                line: color(0.0, 0.0, 0.0, 0.06),
                yi: color(0.118, 0.557, 0.243, 1.0),
                yi_bg: color(0.902, 0.957, 0.918, 1.0),
                ji: color(0.851, 0.188, 0.145, 1.0),
                ji_bg: color(0.988, 0.910, 0.902, 1.0),
                rest_bg: color(0.875, 0.965, 0.867, 1.0),
                rest_fg: color(0.063, 0.486, 0.063, 1.0),
                work_bg: color(0.992, 0.906, 0.914, 1.0),
                work_fg: color(0.659, 0.0, 0.0, 1.0),
            }
        }
    }
}

fn memorial_color(dark: bool) -> D2D1_COLOR_F {
    if dark { color(1.0, 0.63, 0.60, 1.0) } else { color(0.70, 0.17, 0.14, 1.0) }
}

/// The captions are 10 DIP, so they get no large-text allowance from WCAG AA.
#[test]
fn small_captions_stay_readable() {
    let luminance = |c: &D2D1_COLOR_F| {
        let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    };
    let contrast = |a: &D2D1_COLOR_F, b: &D2D1_COLOR_F| {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    // Acrylic as captured on Windows 11 24H2: dark over white, light over black.
    for (dark, tint, acrylic) in [(true, BACKDROP_TINT_DARK, 0.60), (false, BACKDROP_TINT_LIGHT, 0.53)] {
        let p = Palette::new(dark);
        assert!(contrast(&p.lunar, &p.bg) >= 4.5 && contrast(&p.other, &p.bg) >= 4.5, "opaque dark={dark}");
        let mix = |v: f32| v * tint + acrylic * (1.0 - tint);
        let glass = color(mix(p.bg.r), mix(p.bg.g), mix(p.bg.b), 1.0);
        for base in [p.bg, glass] {
            let over = |v: f32| v * (1.0 - p.footer_bg.a) + p.footer_bg.r * p.footer_bg.a;
            let footer = color(over(base.r), over(base.g), over(base.b), 1.0);
            assert!(contrast(&memorial_color(dark), &footer) >= 4.5, "memorial dark={dark}");
        }
        assert!(contrast(&p.lunar, &glass) >= 4.5, "lunar on glass dark={dark}");
        assert!(contrast(&p.other, &glass) >= 3.0, "other month on glass dark={dark}");
    }
}

unsafe fn draw_weather_icon(
    rt: &ID2D1HwndRenderTarget,
    icon: WeatherIcon,
    cx: f32,
    cy: f32,
    size: f32,
    dark: bool,
) -> Result<()> {
    let (r, g, b) = match icon {
        WeatherIcon::Clear | WeatherIcon::MainlyClear => (0.95, 0.72, 0.15),
        WeatherIcon::PartlyCloudy | WeatherIcon::Overcast => {
            if dark {
                (0.7, 0.72, 0.76)
            } else {
                (0.55, 0.58, 0.62)
            }
        }
        WeatherIcon::Fog => (0.65, 0.68, 0.7),
        WeatherIcon::Drizzle
        | WeatherIcon::FreezingDrizzle
        | WeatherIcon::Rain
        | WeatherIcon::FreezingRain
        | WeatherIcon::RainShowers => (0.25, 0.5, 0.85),
        WeatherIcon::Snow | WeatherIcon::SnowGrains | WeatherIcon::SnowShowers => (0.55, 0.75, 0.95),
        WeatherIcon::Thunderstorm | WeatherIcon::ThunderstormHail => (0.75, 0.55, 0.15),
        WeatherIcon::Unknown => (0.5, 0.5, 0.5),
    };
    let brush: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(r, g, b, 1.0), None)?;
    let half = size * 0.5;
    match icon {
        WeatherIcon::Clear | WeatherIcon::MainlyClear => {
            let core = half * 0.42;
            let el = D2D1_ELLIPSE {
                point: Vector2 { X: cx, Y: cy },
                radiusX: core,
                radiusY: core,
            };
            rt.FillEllipse(&el, &brush);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                rt.DrawLine(
                    Vector2 {
                        X: cx + a.cos() * (core + 1.2),
                        Y: cy + a.sin() * (core + 1.2),
                    },
                    Vector2 {
                        X: cx + a.cos() * half,
                        Y: cy + a.sin() * half,
                    },
                    &brush,
                    1.6,
                    None,
                );
            }
        }
        WeatherIcon::PartlyCloudy | WeatherIcon::Overcast | WeatherIcon::Fog => {
            if matches!(icon, WeatherIcon::PartlyCloudy) {
                let sun = rt.CreateSolidColorBrush(&color(0.95, 0.72, 0.15, 1.0), None)?;
                fill_circle(rt, cx + half * 0.45, cy - half * 0.4, half * 0.36, &sun);
            }
            // Three overlapping lobes + flat base read as a cloud, not a dot.
            fill_circle(rt, cx - half * 0.35, cy + half * 0.05, half * 0.48, &brush);
            fill_circle(rt, cx + half * 0.15, cy - half * 0.15, half * 0.52, &brush);
            fill_circle(rt, cx + half * 0.45, cy + half * 0.1, half * 0.4, &brush);
            let base = D2D1_ELLIPSE {
                point: Vector2 {
                    X: cx + half * 0.05,
                    Y: cy + half * 0.28,
                },
                radiusX: half * 0.78,
                radiusY: half * 0.32,
            };
            rt.FillEllipse(&base, &brush);
            if matches!(icon, WeatherIcon::Fog) {
                for i in 0..2 {
                    let yy = cy + half * (0.55 + i as f32 * 0.22);
                    rt.DrawLine(
                        Vector2 {
                            X: cx - half * 0.85,
                            Y: yy,
                        },
                        Vector2 {
                            X: cx + half * 0.85,
                            Y: yy,
                        },
                        &brush,
                        1.5,
                        None,
                    );
                }
            }
        }
        WeatherIcon::Drizzle
        | WeatherIcon::FreezingDrizzle
        | WeatherIcon::Rain
        | WeatherIcon::FreezingRain
        | WeatherIcon::RainShowers
        | WeatherIcon::Thunderstorm
        | WeatherIcon::ThunderstormHail => {
            let el = D2D1_ELLIPSE {
                point: Vector2 {
                    X: cx,
                    Y: cy - half * 0.25,
                },
                radiusX: half * 0.72,
                radiusY: half * 0.48,
            };
            rt.FillEllipse(&el, &brush);
            for i in 0..3 {
                let dx = -half * 0.45 + i as f32 * (half * 0.45);
                rt.DrawLine(
                    Vector2 {
                        X: cx + dx,
                        Y: cy + half * 0.05,
                    },
                    Vector2 {
                        X: cx + dx - half * 0.15,
                        Y: cy + half * 0.85,
                    },
                    &brush,
                    1.6,
                    None,
                );
            }
            if matches!(
                icon,
                WeatherIcon::Thunderstorm | WeatherIcon::ThunderstormHail
            ) {
                let bolt = rt.CreateSolidColorBrush(&color(0.95, 0.85, 0.2, 1.0), None)?;
                rt.DrawLine(
                    Vector2 {
                        X: cx + half * 0.25,
                        Y: cy - half * 0.35,
                    },
                    Vector2 {
                        X: cx - half * 0.15,
                        Y: cy + half * 0.15,
                    },
                    &bolt,
                    1.8,
                    None,
                );
                rt.DrawLine(
                    Vector2 {
                        X: cx - half * 0.15,
                        Y: cy + half * 0.15,
                    },
                    Vector2 {
                        X: cx + half * 0.35,
                        Y: cy + half * 0.85,
                    },
                    &bolt,
                    1.8,
                    None,
                );
            }
        }
        WeatherIcon::Snow | WeatherIcon::SnowGrains | WeatherIcon::SnowShowers => {
            let s = half / 4.0;
            let flake_r = (half * 0.22).max(1.4);
            for (dx, dy) in [
                (-2.5_f32, -1.5),
                (2.0, -2.0),
                (0.0, 2.0),
                (-2.0, 2.5),
                (2.5, 1.5),
            ] {
                let el = D2D1_ELLIPSE {
                    point: Vector2 {
                        X: cx + dx * s,
                        Y: cy + dy * s,
                    },
                    radiusX: flake_r,
                    radiusY: flake_r,
                };
                rt.FillEllipse(&el, &brush);
            }
        }
        WeatherIcon::Unknown => {
            let el = D2D1_ELLIPSE {
                point: Vector2 { X: cx, Y: cy },
                radiusX: half * 0.5,
                radiusY: half * 0.5,
            };
            rt.DrawEllipse(&el, &brush, 1.0, None);
        }
    }
    Ok(())
}

fn cell_caption(
    cell: &crate::calendar::Cell,
    view: &PaintView<'_>,
    _model: &MonthModel,
) -> String {
    if cell.is_selected && cell.events.len() >= 2 {
        // Cell stays compact; full dual names live as separate footer rows.
        if view.reduce_motion {
            return short_event_caption(&cell.events[0]);
        }
        if view.dual_anim.active && !view.dual_anim.finished(view.now_ms) {
            let t = view.dual_anim.elapsed(view.now_ms) as f32 / view.dual_anim.duration_ms as f32;
            let idx = usize::from((0.5..0.96).contains(&t));
            return short_event_caption(&cell.events[idx]);
        }
        return short_event_caption(&cell.events[0]);
    }
    cell.display_text.clone()
}

fn short_event_caption(ev: &crate::calendar::DayEvent) -> String {
    // Dual-event cells stay to ≤2 glyphs so marks under the circle stay readable.
    let chars: String = ev.name.chars().take(2).collect();
    if chars.is_empty() {
        ev.name.clone()
    } else {
        chars
    }
}

fn caption_fade_alpha(cell: &crate::calendar::Cell, view: &PaintView<'_>) -> f32 {
    if !cell.is_selected || cell.events.len() < 2 || view.reduce_motion {
        return 1.0;
    }
    if !view.dual_anim.active || view.dual_anim.finished(view.now_ms) {
        return 1.0;
    }
    let t = view.dual_anim.elapsed(view.now_ms) as f32 / view.dual_anim.duration_ms as f32;
    // Keep the second title readable for over one second before settling.
    let distance = (t - 0.5).abs().min((t - 0.96).abs());
    0.25 + 0.75 * (distance / 0.04).min(1.0)
}

fn dual_anim_t(cell: &crate::calendar::Cell, view: &PaintView<'_>) -> Option<f32> {
    if !cell.is_selected || cell.events.len() < 2 || view.reduce_motion {
        return None;
    }
    if !view.dual_anim.active || view.dual_anim.finished(view.now_ms) {
        return None;
    }
    Some(
        (view.dual_anim.elapsed(view.now_ms) as f32 / view.dual_anim.duration_ms as f32)
            .clamp(0.0, 1.0),
    )
}

// The weather icon shifts the ring right, but the marks stay in the two lower corners.
fn dual_ring_limit(width: f32, height: f32, center_x: f32) -> f32 {
    let dx = center_x.min(width - center_x) - MARK_INSET;
    // Allow for the strokes on both the ring and the mark, plus a visible gap.
    dx.hypot(height * 0.5 - MARK_INSET) - MARK_SIZE * 0.5 - 2.5
}

#[test]
fn dual_marks_clear_ring_and_stay_inside_cell() {
    for (height, footer, interactive) in [(680., true, true), (680., false, true), (400., false, false)] {
        let layout = ChromeLayout::compute(368., height, footer, interactive);
        let (w, h) = (layout.cell_w, layout.cell_h);
        for shift in [0., 3.] {
            let cx = w * 0.5 + shift;
            let radius = dual_ring_limit(w, h, cx).min(CELL_CIRCLE * 0.5);
            assert!(radius >= 14.);
            for x in [MARK_INSET, w - MARK_INSET] {
                let y = h - MARK_INSET;
                let extent = MARK_SIZE * 0.5 + 0.75;
                assert!(x - extent >= 1. && x + extent <= w - 1. && y + extent <= h - 1.);
                assert!((x - cx).hypot(y - h * 0.5) >= radius + 0.7 + extent + 1.);
            }
        }
    }
}

unsafe fn paint_dual_event_marks(
    rt: &ID2D1HwndRenderTarget,
    cell: &crate::calendar::Cell,
    view: &PaintView<'_>,
    left: f32,
    cy: f32,
    width: f32,
    palette: &Palette,
) -> Result<()> {
    let kinds = dual_mark_kinds(&cell.events);
    if kinds.is_empty() {
        return Ok(());
    }
    let t = dual_anim_t(cell, view);
    for (i, kind) in kinds.iter().enumerate() {
        let alpha = match t {
            Some(t) => {
                // First icon fades out while second fades in — mid frames show a shift.
                if i == 0 {
                    (1.0 - t).clamp(0.35, 1.0)
                } else if i == 1 {
                    t.clamp(0.35, 1.0)
                } else {
                    1.0
                }
            }
            None => 1.0,
        };
        // The marks sit below the circle, on the calendar background.
        let (r, g, b) = kind_rgb(*kind, view.dark, palette);
        let brush = rt.CreateSolidColorBrush(&color(r, g, b, alpha), None)?;
        let x = if i == 0 { MARK_INSET } else { width - MARK_INSET };
        draw_event_kind_icon(rt, *kind, left + x, cy, MARK_SIZE, &brush)?;
    }
    Ok(())
}

fn dual_mark_kinds(events: &[crate::calendar::DayEvent]) -> Vec<DayEventKind> {
    let mut out = Vec::new();
    for ev in events {
        if !out.contains(&ev.kind) {
            out.push(ev.kind);
        }
        if out.len() == 2 {
            break;
        }
    }
    if out.len() < 2 && events.len() >= 2 {
        // Same kind twice — still show two marks so dual is visible.
        out = vec![events[0].kind, events[1].kind];
    }
    out
}

fn kind_rgb(kind: DayEventKind, dark: bool, palette: &Palette) -> (f32, f32, f32) {
    match kind {
        DayEventKind::Memorial => {
            let c = memorial_color(dark);
            (c.r, c.g, c.b)
        }
        DayEventKind::JieQi => (palette.jieqi.r, palette.jieqi.g, palette.jieqi.b),
        DayEventKind::Festival | DayEventKind::Other => {
            (palette.accent.r, palette.accent.g, palette.accent.b)
        }
    }
}

unsafe fn draw_event_kind_icon(
    rt: &ID2D1HwndRenderTarget,
    kind: DayEventKind,
    cx: f32,
    cy: f32,
    size: f32,
    brush: &ID2D1SolidColorBrush,
) -> Result<()> {
    let half = size * 0.5;
    match kind {
        DayEventKind::Festival | DayEventKind::Other => {
            // Four-point diamond / star mark.
            let pts = [
                Vector2 {
                    X: cx,
                    Y: cy - half,
                },
                Vector2 {
                    X: cx + half * 0.7,
                    Y: cy,
                },
                Vector2 {
                    X: cx,
                    Y: cy + half,
                },
                Vector2 {
                    X: cx - half * 0.7,
                    Y: cy,
                },
                Vector2 {
                    X: cx,
                    Y: cy - half,
                },
            ];
            for w in pts.windows(2) {
                rt.DrawLine(w[0], w[1], brush, 1.4, None);
            }
            fill_circle(rt, cx, cy, half * 0.35, brush);
        }
        DayEventKind::Memorial => {
            // Ribbon / memorial flag: vertical stem + filled head.
            fill_circle(rt, cx, cy - half * 0.35, half * 0.7, brush);
            rt.DrawLine(
                Vector2 {
                    X: cx,
                    Y: cy - half * 0.1,
                },
                Vector2 {
                    X: cx,
                    Y: cy + half,
                },
                brush,
                1.5,
                None,
            );
            rt.DrawLine(
                Vector2 {
                    X: cx,
                    Y: cy + half * 0.15,
                },
                Vector2 {
                    X: cx + half * 0.85,
                    Y: cy + half * 0.45,
                },
                brush,
                1.3,
                None,
            );
        }
        DayEventKind::JieQi => {
            // Leaf-like ellipse.
            let el = D2D1_ELLIPSE {
                point: Vector2 { X: cx, Y: cy },
                radiusX: half * 0.55,
                radiusY: half,
            };
            rt.FillEllipse(&el, brush);
        }
    }
    Ok(())
}

unsafe fn paint_footer(
    rt: &ID2D1HwndRenderTarget,
    dwrite: &IDWriteFactory,
    fest_fmt: &IDWriteTextFormat,
    yi_fmt: &IDWriteTextFormat,
    badge_fmt: &IDWriteTextFormat,
    brush_text: &ID2D1SolidColorBrush,
    brush_sec: &ID2D1SolidColorBrush,
    brush_accent: &ID2D1SolidColorBrush,
    brush_line: &ID2D1SolidColorBrush,
    brush_yi: &ID2D1SolidColorBrush,
    brush_yi_bg: &ID2D1SolidColorBrush,
    brush_ji: &ID2D1SolidColorBrush,
    brush_ji_bg: &ID2D1SolidColorBrush,
    detail: &SelectedDetail,
    view: &PaintView<'_>,
    x: f32,
    mut y: f32,
    w: f32,
) -> Result<()> {
    if view.footer_festival {
        if detail.festivals.is_empty() {
            draw_text(rt, dwrite, "当前无节假日", yi_fmt, brush_sec, x, y, w, 20.0)?;
            y += 22.0;
        } else {
            for item in &detail.festivals {
                let icon_brush = match item.kind {
                    DayEventKind::Memorial => {
                        rt.CreateSolidColorBrush(&memorial_color(view.dark), None)?
                    }
                    DayEventKind::JieQi => {
                        rt.CreateSolidColorBrush(&color(0.180, 0.490, 0.196, 1.0), None)?
                    }
                    DayEventKind::Festival | DayEventKind::Other => brush_accent.clone(),
                };
                draw_event_kind_icon(rt, item.kind, x + 7.0, y + 9.0, 8.0, &icon_brush)?;
                let name_brush: &ID2D1SolidColorBrush = match item.kind {
                    DayEventKind::Memorial => &icon_brush,
                    _ => brush_accent,
                };
                draw_text(
                    rt,
                    dwrite,
                    &item.name,
                    fest_fmt,
                    name_brush,
                    x + 20.0,
                    y,
                    w - 20.0,
                    18.0,
                )?;
                y += 20.0;
            }
        }
        if view.footer_yiji || view.footer_countdown {
            y += 2.0;
            rt.DrawLine(
                Vector2 { X: x, Y: y },
                Vector2 { X: x + w, Y: y },
                brush_line,
                1.0,
                None,
            );
            y += 8.0;
        }
    }
    if view.footer_yiji {
        let text_w = (w - 26.0).max(40.0);
        let (yi_lines, yi_h) = wrap_term_lines(dwrite, yi_fmt, &detail.yi, text_w)?;
        fill_circle(rt, x + 9.0, y + 9.0, 9.0, brush_yi_bg);
        draw_text(rt, dwrite, "宜", badge_fmt, brush_yi, x, y + 1.0, 18.0, 18.0)?;
        draw_indented_lines(rt, dwrite, &yi_lines, yi_fmt, brush_text, x + 26.0, y, text_w)?;
        y += yi_h + 6.0;

        let (ji_lines, ji_h) = wrap_term_lines(dwrite, yi_fmt, &detail.ji, text_w)?;
        fill_circle(rt, x + 9.0, y + 9.0, 9.0, brush_ji_bg);
        draw_text(rt, dwrite, "忌", badge_fmt, brush_ji, x, y + 1.0, 18.0, 18.0)?;
        draw_indented_lines(rt, dwrite, &ji_lines, yi_fmt, brush_text, x + 26.0, y, text_w)?;
        y += ji_h + 6.0;

        if view.footer_countdown {
            rt.DrawLine(
                Vector2 { X: x, Y: y },
                Vector2 { X: x + w, Y: y },
                brush_line,
                1.0,
                None,
            );
            y += 8.0;
        }
    }
    if view.footer_countdown {
        if let Some(ref cd) = detail.countdown {
            draw_clock_icon(rt, x + 8.0, y + 10.0, brush_sec);
            let line = format!("距离 {} {} 还有 {} 天", cd.date, cd.name, cd.days);
            draw_text(rt, dwrite, &line, yi_fmt, brush_sec, x + 22.0, y, w - 22.0, 20.0)?;
            y += 22.0;
        }
    }
    if let Some((tmax, tmin)) = view.selected_temp {
        if tmax.is_finite() && tmin.is_finite() {
            let line = temperature_line(tmax, tmin);
            draw_text(rt, dwrite, &line, yi_fmt, brush_sec, x, y, w, 18.0)?;
        }
    }
    Ok(())
}

fn temperature_line(tmax: f64, tmin: f64) -> String {
    format!("气温 {tmax:.0}° / {tmin:.0}°").replace("-0°", "0°")
}

#[test]
fn temperature_display_normalizes_only_rounded_negative_zero() {
    assert_eq!(temperature_line(-0.0, -0.49), "气温 0° / 0°");
    assert_eq!(temperature_line(-0.4, -7.0), "气温 0° / -7°");
    assert_eq!(temperature_line(3.6, -0.6), "气温 4° / -1°");
    assert_eq!(temperature_line(0.0, -10.0), "气温 0° / -10°");
}

/// Whole-term wrap for 宜/忌 — never split a term across lines.
unsafe fn wrap_term_lines(
    dwrite: &IDWriteFactory,
    format: &IDWriteTextFormat,
    terms: &[String],
    max_w: f32,
) -> Result<(Vec<String>, f32)> {
    if terms.is_empty() {
        return Ok((vec!["—".to_string()], 18.0));
    }
    let sep = " · ";
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for term in terms {
        let candidate = if cur.is_empty() {
            term.clone()
        } else {
            format!("{cur}{sep}{term}")
        };
        let width = measure_text_width(dwrite, format, &candidate)?;
        if width <= max_w || cur.is_empty() {
            cur = candidate;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = term.clone();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    let mut h = 0.0_f32;
    for line in &lines {
        h += measure_text_height(dwrite, format, line, max_w)?.max(16.0);
    }
    Ok((lines, h.max(18.0)))
}

unsafe fn draw_indented_lines(
    rt: &ID2D1HwndRenderTarget,
    dwrite: &IDWriteFactory,
    lines: &[String],
    format: &IDWriteTextFormat,
    brush: &ID2D1SolidColorBrush,
    x: f32,
    mut y: f32,
    w: f32,
) -> Result<()> {
    for line in lines {
        let h = measure_text_height(dwrite, format, line, w)?.max(16.0);
        draw_text(rt, dwrite, line, format, brush, x, y, w, h)?;
        y += h;
    }
    Ok(())
}

unsafe fn measure_text_width(
    dwrite: &IDWriteFactory,
    format: &IDWriteTextFormat,
    text: &str,
) -> Result<f32> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let layout = dwrite.CreateTextLayout(&wide, format, 10000.0, 64.0)?;
    let mut metrics = DWRITE_TEXT_METRICS::default();
    layout.GetMetrics(&mut metrics)?;
    Ok(metrics.width)
}

unsafe fn measure_text_height(
    dwrite: &IDWriteFactory,
    format: &IDWriteTextFormat,
    text: &str,
    max_w: f32,
) -> Result<f32> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let layout = dwrite.CreateTextLayout(&wide, format, max_w.max(1.0), 400.0)?;
    let mut metrics = DWRITE_TEXT_METRICS::default();
    layout.GetMetrics(&mut metrics)?;
    Ok(metrics.height.max(14.0))
}

unsafe fn make_format(
    dwrite: &IDWriteFactory,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    align: DWRITE_TEXT_ALIGNMENT,
    paragraph: DWRITE_PARAGRAPH_ALIGNMENT,
) -> Result<IDWriteTextFormat> {
    let format = dwrite.CreateTextFormat(
        w!("Microsoft YaHei UI"),
        None,
        weight,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        w!("zh-cn"),
    )?;
    format.SetTextAlignment(align)?;
    format.SetParagraphAlignment(paragraph)?;
    Ok(format)
}

unsafe fn draw_text(
    rt: &ID2D1HwndRenderTarget,
    dwrite: &IDWriteFactory,
    text: &str,
    format: &IDWriteTextFormat,
    brush: &ID2D1SolidColorBrush,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Result<()> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let layout = dwrite.CreateTextLayout(&wide, format, w.max(1.0), h.max(1.0))?;
    rt.DrawTextLayout(
        Vector2 { X: x, Y: y },
        &layout,
        brush,
        D2D1_DRAW_TEXT_OPTIONS_CLIP,
    );
    Ok(())
}

unsafe fn fill_circle(
    rt: &ID2D1HwndRenderTarget,
    cx: f32,
    cy: f32,
    r: f32,
    brush: &ID2D1SolidColorBrush,
) {
    let el = D2D1_ELLIPSE {
        point: Vector2 { X: cx, Y: cy },
        radiusX: r,
        radiusY: r,
    };
    rt.FillEllipse(&el, brush);
}

/// A real crescent: painting the cut-out in the background color would leave a
/// visible disc on a translucent window. Radius 6 minus radius 5 at (+3, -1.5).
unsafe fn draw_moon(
    rt: &ID2D1HwndRenderTarget,
    factory: &ID2D1Factory,
    cx: f32,
    cy: f32,
    brush: &ID2D1SolidColorBrush,
) -> Result<()> {
    let lower = Vector2 { X: cx + 5.203, Y: cy + 2.989 };
    let upper = Vector2 { X: cx + 0.731, Y: cy - 5.955 };
    let arc = |point, r, sweep, span| D2D1_ARC_SEGMENT {
        point,
        size: D2D_SIZE_F { width: r, height: r },
        rotationAngle: 0.0,
        sweepDirection: sweep,
        arcSize: span,
    };
    let path = factory.CreatePathGeometry()?;
    let sink = path.Open()?;
    sink.BeginFigure(lower, D2D1_FIGURE_BEGIN_FILLED);
    sink.AddArc(&arc(upper, 6.0, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_LARGE));
    sink.AddArc(&arc(lower, 5.0, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    sink.Close()?;
    rt.FillGeometry(&path, brush, None);
    Ok(())
}

unsafe fn draw_sun(rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, brush: &ID2D1SolidColorBrush) -> Result<()> {
    fill_circle(rt, cx, cy, 3.4, brush);
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        rt.DrawLine(
            Vector2 {
                X: cx + a.cos() * 5.2,
                Y: cy + a.sin() * 5.2,
            },
            Vector2 {
                X: cx + a.cos() * 7.4,
                Y: cy + a.sin() * 7.4,
            },
            brush,
            1.3,
            None,
        );
    }
    Ok(())
}

unsafe fn draw_pin(
    rt: &ID2D1HwndRenderTarget,
    cx: f32,
    cy: f32,
    brush: &ID2D1SolidColorBrush,
    filled: bool,
) -> Result<()> {
    if filled {
        fill_circle(rt, cx, cy - 2.0, 3.4, brush);
    } else {
        let el = D2D1_ELLIPSE {
            point: Vector2 { X: cx, Y: cy - 2.0 },
            radiusX: 3.4,
            radiusY: 3.4,
        };
        rt.DrawEllipse(&el, brush, 1.3, None);
    }
    rt.DrawLine(
        Vector2 { X: cx, Y: cy + 1.2 },
        Vector2 { X: cx, Y: cy + 7.0 },
        brush,
        1.4,
        None,
    );
    Ok(())
}

unsafe fn draw_bell(rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, brush: &ID2D1SolidColorBrush) {
    fill_circle(rt, cx, cy - 6.2, 1.5, brush);
    fill_circle(rt, cx, cy - 1.3, 5.0, brush);
    rt.FillRectangle(&D2D_RECT_F {
        left: cx - 5.0, top: cy - 1.3, right: cx + 5.0, bottom: cy + 3.2,
    }, brush);
    rt.DrawLine(Vector2 { X: cx - 6.4, Y: cy + 3.5 },
        Vector2 { X: cx + 6.4, Y: cy + 3.5 }, brush, 2.0, None);
    fill_circle(rt, cx, cy + 6.6, 1.6, brush);
}

unsafe fn draw_gear(
    rt: &ID2D1HwndRenderTarget,
    cx: f32,
    cy: f32,
    brush: &ID2D1SolidColorBrush,
) {
    let rim = D2D1_ELLIPSE {
        point: Vector2 { X: cx, Y: cy },
        radiusX: 4.9,
        radiusY: 4.9,
    };
    rt.DrawEllipse(&rim, brush, 3.6, None);
    for i in 0..8 {
        let (dy, dx) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        rt.DrawLine(
            Vector2 { X: cx + dx * 5.2, Y: cy + dy * 5.2 },
            Vector2 { X: cx + dx * 8.7, Y: cy + dy * 8.7 },
            brush,
            3.3,
            None,
        );
    }
}

unsafe fn draw_chevron_down(rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, brush: &ID2D1SolidColorBrush) {
    rt.DrawLine(
        Vector2 { X: cx - 5.0, Y: cy - 2.0 },
        Vector2 { X: cx, Y: cy + 3.0 },
        brush,
        1.4,
        None,
    );
    rt.DrawLine(
        Vector2 { X: cx, Y: cy + 3.0 },
        Vector2 { X: cx + 5.0, Y: cy - 2.0 },
        brush,
        1.4,
        None,
    );
}

unsafe fn draw_caret(rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, up: bool, brush: &ID2D1SolidColorBrush) {
    let dy = if up { -3.5 } else { 3.5 };
    rt.DrawLine(
        Vector2 { X: cx - 4.5, Y: cy - dy },
        Vector2 { X: cx, Y: cy + dy },
        brush,
        1.6,
        None,
    );
    rt.DrawLine(
        Vector2 { X: cx, Y: cy + dy },
        Vector2 { X: cx + 4.5, Y: cy - dy },
        brush,
        1.6,
        None,
    );
}

unsafe fn draw_clock_icon(rt: &ID2D1HwndRenderTarget, cx: f32, cy: f32, brush: &ID2D1SolidColorBrush) {
    let el = D2D1_ELLIPSE {
        point: Vector2 { X: cx, Y: cy },
        radiusX: 6.0,
        radiusY: 6.0,
    };
    rt.DrawEllipse(&el, brush, 1.2, None);
    rt.DrawLine(
        Vector2 { X: cx, Y: cy },
        Vector2 { X: cx, Y: cy - 3.2 },
        brush,
        1.2,
        None,
    );
    rt.DrawLine(
        Vector2 { X: cx, Y: cy },
        Vector2 { X: cx + 2.6, Y: cy + 1.2 },
        brush,
        1.2,
        None,
    );
}

fn in_circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= r * r
}

pub fn hit_test(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    footer_visible: bool,
    interactive: bool,
) -> Hit {
    let layout = ChromeLayout::compute(width, height, footer_visible && interactive, interactive);
    if interactive {
        for (kind, cx, cy) in layout.toolbar_centers(width) {
            if in_circle(x, y, cx, cy, TOOL_BTN * 0.5 + 1.0) {
                return match kind {
                    Hover::Theme => Hit::Theme,
                    Hover::Pin => Hit::Pin,
                    Hover::Notifications => Hit::Notifications,
                    Hover::Settings => Hit::Settings,
                    Hover::Close => Hit::Close,
                    _ => Hit::None,
                };
            }
        }
        if (layout.pad..layout.nav_centers(width)[0].1 - BTN * 0.5 - 4.0).contains(&x)
            && (layout.nav_top..layout.nav_top + layout.nav_h).contains(&y) {
            return Hit::JumpDate;
        }
        for (kind, cx, cy) in layout.nav_centers(width) {
            if in_circle(x, y, cx, cy, BTN * 0.5 + 1.0) {
                return match kind {
                    Hover::Today => Hit::Today,
                    Hover::Prev => Hit::Prev,
                    Hover::Next => Hit::Next,
                    _ => Hit::None,
                };
            }
        }
    }
    if y < layout.grid_top || y > layout.grid_bottom || x < layout.pad || x > width - layout.pad {
        return Hit::None;
    }
    let col = ((x - layout.pad) / layout.cell_w) as usize;
    let row = ((y - layout.grid_top) / layout.cell_h) as usize;
    if col > 6 || row > 5 {
        return Hit::None;
    }
    Hit::Cell(row * 7 + col)
}

pub fn hover_from_hit(hit: Hit) -> Hover {
    match hit {
        Hit::None => Hover::None,
        Hit::JumpDate => Hover::JumpDate,
        Hit::Theme => Hover::Theme,
        Hit::Pin => Hover::Pin,
        Hit::Notifications => Hover::Notifications,
        Hit::Settings => Hover::Settings,
        Hit::Close => Hover::Close,
        Hit::Today => Hover::Today,
        Hit::Prev => Hover::Prev,
        Hit::Next => Hover::Next,
        Hit::Cell(i) => Hover::Cell(i),
    }
}

#[allow(dead_code)]
pub fn client_size(rect: RECT) -> (f32, f32) {
    ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32)
}

#[test]
fn jump_hit_includes_both_month_widths_but_excludes_today() {
    let layout = ChromeLayout::compute(368., 680., true, true);
    let (_, today, y) = layout.nav_centers(368.)[0];
    let hit = |x| hit_test(x, y, 368., 680., true, true);
    for x in [22., 108., 117., 120., 129., 138., 185., 197.] {
        assert!(matches!(hit(x), Hit::JumpDate));
    }
    assert!(matches!(hit(today), Hit::Today));
}
