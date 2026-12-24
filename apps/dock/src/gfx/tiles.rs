//! Versión de Arturo: los mosaicos que hacen del dock un híbrido con la barra
//! de Windows: reloj y fecha, Wi-Fi/volumen/batería y mostrar escritorio.
//! Se dibujan como un ícono más, con la misma forma que el botón de Inicio.

use anyhow::Result;
use windows::{
    UI::Composition::CompositionSurfaceBrush,
    Win32::Graphics::{
        Direct2D::{
            Common::D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_NONE,
            D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, ID2D1DeviceContext, ID2D1SolidColorBrush,
        },
        DirectWrite::{
            DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
            DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
            DWRITE_WORD_WRAPPING_NO_WRAP,
        },
    },
    core::{PCWSTR, w},
};

use muelle_shell::icons::IconImage;

use super::{Gfx, icon_font, rgb, text_font};

/// Lo que muestra un mosaico.
pub(crate) enum TileFace<'a> {
    /// La hora grande y la fecha abajo. `right`: alineadas a la derecha y del
    /// mismo tamaño, como el reloj de Windows.
    Clock {
        time: &'a str,
        date: &'a str,
        right: bool,
    },
    /// Íconos de red y volumen arriba; la batería abajo si la hay.
    Status {
        network: char,
        volume: char,
        bluetooth: bool,
        battery: Option<&'a str>,
    },
    /// Uso de una IA: el logo y, a un lado, el porcentaje.
    Usage {
        percent: Option<u8>,
        logo: Option<&'a IconImage>,
    },
    /// Mostrar escritorio.
    Desktop,
    /// Un periférico: su dibujo arriba y la batería abajo.
    Peripheral {
        symbol: char,
        percent: u8,
        charging: bool,
    },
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
    pub const CHEVRON_UP: char = '\u{E70E}';
    pub const MOUSE: char = '\u{E962}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const BATTERY: char = '\u{E83F}';
    pub const BOLT: char = '\u{E945}';

    /// La pila que se va vaciando, como la de Windows, con rayo si carga.
    pub fn battery(percent: u8, charging: bool) -> char {
        let level = u32::from(percent.min(100)) / 10;
        let code = match (charging, level) {
            (false, 10) => 0xE83F,
            (false, level) => 0xE850 + level,
            (true, 9..) => 0xE83E,
            (true, level) => 0xE85A + level,
        };
        char::from_u32(code).unwrap_or(BATTERY)
    }

    #[cfg(test)]
    #[test]
    fn battery_glyph_follows_the_level() {
        assert_eq!(battery(100, false), BATTERY);
        assert_eq!(battery(5, false), '\u{E850}');
        assert_eq!(battery(77, false), '\u{E857}');
        assert_eq!(battery(77, true), '\u{E861}');
        assert_eq!(battery(95, true), '\u{E83E}');
    }
}

impl Gfx {
    /// Un mosaico de `width` × `side` píxeles. Las medidas salen del alto.
    pub fn tile_brush(
        &self,
        width: u32,
        side: u32,
        face: &TileFace<'_>,
    ) -> Result<CompositionSurfaceBrush> {
        let size = side as f32;
        self.draw(width, side, |dc| {
            // Como la barra de arriba: sin cuadro de fondo, solo el símbolo.
            let inset = size * 0.02;
            let tile = D2D_RECT_F {
                left: inset,
                top: inset,
                right: width as f32 - inset,
                bottom: size - inset,
            };
            // SAFETY: Los pinceles viven durante las llamadas de dibujo.
            unsafe {
                let white = dc.CreateSolidColorBrush(&rgb(1.0, 1.0, 1.0, 0.97), None)?;
                let soft = dc.CreateSolidColorBrush(&rgb(1.0, 1.0, 1.0, 0.72), None)?;
                let inner = tile.bottom - tile.top;
                let band = |top: f32, bottom: f32| D2D_RECT_F {
                    left: tile.left,
                    top: tile.top + inner * top,
                    right: tile.right,
                    bottom: tile.top + inner * bottom,
                };
                match face {
                    TileFace::Clock {
                        time,
                        date,
                        right: true,
                    } => {
                        for (text, area) in [(time, band(0.04, 0.50)), (date, band(0.50, 0.96))] {
                            self.tile_text_aligned(
                                dc,
                                text,
                                text_font(),
                                DWRITE_FONT_WEIGHT_NORMAL,
                                (inner * 0.36).round(),
                                area,
                                &white,
                                DWRITE_TEXT_ALIGNMENT_TRAILING,
                            )?;
                        }
                    }
                    TileFace::Clock { time, date, .. } => {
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
                    TileFace::Usage { percent, logo } => {
                        let text = percent.map_or_else(|| "—".to_owned(), |p| format!("{p}%"));
                        let mut area = tile;
                        if let Some(logo) = logo {
                            let side = (inner * 0.46).round();
                            let top = tile.top + (inner - side) / 2.0;
                            super::draw_image_in(
                                dc,
                                logo,
                                D2D_RECT_F {
                                    left: tile.left,
                                    top,
                                    right: tile.left + side,
                                    bottom: top + side,
                                },
                                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                            )?;
                            area.left += side;
                        }
                        self.tile_text(
                            dc,
                            &text,
                            text_font(),
                            DWRITE_FONT_WEIGHT_SEMI_BOLD,
                            (inner * 0.34).round(),
                            area,
                            &white,
                        )?;
                    }
                    TileFace::Peripheral {
                        symbol,
                        percent,
                        charging,
                    } => {
                        let symbol: String = [*symbol].iter().collect();
                        // De lado: símbolo y número, con la letra de la hora.
                        let split = tile.left + inner * 0.6;
                        self.tile_text(
                            dc,
                            &symbol,
                            icon_font(),
                            DWRITE_FONT_WEIGHT_NORMAL,
                            inner * 0.44,
                            D2D_RECT_F {
                                left: tile.left + inner * 0.08,
                                right: split,
                                ..tile
                            },
                            &white,
                        )?;
                        // El rayito va tras el número; «100%» ocupa su lugar y ya no hace falta.
                        if *charging && *percent < 100 {
                            self.tile_text(
                                dc,
                                &glyph::BOLT.to_string(),
                                icon_font(),
                                DWRITE_FONT_WEIGHT_NORMAL,
                                inner * 0.3,
                                D2D_RECT_F {
                                    left: tile.left + inner * 1.36,
                                    right: tile.left + inner * 1.62,
                                    ..tile
                                },
                                &white,
                            )?;
                        }
                        self.tile_text_aligned(
                            dc,
                            &format!("{percent}%"),
                            text_font(),
                            DWRITE_FONT_WEIGHT_NORMAL,
                            (inner * 0.36).round(),
                            D2D_RECT_F {
                                left: split + inner * 0.1,
                                ..tile
                            },
                            &white,
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        )?;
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
        self.tile_text_aligned(
            dc,
            text,
            font,
            weight,
            font_size,
            area,
            brush,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn tile_text_aligned(
        &self,
        dc: &ID2D1DeviceContext,
        text: &str,
        font: PCWSTR,
        weight: DWRITE_FONT_WEIGHT,
        font_size: f32,
        area: D2D_RECT_F,
        brush: &ID2D1SolidColorBrush,
        alignment: DWRITE_TEXT_ALIGNMENT,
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
            format.SetTextAlignment(alignment)?;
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
