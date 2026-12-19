//! Shared Direct2D / DirectWrite factories (created lazily per window, not at tray-idle).

use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

pub struct D2dCtx {
    pub factory: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub render: Option<ID2D1HwndRenderTarget>,
}

impl D2dCtx {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Self {
                factory,
                dwrite,
                render: None,
            })
        }
    }

    pub fn ensure_target(
        &mut self,
        hwnd: windows::Win32::Foundation::HWND,
        width: u32,
        height: u32,
    ) -> Result<()> {
        unsafe {
            // Match HWND DPI so GetSize() DIPs line up with paint/hit-test.
            // pixelSize is physical client pixels from GetClientRect.
            let dpi = super::dpi::hwnd_dpi(hwnd) as f32;
            let size = D2D_SIZE_U { width, height };
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: size,
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt: ID2D1HwndRenderTarget = self.factory.CreateHwndRenderTarget(&props, &hwnd_props)?;
            self.render = Some(rt);
            Ok(())
        }
    }

    /// DIP size of the current HWND target (falls back to pixel size if unset).
    pub fn dip_size(&self, fallback_px_w: f32, fallback_px_h: f32) -> (f32, f32) {
        if let Some(rt) = &self.render {
            unsafe {
                let sz = rt.GetSize();
                if sz.width > 0.0 && sz.height > 0.0 {
                    return (sz.width, sz.height);
                }
            }
        }
        (fallback_px_w, fallback_px_h)
    }

    pub fn resize(&self, width: u32, height: u32) -> Result<()> {
        if let Some(rt) = &self.render {
            unsafe {
                rt.Resize(&D2D_SIZE_U { width, height })?;
            }
        }
        Ok(())
    }
}

pub fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}
