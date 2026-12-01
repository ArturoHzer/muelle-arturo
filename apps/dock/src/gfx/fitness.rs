//! Anti-aliased steel and rubber, rasterized once at the companion's DPI.
use super::*;
use windows::Win32::Graphics::Direct2D::ID2D1Brush;

impl Gfx {
    pub(crate) fn barbell_brush(&self, width: u32, height: u32) -> Result<CompositionSurfaceBrush> {
        self.draw(width, height, |dc| {
            paint_barbell(dc, width as f32, height as f32)
        })
    }
}

pub(crate) fn paint_barbell(dc: &ID2D1DeviceContext, width: f32, height: f32) -> Result<()> {
    let point = |x, y| Vector2::new(x * width / 100.0, y * height / 26.0);
    let gradient = |stops: &[(f32, [f32; 3])], horizontal: bool| -> Result<ID2D1Brush> {
        let stops: Vec<_> = stops
            .iter()
            .map(|&(position, [r, g, b])| D2D1_GRADIENT_STOP {
                position,
                color: rgb(r, g, b, 1.0),
            })
            .collect();
        // SAFETY: All resources belong to this live drawing context.
        unsafe {
            let collection = dc.CreateGradientStopCollection(
                &stops,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_BUFFER_PRECISION_8BPC_UNORM,
                D2D1_EXTEND_MODE_CLAMP,
                D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
            )?;
            Ok(dc
                .CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: point(0.0, 0.0),
                        endPoint: if horizontal {
                            point(22.0, 0.0)
                        } else {
                            point(0.0, 26.0)
                        },
                    },
                    None,
                    &collection,
                )?
                .cast()?)
        }
    };
    let steel = gradient(
        &[
            (0.0, [0.20, 0.25, 0.30]),
            (0.38, [0.76, 0.83, 0.90]),
            (0.48, [1.0, 1.0, 1.0]),
            (0.56, [0.55, 0.63, 0.71]),
            (1.0, [0.15, 0.19, 0.25]),
        ],
        false,
    )?;
    let rubber = gradient(
        &[
            (0.0, [0.27, 0.33, 0.40]),
            (0.14, [0.53, 0.60, 0.65]),
            (0.28, [0.18, 0.23, 0.29]),
            (0.73, [0.06, 0.09, 0.12]),
            (1.0, [0.22, 0.28, 0.33]),
        ],
        false,
    )?;
    let round = |x: f32, y: f32, w: f32, h: f32, r: f32, brush: &ID2D1Brush| {
        let a = point(x, y);
        let b = point(x + w, y + h);
        // SAFETY: Geometry and brushes live for this immediate draw.
        unsafe {
            dc.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: a.X,
                        top: a.Y,
                        right: b.X,
                        bottom: b.Y,
                    },
                    radiusX: r * width / 100.0,
                    radiusY: r * height / 26.0,
                },
                brush,
            );
        }
    };
    let dark = unsafe { dc.CreateSolidColorBrush(&rgb(0.025, 0.04, 0.06, 1.0), None)? }.cast()?;
    let edge = unsafe { dc.CreateSolidColorBrush(&rgb(0.74, 0.83, 0.91, 0.60), None)? }.cast()?;
    let grip = unsafe { dc.CreateSolidColorBrush(&rgb(0.18, 0.23, 0.28, 0.65), None)? };
    round(1.0, 10.6, 98.0, 5.0, 1.2, &dark);
    round(1.5, 10.8, 97.0, 3.8, 0.9, &steel);
    for x in [5.0, 90.5] {
        round(x, 8.8, 4.5, 8.4, 1.0, &steel);
    }
    // Two plates per sleeve: rounded rubber bodies, inset bevels, rim highlights.
    for (x, y, w, h) in [
        (9.0, 4.0, 6.5, 18.0),
        (15.5, 1.0, 8.0, 24.0),
        (76.5, 1.0, 8.0, 24.0),
        (84.5, 4.0, 6.5, 18.0),
    ] {
        round(x, y, w, h, 2.0, &dark);
        round(x + 0.6, y + 0.5, w - 1.2, h - 1.0, 1.5, &rubber);
        round(x + 0.8, y + 2.0, 0.65, h - 4.0, 0.3, &edge);
        round(x + w - 1.5, y + 2.0, 0.5, h - 4.0, 0.25, &dark);
    }
    for base in [32.0, 59.0] {
        for i in 0..7 {
            let x = base + i as f32 * 1.3;
            unsafe {
                dc.DrawLine(
                    point(x, 11.0),
                    point(x + 1.0, 14.3),
                    &grip,
                    (width / 350.0).max(0.22),
                    None,
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "fitness_preview.rs"]
mod preview;
