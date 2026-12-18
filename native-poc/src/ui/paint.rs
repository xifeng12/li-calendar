//! Shared calendar painter for popup/desktop HWNDs.

use super::d2d::{color, D2dCtx};
use crate::calendar::{CaptionKind, MonthModel};
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows_numerics::Vector2;

pub struct Layout {
    pub header_h: f32,
    pub week_h: f32,
    pub pad: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            header_h: 44.0,
            week_h: 28.0,
            pad: 10.0,
        }
    }
}

pub unsafe fn paint_month(
    ctx: &D2dCtx,
    model: &MonthModel,
    width: f32,
    height: f32,
    interactive_chrome: bool,
) -> Result<()> {
    let Some(rt) = ctx.render.as_ref() else {
        return Ok(());
    };
    let layout = Layout::default();
    rt.BeginDraw();
    let clear = color(0.98, 0.98, 0.97, 1.0);
    rt.Clear(Some(&clear as *const _));

    let brush_text: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.12, 0.12, 0.14, 1.0), None)?;
    let brush_muted: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.55, 0.55, 0.58, 1.0), None)?;
    let brush_accent: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.85, 0.25, 0.2, 1.0), None)?;
    let brush_sel: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.2, 0.45, 0.85, 0.18), None)?;
    let brush_line: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.88, 0.88, 0.9, 1.0), None)?;
    let brush_jieqi: ID2D1SolidColorBrush = rt.CreateSolidColorBrush(&color(0.15, 0.55, 0.35, 1.0), None)?;

    let title_fmt = make_format(&ctx.dwrite, 18.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
    let cell_fmt = make_format(&ctx.dwrite, 14.0, DWRITE_FONT_WEIGHT_NORMAL)?;
    let cap_fmt = make_format(&ctx.dwrite, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?;
    let week_fmt = make_format(&ctx.dwrite, 12.0, DWRITE_FONT_WEIGHT_MEDIUM)?;

    // Header
    draw_text(rt, &ctx.dwrite, &model.title, &title_fmt, &brush_text, layout.pad, 10.0, width - 120.0, 28.0)?;
    if interactive_chrome {
        draw_text(rt, &ctx.dwrite, "<", &title_fmt, &brush_text, width - 90.0, 10.0, 30.0, 28.0)?;
        draw_text(rt, &ctx.dwrite, ">", &title_fmt, &brush_text, width - 50.0, 10.0, 30.0, 28.0)?;
    }

    // Weekday row
    let grid_top = layout.header_h;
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
            grid_top + 4.0,
            cell_w,
            layout.week_h,
        )?;
    }

    let body_top = grid_top + layout.week_h;
    let body_h = height - body_top - layout.pad;
    let cell_h = body_h / 6.0;

    for (idx, cell) in model.cells.iter().enumerate() {
        let row = (idx / 7) as f32;
        let col = (idx % 7) as f32;
        let x = layout.pad + col * cell_w;
        let y = body_top + row * cell_h;

        // grid line
        rt.DrawLine(
            Vector2 { X: x, Y: y },
            Vector2 {
                X: x + cell_w,
                Y: y,
            },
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
        let day = cell.day.to_string();
        draw_text(rt, &ctx.dwrite, &day, &cell_fmt, day_brush, x + 4.0, y + 4.0, cell_w - 8.0, 18.0)?;

        if !cell.caption.is_empty() {
            let cap_brush = match cell.caption_kind {
                CaptionKind::JieQiSample => &brush_jieqi,
                CaptionKind::FestivalSample => &brush_accent,
                _ => &brush_muted,
            };
            draw_text(
                rt,
                &ctx.dwrite,
                &cell.caption,
                &cap_fmt,
                cap_brush,
                x + 4.0,
                y + 22.0,
                cell_w - 8.0,
                16.0,
            )?;
        }
    }

    rt.EndDraw(None, None)?;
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

/// Hit-test helpers for popup chrome / cells.
pub fn hit_prev(x: f32, y: f32, width: f32) -> bool {
    y < 44.0 && x > width - 90.0 && x < width - 60.0
}
pub fn hit_next(x: f32, y: f32, width: f32) -> bool {
    y < 44.0 && x > width - 50.0 && x < width - 20.0
}
pub fn hit_cell(x: f32, y: f32, width: f32, height: f32) -> Option<usize> {
    let layout = Layout::default();
    let body_top = layout.header_h + layout.week_h;
    if y < body_top || x < layout.pad || x > width - layout.pad {
        return None;
    }
    let cell_w = (width - layout.pad * 2.0) / 7.0;
    let body_h = height - body_top - layout.pad;
    let cell_h = body_h / 6.0;
    let col = ((x - layout.pad) / cell_w) as usize;
    let row = ((y - body_top) / cell_h) as usize;
    if col > 6 || row > 5 {
        return None;
    }
    Some(row * 7 + col)
}

#[allow(dead_code)]
pub fn client_size(rect: RECT) -> (f32, f32) {
    ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32)
}
