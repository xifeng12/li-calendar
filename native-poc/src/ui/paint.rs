//! Shared calendar painter for popup/desktop HWNDs.
//! Layout follows the original Windows calendar chrome: date header, toolbar,
//! month nav, compact circular cells, and a sectioned footer.

use super::d2d::{color, D2dCtx};
use crate::app::DualEventAnim;
use crate::calendar::{BadgeVariant, MonthModel, SelectedDetail};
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
const FOOTER_H: f32 = 168.0;
const BTN: f32 = 28.0;
const BTN_GAP: f32 = 8.0;
const CELL_CIRCLE: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    None,
    Theme,
    Pin,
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
    Theme,
    Pin,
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

    fn toolbar_centers(&self, width: f32) -> [(Hover, f32, f32); 4] {
        let cy = self.header_top + self.header_h * 0.5;
        let close_cx = width - self.pad - BTN * 0.5;
        let settings_cx = close_cx - BTN - BTN_GAP;
        let pin_cx = settings_cx - BTN - BTN_GAP;
        let theme_cx = pin_cx - BTN - BTN_GAP;
        [
            (Hover::Theme, theme_cx, cy),
            (Hover::Pin, pin_cx, cy),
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
    rt.Clear(Some(&palette.bg as *const _));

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
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;
    let badge_label_fmt = make_format(
        &ctx.dwrite,
        11.0,
        DWRITE_FONT_WEIGHT_BOLD,
        DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    )?;

    let toolbar_reserve = if view.interactive {
        BTN * 4.0 + BTN_GAP * 3.0 + 8.0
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
            fill_circle(rt, cx, cy, BTN * 0.5, if hovered { &brush_hover } else { &brush_btn });
            let icon_brush = if kind == Hover::Pin && view.pinned {
                &brush_accent
            } else {
                &brush_sec
            };
            match kind {
                Hover::Theme => {
                    if view.dark {
                        draw_sun(rt, cx, cy, icon_brush)?;
                    } else {
                        draw_moon(rt, cx, cy, icon_brush, &palette.bg)?;
                    }
                }
                Hover::Pin => draw_pin(rt, cx, cy, icon_brush, view.pinned)?,
                Hover::Settings => draw_gear(rt, cx, cy, icon_brush)?,
                Hover::Close => draw_chevron_down(rt, cx, cy, icon_brush),
                _ => {}
            }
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
        let cx = slot_x + layout.cell_w * 0.5;
        let cy = slot_y + layout.cell_h * 0.5;
        let radius = (CELL_CIRCLE * 0.5).min(layout.cell_w * 0.5 - 1.0).min(layout.cell_h * 0.5 - 1.0);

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
            cx - radius,
            cy - 14.0,
            radius * 2.0,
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
            draw_text(
                rt,
                &ctx.dwrite,
                &cap_text,
                fmt,
                &cap_brush,
                cx - radius,
                cy + 1.0,
                radius * 2.0,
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

        // Multi-event mark: bottom-center, clear of badge (TR) and weather (TL).
        if cell.events.len() > 1 {
            let mark_brush = if cell.is_today {
                &brush_on_accent
            } else {
                &brush_accent
            };
            fill_circle(rt, cx, cy + radius - 5.0, 2.2, mark_brush);
        }

        if let Some(map) = view.weather {
            if let Some(icon) = map.get(&cell.date) {
                // Top-left of the circle — keep clear of day number / badge / dual-event mark.
                draw_weather_icon(rt, *icon, cx - radius + 7.0, cy - radius + 7.0, 8.0, view.dark)?;
            }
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

struct Palette {
    bg: D2D1_COLOR_F,
    text: D2D1_COLOR_F,
    muted: D2D1_COLOR_F,
    sec: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
    on_accent: D2D1_COLOR_F,
    other: D2D1_COLOR_F,
    hover: D2D1_COLOR_F,
    btn: D2D1_COLOR_F,
    jieqi: D2D1_COLOR_F,
    lunar: D2D1_COLOR_F,
    footer_bg: D2D1_COLOR_F,
    line: D2D1_COLOR_F,
    yi: D2D1_COLOR_F,
    yi_bg: D2D1_COLOR_F,
    ji: D2D1_COLOR_F,
    ji_bg: D2D1_COLOR_F,
    rest_bg: D2D1_COLOR_F,
    rest_fg: D2D1_COLOR_F,
    work_bg: D2D1_COLOR_F,
    work_fg: D2D1_COLOR_F,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: color(0.12, 0.12, 0.13, 1.0),
                text: color(1.0, 1.0, 1.0, 1.0),
                muted: color(0.80, 0.80, 0.80, 1.0),
                sec: color(0.80, 0.80, 0.80, 1.0),
                accent: color(0.376, 0.804, 1.0, 1.0),
                on_accent: color(0.0, 0.0, 0.0, 1.0),
                other: color(0.40, 0.40, 0.40, 1.0),
                hover: color(1.0, 1.0, 1.0, 0.10),
                btn: color(1.0, 1.0, 1.0, 0.05),
                jieqi: color(0.506, 0.780, 0.518, 1.0),
                lunar: color(0.60, 0.60, 0.60, 1.0),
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
                other: color(0.749, 0.749, 0.749, 1.0),
                hover: color(0.0, 0.0, 0.0, 0.05),
                btn: color(0.0, 0.0, 0.0, 0.03),
                jieqi: color(0.180, 0.490, 0.196, 1.0),
                lunar: color(0.439, 0.439, 0.439, 1.0),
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
            let el = D2D1_ELLIPSE {
                point: Vector2 { X: cx, Y: cy },
                radiusX: half * 0.7,
                radiusY: half * 0.7,
            };
            rt.FillEllipse(&el, &brush);
        }
        WeatherIcon::PartlyCloudy | WeatherIcon::Overcast | WeatherIcon::Fog => {
            let el = D2D1_ELLIPSE {
                point: Vector2 {
                    X: cx - 1.0,
                    Y: cy,
                },
                radiusX: half * 0.85,
                radiusY: half * 0.55,
            };
            rt.FillEllipse(&el, &brush);
            if matches!(icon, WeatherIcon::Fog) {
                rt.DrawLine(
                    Vector2 {
                        X: cx - half,
                        Y: cy + 2.0,
                    },
                    Vector2 {
                        X: cx + half,
                        Y: cy + 2.0,
                    },
                    &brush,
                    1.0,
                    None,
                );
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
                    Y: cy - 1.5,
                },
                radiusX: half * 0.7,
                radiusY: half * 0.45,
            };
            rt.FillEllipse(&el, &brush);
            for i in 0..3 {
                let dx = -3.0 + i as f32 * 3.0;
                rt.DrawLine(
                    Vector2 {
                        X: cx + dx,
                        Y: cy,
                    },
                    Vector2 {
                        X: cx + dx - 1.0,
                        Y: cy + half * 0.8,
                    },
                    &brush,
                    1.2,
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
                        X: cx + 2.0,
                        Y: cy - half * 0.3,
                    },
                    Vector2 {
                        X: cx - 1.0,
                        Y: cy + half * 0.2,
                    },
                    &bolt,
                    1.5,
                    None,
                );
                rt.DrawLine(
                    Vector2 {
                        X: cx - 1.0,
                        Y: cy + half * 0.2,
                    },
                    Vector2 {
                        X: cx + 2.5,
                        Y: cy + half * 0.9,
                    },
                    &bolt,
                    1.5,
                    None,
                );
            }
        }
        WeatherIcon::Snow | WeatherIcon::SnowGrains | WeatherIcon::SnowShowers => {
            for (dx, dy) in [(-2.5_f32, -1.5), (2.0, -2.0), (0.0, 2.0), (-2.0, 2.5), (2.5, 1.5)] {
                let el = D2D1_ELLIPSE {
                    point: Vector2 {
                        X: cx + dx,
                        Y: cy + dy,
                    },
                    radiusX: 1.2,
                    radiusY: 1.2,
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
        // Cell stays compact (display_text / short fade). Full dual names live in the footer.
        if view.reduce_motion {
            return cell.display_text.clone();
        }
        let names: Vec<&str> = cell.events.iter().map(|e| e.name.as_str()).collect();
        if view.dual_anim.active && !view.dual_anim.finished(view.now_ms) {
            let t = view.dual_anim.elapsed(view.now_ms) as f32 / view.dual_anim.duration_ms as f32;
            if t < 0.5 {
                return names[0].to_string();
            }
            return names[1.min(names.len() - 1)].to_string();
        }
        return cell.display_text.clone();
    }
    cell.display_text.clone()
}

fn caption_fade_alpha(cell: &crate::calendar::Cell, view: &PaintView<'_>) -> f32 {
    if !cell.is_selected || cell.events.len() < 2 || view.reduce_motion {
        return 1.0;
    }
    if !view.dual_anim.active || view.dual_anim.finished(view.now_ms) {
        return 1.0;
    }
    let t = view.dual_anim.elapsed(view.now_ms) as f32 / view.dual_anim.duration_ms as f32;
    if t < 0.35 {
        1.0 - (t / 0.35) * 0.7
    } else if t < 0.65 {
        0.3
    } else {
        0.3 + ((t - 0.65) / 0.35) * 0.7
    }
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
        } else {
            let line = detail.festivals.join(" · ");
            draw_text(rt, dwrite, &line, fest_fmt, brush_accent, x, y, w, 20.0)?;
        }
        y += 24.0;
        if view.footer_yiji || view.footer_countdown {
            rt.DrawLine(
                Vector2 { X: x, Y: y },
                Vector2 { X: x + w, Y: y },
                brush_line,
                1.0,
                None,
            );
            y += 10.0;
        }
    }
    if view.footer_yiji {
        fill_circle(rt, x + 9.0, y + 10.0, 9.0, brush_yi_bg);
        draw_text(rt, dwrite, "宜", badge_fmt, brush_yi, x, y + 1.0, 18.0, 18.0)?;
        let yi = if detail.yi.is_empty() {
            "—".to_string()
        } else {
            detail.yi.join(" · ")
        };
        draw_text(rt, dwrite, &yi, yi_fmt, brush_text, x + 26.0, y, w - 26.0, 20.0)?;
        y += 24.0;
        fill_circle(rt, x + 9.0, y + 10.0, 9.0, brush_ji_bg);
        draw_text(rt, dwrite, "忌", badge_fmt, brush_ji, x, y + 1.0, 18.0, 18.0)?;
        let ji = if detail.ji.is_empty() {
            "—".to_string()
        } else {
            detail.ji.join(" · ")
        };
        draw_text(rt, dwrite, &ji, yi_fmt, brush_text, x + 26.0, y, w - 26.0, 20.0)?;
        y += 26.0;
        if view.footer_countdown {
            rt.DrawLine(
                Vector2 { X: x, Y: y },
                Vector2 { X: x + w, Y: y },
                brush_line,
                1.0,
                None,
            );
            y += 10.0;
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
            let line = format!("气温 {tmax:.0}° / {tmin:.0}°");
            draw_text(rt, dwrite, &line, yi_fmt, brush_sec, x, y, w, 18.0)?;
        }
    }
    Ok(())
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

unsafe fn draw_moon(
    rt: &ID2D1HwndRenderTarget,
    cx: f32,
    cy: f32,
    brush: &ID2D1SolidColorBrush,
    cut: &D2D1_COLOR_F,
) -> Result<()> {
    fill_circle(rt, cx, cy, 6.0, brush);
    let cut_brush = rt.CreateSolidColorBrush(cut, None)?;
    fill_circle(rt, cx + 3.0, cy - 1.5, 5.0, &cut_brush);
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

unsafe fn draw_gear(
    rt: &ID2D1HwndRenderTarget,
    cx: f32,
    cy: f32,
    brush: &ID2D1SolidColorBrush,
) -> Result<()> {
    let el = D2D1_ELLIPSE {
        point: Vector2 { X: cx, Y: cy },
        radiusX: 3.2,
        radiusY: 3.2,
    };
    rt.DrawEllipse(&el, brush, 1.4, None);
    for i in 0..6 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_3;
        rt.DrawLine(
            Vector2 {
                X: cx + a.cos() * 4.4,
                Y: cy + a.sin() * 4.4,
            },
            Vector2 {
                X: cx + a.cos() * 6.6,
                Y: cy + a.sin() * 6.6,
            },
            brush,
            1.6,
            None,
        );
    }
    Ok(())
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
            if in_circle(x, y, cx, cy, BTN * 0.5 + 1.0) {
                return match kind {
                    Hover::Theme => Hit::Theme,
                    Hover::Pin => Hit::Pin,
                    Hover::Settings => Hit::Settings,
                    Hover::Close => Hit::Close,
                    _ => Hit::None,
                };
            }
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
        Hit::Theme => Hover::Theme,
        Hit::Pin => Hover::Pin,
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
