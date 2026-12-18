//! Shared calendar painter for popup/desktop HWNDs.

use super::d2d::{color, D2dCtx};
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
            header_h: 36.0,
            subtitle_h: 22.0,
            week_h: 26.0,
            footer_h: 92.0,
            pad: 10.0,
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
    pub anim_tick: u64,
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

    draw_text(
        rt,
        &ctx.dwrite,
        &model.title,
        &title_fmt,
        &brush_text,
        layout.pad,
        8.0,
        width - 160.0,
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
        draw_text(rt, &ctx.dwrite, "今天", &sub_fmt, &brush_text, layout.pad, 8.0, 44.0, 22.0)?;
        draw_text(rt, &ctx.dwrite, "<", &title_fmt, &brush_text, width - 90.0, 8.0, 30.0, 28.0)?;
        draw_text(rt, &ctx.dwrite, ">", &title_fmt, &brush_text, width - 50.0, 8.0, 30.0, 28.0)?;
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
                let label = weather_label(*icon);
                draw_text(
                    rt,
                    &ctx.dwrite,
                    label,
                    &cap_fmt,
                    &brush_muted,
                    x + cell_w - 16.0,
                    y + cell_h - 18.0,
                    14.0,
                    14.0,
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

fn weather_label(icon: WeatherIcon) -> &'static str {
    match icon {
        WeatherIcon::Clear | WeatherIcon::MainlyClear => "晴",
        WeatherIcon::PartlyCloudy | WeatherIcon::Overcast => "云",
        WeatherIcon::Fog => "雾",
        WeatherIcon::Drizzle
        | WeatherIcon::FreezingDrizzle
        | WeatherIcon::Rain
        | WeatherIcon::FreezingRain
        | WeatherIcon::RainShowers => "雨",
        WeatherIcon::Snow | WeatherIcon::SnowGrains | WeatherIcon::SnowShowers => "雪",
        WeatherIcon::Thunderstorm | WeatherIcon::ThunderstormHail => "雷",
        WeatherIcon::Unknown => "-",
    }
}

fn cell_caption(
    cell: &crate::calendar::Cell,
    view: &PaintView<'_>,
    _model: &MonthModel,
) -> String {
    if cell.is_selected && cell.events.len() >= 2 && !view.reduce_motion {
        let names: Vec<&str> = cell.events.iter().map(|e| e.name.as_str()).collect();
        let idx = ((view.anim_tick / 200) as usize) % names.len();
        return names[idx].to_string();
    }
    if cell.is_selected && cell.events.len() >= 2 && view.reduce_motion {
        return cell
            .events
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>()
            .join("·");
    }
    cell.display_text.clone()
}

fn caption_fade_alpha(cell: &crate::calendar::Cell, view: &PaintView<'_>) -> f32 {
    if !cell.is_selected || cell.events.len() < 2 || view.reduce_motion {
        return 1.0;
    }
    let phase = (view.anim_tick % 200) as f32 / 200.0;
  if phase < 0.15 {
        1.0 - phase / 0.15 * 0.85
    } else if phase > 0.85 {
        (phase - 0.85) / 0.15 * 0.85 + 0.15
    } else {
        0.15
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
            let yi = format!("宜 {}", detail.yi.iter().take(6).cloned().collect::<Vec<_>>().join(" "));
            draw_text(rt, dwrite, &yi, fmt, brush_muted, x, y, w, 18.0)?;
            y += 18.0;
        }
        if !detail.ji.is_empty() {
            let ji = format!("忌 {}", detail.ji.iter().take(6).cloned().collect::<Vec<_>>().join(" "));
            draw_text(rt, dwrite, &ji, fmt, brush_muted, x, y, w, 18.0)?;
            y += 18.0;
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
    y < 36.0 && x >= 10.0 && x <= 58.0
}
pub fn hit_prev(x: f32, y: f32, width: f32) -> bool {
    y < 44.0 && x > width - 90.0 && x < width - 60.0
}
pub fn hit_next(x: f32, y: f32, width: f32) -> bool {
    y < 44.0 && x > width - 50.0 && x < width - 20.0
}
pub fn hit_cell(x: f32, y: f32, width: f32, height: f32) -> Option<usize> {
    let layout = Layout::default();
    let grid_top = layout.header_h + layout.subtitle_h + layout.week_h;
    let grid_bottom = height - layout.footer_h;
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