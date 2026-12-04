#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Icon,
    Separator,
}

/// Dock dimensions in caller-selected logical or physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub icon: f32,
    pub gap: f32,
    pub padding: f32,
    pub separator_width: f32,
    pub separator_margin: f32,
}

impl Metrics {
    pub const DEFAULT: Self = Self {
        icon: 48.0,
        // Windows icons fill their square; unlike macOS icons, they have no
        // built-in margin, so the dock provides the spacing.
        gap: 12.0,
        padding: 9.0,
        separator_width: 1.0,
        separator_margin: 7.0,
    };

    #[must_use]
    pub fn scaled(self, scale: f32) -> Self {
        Self {
            icon: self.icon * scale,
            gap: self.gap * scale,
            padding: self.padding * scale,
            // Keep the divider at least one pixel wide so it remains visible.
            separator_width: (self.separator_width * scale).max(1.0),
            separator_margin: self.separator_margin * scale,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub kind: ItemKind,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    /// End of the elastic app strip. A fixed trailing widget adds to `width`
    /// without stretching its own space during icon magnification.
    pub elastic_width: f32,
    pub height: f32,
    pub slots: Vec<Slot>,
    /// Versión de Arturo (barra tipo Windows): solo los íconos de este rango
    /// de `slots` se agrandan; los de los lados se quedan quietos.
    pub center: Option<(usize, usize)>,
    /// Versión de Arturo: dónde empieza el clima cuando va a la izquierda.
    pub widget_x: Option<f32>,
}

/// ```
/// use muelle_core::layout::{ItemKind, Metrics, layout};
/// let result = layout(&[ItemKind::Icon, ItemKind::Icon], &Metrics::DEFAULT);
/// assert_eq!(result.width, 9.0 + 48.0 + 12.0 + 48.0 + 9.0);
/// ```
#[must_use]
pub fn layout(items: &[ItemKind], metrics: &Metrics) -> Layout {
    let m = metrics;
    let mut x = m.padding;
    let slots: Vec<Slot> = items
        .iter()
        .map(|&kind| {
            let rect = match kind {
                ItemKind::Icon => Rect {
                    x,
                    y: m.padding,
                    width: m.icon,
                    height: m.icon,
                },
                ItemKind::Separator => Rect {
                    x: x + m.separator_margin,
                    y: m.padding + m.icon * 0.1,
                    width: m.separator_width,
                    height: m.icon * 0.8,
                },
            };
            x += match kind {
                ItemKind::Icon => m.icon,
                ItemKind::Separator => m.separator_width + 2.0 * m.separator_margin,
            } + m.gap;
            Slot { kind, rect }
        })
        .collect();

    let content_end = if slots.is_empty() { x } else { x - m.gap };
    Layout {
        width: content_end + m.padding,
        elastic_width: content_end + m.padding,
        height: m.icon + 2.0 * m.padding,
        slots,
        center: None,
        widget_x: None,
    }
}

/// Versión de Arturo: reparte el dock a lo ancho de `total`, como la barra de
/// Windows. `slots[..left]` se pegan a la izquierda (seguidos de `widget`
/// píxeles para el clima, si lo hay), `slots[right..]` a la derecha, juntos, y
/// lo de en medio queda centrado. Los de los lados pueden traer su propio ancho.
pub fn spread(
    layout: &mut Layout,
    metrics: &Metrics,
    total: f32,
    left: usize,
    right: usize,
    widget: f32,
) {
    let n = layout.slots.len();
    let (left, right) = (left.min(n), right.clamp(left.min(n), n));
    let pad = metrics.padding;
    let gap = metrics.gap;
    // Izquierda: desde el borde.
    let mut x = pad;
    for slot in &mut layout.slots[..left] {
        // Los lados no se mueven: en píxel entero, para que el texto salga nítido.
        slot.rect.x = x.round();
        slot.rect.y = slot.rect.y.round();
        x += slot.rect.width + gap;
    }
    layout.widget_x = (widget > 0.0).then_some(x);
    // En medio: centrado en toda la barra. La línea de un divisor va dentro de
    // sus márgenes, que no cuentan para el centro: son iguales a ambos lados.
    if left < right {
        let first = layout.slots[left].rect;
        let last = layout.slots[right - 1].rect;
        let shift = (total - (last.x + last.width - first.x)) / 2.0 - first.x;
        for slot in &mut layout.slots[left..right] {
            slot.rect.x += shift;
        }
    }
    // Derecha: hasta el borde, casi pegados, como la bandeja de Windows.
    let mut x = total - pad;
    for slot in layout.slots[right..].iter_mut().rev() {
        x -= slot.rect.width;
        slot.rect.x = x.round();
        slot.rect.y = slot.rect.y.round();
        x -= gap / 4.0;
    }
    layout.width = total;
    layout.elastic_width = total;
    layout.center = Some((left, right));
}

#[cfg(test)]
mod tests {
    #[test]
    fn spread_sends_groups_to_edges_and_center() {
        let m = Metrics::DEFAULT;
        let kinds = [ItemKind::Icon; 5];
        let mut l = layout(&kinds, &m);
        spread(&mut l, &m, 1000.0, 1, 4, 50.0);
        assert_eq!(l.width, 1000.0);
        assert_eq!(l.slots[0].rect.x, m.padding);
        assert_eq!(l.widget_x, Some(m.padding + m.icon + m.gap));
        let mid = (l.slots[1].rect.x + l.slots[3].rect.x + m.icon) / 2.0;
        assert!((mid - 500.0).abs() < 0.01);
        assert!((l.slots[4].rect.x + m.icon - (1000.0 - m.padding)).abs() < 0.01);
    }

    #[test]
    fn spread_puts_the_sides_on_whole_pixels() {
        let m = Metrics::DEFAULT.scaled(35.0 / 48.0);
        let mut l = layout(&[ItemKind::Icon; 5], &m);
        spread(&mut l, &m, 1920.0, 2, 3, 0.0);
        for i in [0, 1, 3, 4] {
            let r = l.slots[i].rect;
            assert_eq!((r.x.fract(), r.y.fract()), (0.0, 0.0));
        }
    }

    #[test]
    fn spread_keeps_own_widths_and_packs_the_tray() {
        let m = Metrics::DEFAULT;
        let mut l = layout(&[ItemKind::Icon; 5], &m);
        l.slots[0].rect.width = 80.0;
        l.slots[3].rect.width = 30.0;
        l.slots[4].rect.width = 90.0;
        spread(&mut l, &m, 1000.0, 1, 3, 50.0);
        assert_eq!(l.widget_x, Some(m.padding + 80.0 + m.gap));
        assert_eq!(l.slots[4].rect.x, 1000.0 - m.padding - 90.0);
        assert_eq!(l.slots[3].rect.x, l.slots[4].rect.x - m.gap / 4.0 - 30.0);
    }

    use super::*;

    const M: Metrics = Metrics::DEFAULT;

    #[test]
    fn layout_should_be_only_padding_when_empty() {
        let result = layout(&[], &M);
        assert_eq!(
            (result.width, result.height),
            (2.0 * M.padding, M.icon + 2.0 * M.padding)
        );
    }

    #[test]
    fn layout_should_not_add_trailing_gap_after_last_icon() {
        let result = layout(&[ItemKind::Icon; 3], &M);
        assert_eq!(result.width, 3.0 * M.icon + 2.0 * M.gap + 2.0 * M.padding);
    }

    #[test]
    fn layout_should_space_icons_by_icon_plus_gap() {
        let result = layout(&[ItemKind::Icon; 2], &M);
        assert_eq!(
            result.slots[1].rect.x - result.slots[0].rect.x,
            M.icon + M.gap
        );
    }

    #[test]
    fn layout_should_center_separator_line_in_its_slot() {
        let result = layout(&[ItemKind::Icon, ItemKind::Separator, ItemKind::Icon], &M);
        let (left, line, right) = (
            result.slots[0].rect,
            result.slots[1].rect,
            result.slots[2].rect,
        );
        assert_eq!(
            line.x - (left.x + left.width),
            right.x - (line.x + line.width)
        );
    }

    #[test]
    fn layout_should_keep_icons_inside_dock_height() {
        let result = layout(&[ItemKind::Icon], &M);
        let rect = result.slots[0].rect;
        assert_eq!(rect.y + rect.height + M.padding, result.height);
    }

    #[test]
    fn scaled_should_keep_separator_at_least_one_pixel() {
        assert_eq!(M.scaled(0.5).separator_width, 1.0);
    }
}
