use std::path::Path;

use anyhow::Context as _;
use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{
                Common::{
                    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
                },
                *,
            },
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
                DeleteObject, HBITMAP, HDC, HGDIOBJ, SelectObject,
            },
        },
    },
    core::w,
};
use windows_numerics::Vector2;

use super::layout::{Color, Dir, Item, Measure, Rect, Scene};

pub struct Bitmap {
    pub dc: HDC,
    pub width: i32,
    pub height: i32,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *const u8,
}

impl Bitmap {
    pub fn new(width: i32, height: i32) -> anyhow::Result<Bitmap> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: a memory DC compatible with the screen; it is deleted in Drop or below.
        let dc = unsafe { CreateCompatibleDC(None) };
        let mut bits = std::ptr::null_mut();
        // SAFETY: info describes a 32-bit top-down DIB and bits receives its memory.
        let bitmap = unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) };
        match bitmap {
            Ok(bitmap) => {
                // SAFETY: both handles are live.
                let old = unsafe { SelectObject(dc, bitmap.into()) };
                Ok(Bitmap {
                    dc,
                    width,
                    height,
                    bitmap,
                    old,
                    bits: bits.cast(),
                })
            }
            Err(e) => {
                // SAFETY: dc was created above and nothing is selected into it.
                let _ = unsafe { DeleteDC(dc) };
                Err(e).context("create the widget bitmap")
            }
        }
    }

    pub fn rgba(&self) -> Vec<u8> {
        // SAFETY: the DIB holds width * height BGRA pixels for as long as self lives.
        let bgra = unsafe { std::slice::from_raw_parts(self.bits, (self.width * self.height * 4) as usize) };
        let mut out = Vec::with_capacity(bgra.len());
        for p in bgra.as_chunks::<4>().0 {
            let alpha = u32::from(p[3]);
            let straight = |c: u8| {
                (u32::from(c) * 255 + alpha / 2)
                    .checked_div(alpha)
                    .unwrap_or(0)
                    .min(255) as u8
            };
            out.extend([straight(p[2]), straight(p[1]), straight(p[0]), p[3]]);
        }
        out
    }

    pub fn save_png(&self, path: &Path) -> anyhow::Result<()> {
        let file = std::fs::File::create(path).with_context(|| format!("write {}", path.display()))?;
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.rgba())?;
        writer.finish()?;
        Ok(())
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: the handles were made in new and are released once.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Painter {
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
}

fn color([r, g, b, a]: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn area(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.x + r.w,
        bottom: r.y + r.h,
    }
}

impl Painter {
    pub fn new() -> anyhow::Result<Painter> {
        // SAFETY: plain factory creation.
        let d2d = unsafe { D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        // SAFETY: plain factory creation.
        let dwrite = unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) }?;
        Ok(Painter { d2d, dwrite })
    }

    fn layout(&self, text: &str, size: f32, weight: u16, w: f32, h: f32) -> windows::core::Result<IDWriteTextLayout> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: the strings outlive the calls.
        unsafe {
            let format = self.dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT(i32::from(weight)),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size.max(1.0),
                w!("en-us"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            let ellipsis = self.dwrite.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(&trimming, &ellipsis)?;
            self.dwrite.CreateTextLayout(&wide, &format, w.max(0.0), h.max(0.0))
        }
    }

    pub fn draw(&self, scene: &Scene, bitmap: &Bitmap, scale: f32) -> anyhow::Result<()> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0 * scale,
            dpiY: 96.0 * scale,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let bounds = RECT {
            left: 0,
            top: 0,
            right: bitmap.width,
            bottom: bitmap.height,
        };
        // SAFETY: the DC and every object used below outlive the drawing pass.
        unsafe {
            let target = self.d2d.CreateDCRenderTarget(&props)?;
            target.BindDC(bitmap.dc, &bounds)?;
            target.BeginDraw();
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.Clear(None);
            for item in &scene.items {
                self.item(&target, item)?;
            }
            target.EndDraw(None, None)?;
        }
        Ok(())
    }

    unsafe fn item(&self, target: &ID2D1RenderTarget, item: &Item) -> windows::core::Result<()> {
        // SAFETY: called between BeginDraw and EndDraw on a live target.
        unsafe {
            match item {
                Item::Fill {
                    rect,
                    radius,
                    from,
                    to,
                    dir,
                } => {
                    let shape = D2D1_ROUNDED_RECT {
                        rect: area(*rect),
                        radiusX: *radius,
                        radiusY: *radius,
                    };
                    if from == to {
                        let brush = target.CreateSolidColorBrush(&color(*from), None)?;
                        target.FillRoundedRectangle(&shape, &brush);
                    } else {
                        let stops = [
                            D2D1_GRADIENT_STOP {
                                position: 0.0,
                                color: color(*from),
                            },
                            D2D1_GRADIENT_STOP {
                                position: 1.0,
                                color: color(*to),
                            },
                        ];
                        let stops =
                            target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                        let start = Vector2::new(rect.x, rect.y);
                        let end = match dir {
                            Dir::Down => Vector2::new(rect.x, rect.y + rect.h),
                            Dir::Right => Vector2::new(rect.x + rect.w, rect.y),
                            Dir::Diagonal => Vector2::new(rect.x + rect.w, rect.y + rect.h),
                        };
                        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                            startPoint: start,
                            endPoint: end,
                        };
                        let brush = target.CreateLinearGradientBrush(&line, None, &stops)?;
                        target.FillRoundedRectangle(&shape, &brush);
                    }
                }
                Item::Text {
                    rect,
                    text,
                    size,
                    weight,
                    color: tint,
                    strike,
                } => {
                    let layout = self.layout(text, *size, *weight, rect.w, rect.h)?;
                    if *strike {
                        let range = DWRITE_TEXT_RANGE {
                            startPosition: 0,
                            length: text.encode_utf16().count() as u32,
                        };
                        layout.SetStrikethrough(true, range)?;
                    }
                    let brush = target.CreateSolidColorBrush(&color(*tint), None)?;
                    target.DrawTextLayout(
                        Vector2::new(rect.x, rect.y),
                        &layout,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                    );
                }
                Item::Push(rect) => target.PushAxisAlignedClip(&area(*rect), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE),
                Item::Pop => target.PopAxisAlignedClip(),
            }
        }
        Ok(())
    }
}

impl Measure for Painter {
    fn text(&self, text: &str, size: f32, weight: u16) -> (f32, f32) {
        let fallback = (text.chars().count() as f32 * size * 0.6, size * 1.35);
        let Ok(layout) = self.layout(text, size, weight, 100_000.0, 0.0) else {
            return fallback;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: metrics is a valid out pointer.
        match unsafe { layout.GetMetrics(&mut metrics) } {
            Ok(()) => (metrics.widthIncludingTrailingWhitespace.ceil(), metrics.height.ceil()),
            Err(_) => fallback,
        }
    }
}
