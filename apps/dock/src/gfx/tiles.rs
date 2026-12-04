//! Versión de Arturo: los mosaicos que hacen del dock un híbrido con la barra
//! de Windows: reloj y fecha, Wi-Fi/volumen/batería y mostrar escritorio.
//! Se dibujan como un ícono más, con la misma forma que el botón de Inicio.

use anyhow::Result;
use windows::{
    UI::Composition::CompositionSurfaceBrush,
    Win32::Graphics::{
        Direct2D::{
            Common::D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ROUNDED_RECT, ID2D1DeviceContext,
            ID2D1SolidColorBrush,
        },
        DirectWrite::{
            DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
            DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
        },
    },
    core::{PCWSTR, w},
};

use super::{Gfx, icon_font, rgb, text_font};

/// Lo que muestra un mosaico.
pub(crate) enum TileFace<'a> {
    /// La hora grande y la fecha abajo.
    Clock { time: &'a str, date: &'a str },
    /// Íconos de red y volumen arriba; la batería abajo si la hay.
    Status {
        network: char,
        volume: char,
        battery: Option<&'a str>,
    },
    /// Mostrar escritorio.
    Desktop,
}

/// Glifos de Segoe Fluent Icons (los mismos puntos en Segoe MDL2 Assets).
pub(crate) mod glyph {
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const VOLUME: char = '\u{E767}';
    pub const DESKTOP: char = '\u{E7F4}';
}

impl Gfx {
    /// Un mosaico de `side` píxeles, con la forma de los íconos de macOS.
    pub fn tile_brush(&self, side: u32, face: &TileFace<'_>) -> Result<CompositionSurfaceBrush> {
        let size = side as f32;
        self.draw(side, side, |dc| {
            let inset = size * 0.08;
            let tile = D2D_RECT_F {
                left: inset,
                top: inset,
                right: size - inset,
                bottom: size - inset,
            };
            let radius = (size - 2.0 * inset) * 0.225;
            // SAFETY: Los pinceles viven durante las llamadas de dibujo.
            unsafe {
                let fill = match face {
                    TileFace::Desktop => rgb(0.20, 0.22, 0.27, 0.96),
                    _ => rgb(0.11, 0.11, 0.13, 0.94),
                };
                let fill = dc.CreateSolidColorBrush(&fill, None)?;
                let rounded = D2D1_ROUNDED_RECT {
                    rect: tile,
                    radiusX: radius,
                    radiusY: radius,
                };
                dc.FillRoundedRectangle(&rounded, &fill);
                let rim = dc.CreateSolidColorBrush(&rgb(1.0, 1.0, 1.0, 0.14), None)?;
                dc.DrawRoundedRectangle(&rounded, &rim, (size * 0.012).max(1.0), None);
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
                            DWRITE_FONT_WEIGHT_SEMI_BOLD,
                            inner * 0.27,
                            band(0.10, 0.62),
                            &white,
                        )?;
                        self.tile_text(
                            dc,
                            date,
                            text_font(),
                            DWRITE_FONT_WEIGHT_MEDIUM,
                            inner * 0.15,
                            band(0.58, 0.88),
                            &soft,
                        )?;
                    }
                    TileFace::Status {
                        network,
                        volume,
                        battery,
                    } => {
                        let glyphs: String = [*network, ' ', *volume].iter().collect();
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
                            inner * 0.24,
                            band(top, bottom),
                            &white,
                        )?;
                        if let Some(battery) = battery {
                            self.tile_text(
                                dc,
                                battery,
                                text_font(),
                                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                                inner * 0.17,
                                band(0.56, 0.90),
                                &soft,
                            )?;
                        }
                    }
                    TileFace::Desktop => {
                        let text: String = [glyph::DESKTOP].iter().collect();
                        self.tile_text(
                            dc,
                            &text,
                            icon_font(),
                            DWRITE_FONT_WEIGHT_NORMAL,
                            inner * 0.46,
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
