//! Shared calendar painter for popup/desktop HWNDs.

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

pub struct Layout {
    pub header_h: f32,
    pub subtitle_h: f32,
    pub week_h: f32,
    pub footer_h: f32,
    pub pad: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            header_h: 40.0,
            subtitle_h: 22.0,
            week_h: 26.0,
            footer_h: 120.0,
            pad: 12.0,
        }
    }
}

pub struct PaintView<'a> {
    pub dark: bool,
    pub interactive: bool,
    pub footer_visible: bool,
    pub footer_festival: bool,
    pub footer_yiji: bool,
    pub footer_countdown: bool,
    pub reduce_motion: bool,
    pub now_ms: u64,
    pub dual_anim: DualEventAnim,
    pub weather: Option<&'a HashMap<NaiveDate, WeatherIcon>>,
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
    let layout = Layout::default();
    let footer_draw = view.footer_visible && view.interactive;
    let grid_bottom = if footer_draw {
        height - layout.footer_h
    } else {
        height - layout.pad
    };

    rt.BeginDraw();
    let (bg, text_c, muted_c) = if view.dark {
        (color(0.11, 0.11, 0.13, 1.0), color(0.92, 0.92, 0.94, 1.0), color(0.55, 0.55, 0.6, 1.0))
    } else {
        (color(0.98, 0.98, 0.97, 1.0), color(0.12, 0.12, 0.14, 1.0), color(0.55, 0.55, 0.58, 1.0))
    };
    rt.Clear(Some(&bg as *const _));

    let brush_text: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&text_c, None)?;
    let brush_muted: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&muted_c, None)?;
    let brush_accent: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.85, 0.25, 0.2, 1.0), None)?;
    let brush_sel: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.2, 0.45, 0.85, 0.18), None)?;
    let brush_line: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.88, 0.88, 0.9, 0.6), None)?;
    let brush_jieqi: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.15, 0.55, 0.35, 1.0), None)?;

    let title_fmt = make_format(&ctx.dwrite, 17.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
    let sub_fmt = make_format(&ctx.dwrite, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?;
    let cell_fmt = make_format(&ctx.dwrite, 14.0, DWRITE_FONT_WEIGHT_NORMAL)?;
    let cap_fmt = make_format(&ctx.dwrite, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?;
    let week_fmt = make_format(&ctx.dwrite, 12.0, DWRITE_FONT_WEIGHT_MEDIUM)?;
    let foot_fmt = make_format(&ctx.dwrite, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?;

    // Header: [今天] title ..................... [<] [>]
    let today_w = if view.interactive { 48.0 } else { 0.0 };
    let nav_w = if view.interactive { 80.0 } else { 0.0 };
    let title_x = layout.pad + today_w + if view.interactive { 8.0 } else { 0.0 };
    let title_w = (width - title_x - nav_w - layout.pad).max(80.0);
    draw_text(
        rt,
        &ctx.dwrite,
        &model.title,
        &title_fmt,
        &brush_text,
        title_x,
        8.0,
        title_w,
        28.0,
    )?;
    draw_text(
        rt,
        &ctx.dwrite,
        &model.lunar_subtitle,
        &sub_fmt,
        &brush_muted,
        layout.pad,
        layout.header_h - 4.0,
        width - layout.pad * 2.0,
        layout.subtitle_h,
    )?;

    if view.interactive {
        draw_text(
            rt,
            &ctx.dwrite,
            "今天",
            &sub_fmt,
            &brush_text,
            layout.pad,
            10.0,
            today_w,
            22.0,
        )?;
        draw_text(
            rt,
            &ctx.dwrite,
            "<",
            &title_fmt,
            &brush_text,
            width - 78.0,
            8.0,
            28.0,
            28.0,
        )?;
        draw_text(
            rt,
            &ctx.dwrite,
            ">",
            &title_fmt,
            &brush_text,
            width - 44.0,
            8.0,
            28.0,
            28.0,
        )?;
    }

    let grid_top = layout.header_h + layout.subtitle_h;
    let cell_w = (width - layout.pad * 2.0) / 7.0;
    for (i, label) in model.weekday_labels.iter().enumerate() {
        let x = layout.pad + i as f32 * cell_w;
        draw_text(
            rt,
            &ctx.dwrite,
            label,
            &week_fmt,
            &brush_muted,
            x,
            grid_top + 2.0,
            cell_w,
            layout.week_h,
        )?;
    }

    let body_top = grid_top + layout.week_h;
    let body_h = grid_bottom - body_top;
    let cell_h = body_h / 6.0;

    for (idx, cell) in model.cells.iter().enumerate() {
        let row = (idx / 7) as f32;
        let col = (idx % 7) as f32;
        let x = layout.pad + col * cell_w;
        let y = body_top + row * cell_h;

        rt.DrawLine(
            Vector2 { X: x, Y: y },
            Vector2 { X: x + cell_w, Y: y },
            &brush_line,
            0.5,
            None,
        );

        if cell.is_selected {
            let rect = D2D_RECT_F {
                left: x + 2.0,
                top: y + 2.0,
                right: x + cell_w - 2.0,
                bottom: y + cell_h - 2.0,
            };
            rt.FillRectangle(&rect, &brush_sel);
        }

        let day_brush = if cell.is_today {
            &brush_accent
        } else if cell.in_month {
            &brush_text
        } else {
            &brush_muted
        };
        draw_text(
            rt,
            &ctx.dwrite,
            &cell.day.to_string(),
            &cell_fmt,
            day_brush,
            x + 4.0,
            y + 4.0,
            cell_w - 8.0,
            18.0,
        )?;

        let cap_text = cell_caption(cell, view, model);
        if !cap_text.is_empty() {
            let fade = caption_fade_alpha(cell, view);
            let (cr, cg, cb) = if cell.has_jieqi {
                (0.15_f32, 0.55, 0.35)
            } else if view.dark {
                (0.55, 0.55, 0.6)
            } else {
                (0.55, 0.55, 0.58)
            };
            let brush_cap = rt.CreateSolidColorBrush(&color(cr, cg, cb, fade), None)?;
            draw_text(
                rt,
                &ctx.dwrite,
                &cap_text,
                &cap_fmt,
                &brush_cap,
                x + 4.0,
                y + 22.0,
                cell_w - 10.0,
                16.0,
            )?;
        }

        if cell.events.len() > 1 {
            let dot = D2D1_ELLIPSE {
                point: Vector2 {
                    X: x + cell_w - 10.0,
                    Y: y + cell_h - 8.0,
                },
                radiusX: 2.5,
                radiusY: 2.5,
            };
            rt.FillEllipse(&dot, &brush_accent);
        }

        if !cell.badge_text.is_empty() {
            let badge_brush = match cell.badge_variant {
                BadgeVariant::Rest => &brush_accent,
                BadgeVariant::Work => &brush_jieqi,
                BadgeVariant::None => &brush_muted,
            };
            draw_text(
                rt,
                &ctx.dwrite,
                &cell.badge_text,
                &cap_fmt,
                badge_brush,
                x + cell_w - 18.0,
                y + 2.0,
                16.0,
                14.0,
            )?;
        }

        if let Some(map) = view.weather {
            if let Some(icon) = map.get(&cell.date) {
                // Keep icon clear of day number, badge, and caption.
                draw_weather_icon(
                    rt,
                    *icon,
                    x + cell_w - 15.0,
                    y + cell_h - 15.0,
                    10.0,
                    view.dark,
                )?;
            }
        }
    }

    if footer_draw {
        let fy = grid_bottom + 6.0;
        rt.DrawLine(
            Vector2 {
                X: layout.pad,
                Y: fy,
            },
            Vector2 {
                X: width - layout.pad,
                Y: fy,
            },
            &brush_line,
            1.0,
            None,
        );
        paint_footer(
            rt,
            &ctx.dwrite,
            &foot_fmt,
            &brush_text,
            &brush_muted,
            &model.selected_detail,
            view,
            layout.pad,
            fy + 8.0,
            width - layout.pad * 2.0,
        )?;
    }

    rt.EndDraw(None, None)?;
    Ok(())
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
        if view.reduce_motion {
            return cell
                .events
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>()
                .join("·");
        }
        let names: Vec<&str> = cell.events.iter().map(|e| e.name.as_str()).collect();
        if view.dual_anim.active && !view.dual_anim.finished(view.now_ms) {
            let t = view.dual_anim.elapsed(view.now_ms) as f32 / view.dual_anim.duration_ms as f32;
            if t < 0.5 {
                return names[0].to_string();
            }
            return names[1.min(names.len() - 1)].to_string();
        }
        // Settled: prefer festival caption for oracle readability; memorial remains in footer.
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
    // Crossfade dip in the middle of the short transition, then restore.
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
    fmt: &IDWriteTextFormat,
    brush_text: &ID2D1SolidColorBrush,
    brush_muted: &ID2D1SolidColorBrush,
    detail: &SelectedDetail,
    view: &PaintView<'_>,
    x: f32,
    mut y: f32,
    w: f32,
) -> Result<()> {
    if view.footer_festival && !detail.festivals.is_empty() {
        let line = detail.festivals.join(" · ");
        draw_text(rt, dwrite, &line, fmt, brush_text, x, y, w, 18.0)?;
        y += 20.0;
    }
    if view.footer_yiji {
        if !detail.yi.is_empty() {
            let yi = format!("宜 {}", detail.yi.join(" "));
            draw_text(rt, dwrite, &yi, fmt, brush_muted, x, y, w, 32.0)?;
            y += 28.0;
        }
        if !detail.ji.is_empty() {
            let ji = format!("忌 {}", detail.ji.join(" "));
            draw_text(rt, dwrite, &ji, fmt, brush_muted, x, y, w, 32.0)?;
            y += 28.0;
        }
    }
    if view.footer_countdown {
        if let Some(ref cd) = detail.countdown {
            let line = format!("距{}还有 {} 天 ({})", cd.name, cd.days, cd.date);
            draw_text(rt, dwrite, &line, fmt, brush_text, x, y, w, 18.0)?;
        }
    }
    Ok(())
}

unsafe fn make_format(
    dwrite: &IDWriteFactory,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
) -> Result<IDWriteTextFormat> {
    dwrite.CreateTextFormat(
        w!("Segoe UI"),
        None,
        weight,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        w!("zh-cn"),
    )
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
    let layout = dwrite.CreateTextLayout(&wide, format, w, h)?;
    rt.DrawTextLayout(
        Vector2 { X: x, Y: y },
        &layout,
        brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
    );
    Ok(())
}

pub fn hit_today(x: f32, y: f32) -> bool {
    y < 40.0 && x >= 10.0 && x <= 60.0
}
pub fn hit_prev(x: f32, y: f32, width: f32) -> bool {
    y < 44.0 && x > width - 78.0 && x < width - 50.0
}
pub fn hit_next(x: f32, y: f32, width: f32) -> bool {
    y < 44.0 && x > width - 44.0 && x < width - 16.0
}
pub fn hit_cell(x: f32, y: f32, width: f32, height: f32, footer_visible: bool) -> Option<usize> {
    let layout = Layout::default();
    let grid_top = layout.header_h + layout.subtitle_h + layout.week_h;
    let grid_bottom = if footer_visible {
        height - layout.footer_h
    } else {
        height - layout.pad
    };
    if y < grid_top || y > grid_bottom || x < layout.pad || x > width - layout.pad {
        return None;
    }
    let cell_w = (width - layout.pad * 2.0) / 7.0;
    let body_h = grid_bottom - grid_top;
    let cell_h = body_h / 6.0;
    let col = ((x - layout.pad) / cell_w) as usize;
    let row = ((y - grid_top) / cell_h) as usize;
    if col > 6 || row > 5 {
        return None;
    }
    Some(row * 7 + col)
}

#[allow(dead_code)]
pub fn client_size(rect: RECT) -> (f32, f32) {
    ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32)
}