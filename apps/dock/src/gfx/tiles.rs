//! Versión de Arturo: los mosaicos que hacen del dock un híbrido con la barra
//! de Windows: reloj y fecha, Wi-Fi/volumen/batería y mostrar escritorio.
//! Se dibujan como un ícono más, con la misma forma que el botón de Inicio.

use anyhow::Result;
use windows::{
    UI::Composition::CompositionSurfaceBrush,
    Win32::Graphics::{
        Direct2D::{
            Common::D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
            D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, ID2D1DeviceContext, ID2D1SolidColorBrush,
        },
        DirectWrite::{
            DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
            DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_NO_WRAP,
        },
    },
    core::{PCWSTR, w},
};

use muelle_shell::icons::IconImage;
use windows_numerics::Vector2;

use super::{Gfx, icon_font, rgb, text_font};

/// Lo que muestra un mosaico.
pub(crate) enum TileFace<'a> {
    /// La hora grande y la fecha abajo.
    Clock { time: &'a str, date: &'a str },
    /// Íconos de red y volumen arriba; la batería abajo si la hay.
    Status {
        network: char,
        volume: char,
        bluetooth: bool,
        battery: Option<&'a str>,
    },
    /// Uso de una IA: anillo con el porcentaje y el logo adentro.
    Usage {
        percent: Option<u8>,
        logo: Option<&'a IconImage>,
        accent: (f32, f32, f32),
    },
    /// Mostrar escritorio.
    Desktop,
    /// Un solo símbolo grande (red, volumen o Bluetooth en la barra completa).
    Glyph(char),
}

/// Glifos de Segoe Fluent Icons (los mismos puntos en Segoe MDL2 Assets).
pub(crate) mod glyph {
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const VOLUME: char = '\u{E767}';
    pub const DESKTOP: char = '\u{E7F4}';
    pub const BLUETOOTH: char = '\u{E702}';
}

impl Gfx {
    /// Un mosaico de `side` píxeles, con la forma de los íconos de macOS.
    pub fn tile_brush(&self, side: u32, face: &TileFace<'_>) -> Result<CompositionSurfaceBrush> {
        let size = side as f32;
        self.draw(side, side, |dc| {
            // Como la barra de arriba: sin cuadro de fondo, solo el símbolo.
            let inset = size * 0.02;
            let tile = D2D_RECT_F {
                left: inset,
                top: inset,
                right: size - inset,
                bottom: size - inset,
            };
            let radius = (size - 2.0 * inset) * 0.225;
            // SAFETY: Los pinceles viven durante las llamadas de dibujo.
            unsafe {
                let _ = radius;
                let white = dc.CreateSolidColorBrush(&rgb(1.0, 1.0, 1.0, 0.97), None)?;
                let soft = dc.CreateSolidColorBrush(&rgb(1.0, 1.0, 1.0, 0.72), None)?;
                let inner = tile.right - tile.left;
                let band = |top: f32, bottom: f32| D2D_RECT_F {
                    left: tile.left,
                    top: tile.top + inner * top,
                    right: tile.right,
                    bottom: tile.top + inner * bottom,
                };
                match face {
                    TileFace::Clock { time, date } => {
                        self.tile_text(
                            dc,
                            time,
                            text_font(),
                            DWRITE_FONT_WEIGHT_NORMAL,
                            inner * 0.37,
                            band(0.04, 0.56),
                            &white,
                        )?;
                        self.tile_text(
                            dc,
                            date,
                            text_font(),
                            DWRITE_FONT_WEIGHT_NORMAL,
                            inner * 0.27,
                            band(0.52, 0.94),
                            &soft,
                        )?;
                    }
                    TileFace::Status {
                        network,
                        volume,
                        bluetooth,
                        battery,
                    } => {
                        let mut glyphs = format!("{network}\u{2009}{volume}");
                        if *bluetooth {
                            glyphs.push('\u{2009}');
                            glyphs.push(glyph::BLUETOOTH);
                        }
                        let glyph_size = if *bluetooth { 0.27 } else { 0.34 };
                        let (top, bottom) = if battery.is_some() {
                            (0.08, 0.58)
                        } else {
                            (0.0, 1.0)
                        };
                        self.tile_text(
                            dc,
                            &glyphs,
                            icon_font(),
                            DWRITE_FONT_WEIGHT_NORMAL,
                            inner * glyph_size,
                            band(top, bottom),
                            &white,
                        )?;
                        if let Some(battery) = battery {
                            self.tile_text(
                                dc,
                                battery,
                                text_font(),
                                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                                inner * 0.24,
                                band(0.56, 0.94),
                                &soft,
                            )?;
                        }
                    }
                    TileFace::Usage {
                        percent,
                        logo,
                        accent,
                    } => {
                        let center = Vector2 {
                            X: (tile.left + tile.right) / 2.0,
                            Y: (tile.top + tile.bottom) / 2.0,
                        };
                        let radius = inner * 0.40;
                        let stroke = (inner * 0.075).max(1.5);
                        let track = dc.CreateSolidColorBrush(&rgb(1.0, 1.0, 1.0, 0.16), None)?;
                        dc.DrawEllipse(
                            &D2D1_ELLIPSE {
                                point: center,
                                radiusX: radius,
                                radiusY: radius,
                            },
                            &track,
                            stroke,
                            None,
                        );
                        if let Some(percent) = percent {
                            let color = dc.CreateSolidColorBrush(
                                &rgb(accent.0, accent.1, accent.2, 1.0),
                                None,
                            )?;
                            const STEPS: usize = 90;
                            let steps = usize::from((*percent).min(100)) * STEPS / 100;
                            for index in 0..steps {
                                let start = -std::f32::consts::FRAC_PI_2
                                    + index as f32 * std::f32::consts::TAU / STEPS as f32;
                                let end = start + std::f32::consts::TAU / STEPS as f32;
                                dc.DrawLine(
                                    Vector2 {
                                        X: center.X + radius * start.cos(),
                                        Y: center.Y + radius * start.sin(),
                                    },
                                    Vector2 {
                                        X: center.X + radius * end.cos(),
                                        Y: center.Y + radius * end.sin(),
                                    },
                                    &color,
                                    stroke,
                                    None,
                                );
                            }
                        }
                        let text = percent.map_or_else(|| "—".to_owned(), |p| format!("{p}%"));
                        if let Some(logo) = logo {
                            let side = inner * 0.30;
                            super::draw_image_in(
                                dc,
                                logo,
                                D2D_RECT_F {
                                    left: center.X - side / 2.0,
                                    top: center.Y - side * 0.85,
                                    right: center.X + side / 2.0,
                                    bottom: center.Y + side * 0.15,
                                },
                                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                            )?;
                            self.tile_text(
                                dc,
                                &text,
                                text_font(),
                                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                                inner * 0.17,
                                band(0.50, 0.74),
                                &white,
                            )?;
                        } else {
                            self.tile_text(
                                dc,
                                &text,
                                text_font(),
                                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                                inner * 0.22,
                                band(0.0, 1.0),
                                &white,
                            )?;
                        }
                    }
                    TileFace::Glyph(symbol) => {
                        let text: String = [*symbol].iter().collect();
                        self.tile_text(
                            dc,
                            &text,
                            icon_font(),
                            DWRITE_FONT_WEIGHT_NORMAL,
                            inner * 0.44,
                            band(0.0, 1.0),
                            &white,
                        )?;
                    }
                    TileFace::Desktop => {
                        let text: String = [glyph::DESKTOP].iter().collect();
                        self.tile_text(
                            dc,
                            &text,
                            icon_font(),
                            DWRITE_FONT_WEIGHT_NORMAL,
                            inner * 0.42,
                            band(0.0, 1.0),
                            &white,
                        )?;
                    }
                }
            }
            Ok(())
        })
    }

    /// Texto centrado en `area`, de una sola línea.
    #[allow(clippy::too_many_arguments)]
    fn tile_text(
        &self,
        dc: &ID2D1DeviceContext,
        text: &str,
        font: PCWSTR,
        weight: DWRITE_FONT_WEIGHT,
        font_size: f32,
        area: D2D_RECT_F,
        brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let utf16: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: El texto, el formato y el pincel viven durante la llamada.
        unsafe {
            let format = self.dwrite.CreateTextFormat(
                font,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font_size.max(1.0),
                w!(""),
            )?;
            format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            dc.DrawText(
                &utf16,
                &format,
                &area,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Ok(())
    }
}
