//! DPI/theme-aware icon and label cache; bounded shell asset delivery.

use anyhow::Result;
use muelle_core::frame::DockEdge;
use muelle_shell::{icons::IconImage, recycle_bin, tracker};

use crate::{
    assets::fallback_name,
    gfx::{TileFace, tiles_glyph as glyph},
    strings::text,
};

use super::{
    App, Asset, CLOCK_ID, DESKTOP_ID, GROUP_LABEL_CHARS, Role, START_ID, STATUS_ID,
    WINDOW_TITLE_CHARS, preferences::explorer_id, shorten, window_of,
};

impl App {
    /// Versión de Arturo: vuelve a dibujar el reloj y el estado cuando cambian.
    pub(super) fn tick_tiles(&mut self) -> Result<()> {
        if !(self.config.show_clock || self.config.show_status) {
            return Ok(());
        }
        let key = TilesState::now().key();
        if key == self.tiles_key {
            return Ok(());
        }
        self.tiles_key = key;
        self.assets.remove(CLOCK_ID);
        self.assets.remove(STATUS_ID);
        self.refresh()
    }

    /// `wanted` is the pixel side icons are drawn at: their magnified size.
    pub(super) fn prepare_assets(
        &mut self,
        wanted: u32,
        scale: f32,
        look: crate::appearance::Look,
        edge: DockEdge,
    ) {
        let light = look.light;
        if self.assets_for != Some((scale, look, wanted, edge)) {
            self.assets.clear();
            self.remove_label = None;
            self.placeholder = None;
            self.assets_for = Some((scale, look, wanted, edge));
        }
        if self.remove_label.is_none() {
            self.remove_label = self.gfx.label_brush(text().remove, scale, light, edge).ok();
        }
        if self.placeholder.is_none() {
            self.placeholder = self.gfx.placeholder_brush(wanted, light).ok();
        }
        for entry in &self.entries {
            let Some(id) = entry.id.as_ref() else {
                continue;
            };
            if entry.role == Role::Group {
                if self
                    .assets
                    .get(id)
                    .is_some_and(|asset| asset.drawn_for == entry.members)
                {
                    continue;
                }
                // Every app is asked for, not only the four on the tile: the
                // unfolded group shows them all.
                for member in &entry.members {
                    let _ = self.icons.get(member, "");
                }
                let images: Vec<Option<&IconImage>> = entry
                    .members
                    .iter()
                    .take(4)
                    .map(|member| self.icons.peek(member, "").map(|visual| &visual.icon))
                    .collect();
                let icon = self
                    .gfx
                    .group_brush(
                        wanted,
                        &images,
                        entry.members.len(),
                        crate::scene::Theme::new(look).group_style(),
                    )
                    .inspect_err(|error| eprintln!("muelle: icono del grupo `{id}`: {error:#}"))
                    .ok()
                    .or_else(|| self.placeholder.clone());
                let names: Vec<String> = entry
                    .members
                    .iter()
                    .map(|member| {
                        self.icons
                            .peek(member, "")
                            .map_or_else(|| fallback_name(member), |visual| visual.name.clone())
                    })
                    .collect();
                let label = self
                    .gfx
                    .label_brush(
                        &shorten(&names.join(", "), GROUP_LABEL_CHARS),
                        scale,
                        light,
                        edge,
                    )
                    .inspect_err(|error| eprintln!("muelle: etiqueta del grupo `{id}`: {error:#}"))
                    .ok();
                self.assets.insert(
                    id.clone(),
                    Asset {
                        icon,
                        label,
                        drawn_for: entry.members.clone(),
                    },
                );
                continue;
            }
            // Versión de Arturo: reloj, estado y escritorio se dibujan aquí.
            if id == CLOCK_ID || id == STATUS_ID || id == DESKTOP_ID {
                if self.assets.contains_key(id) {
                    continue;
                }
                let state = TilesState::now();
                let face = match id.as_str() {
                    CLOCK_ID => TileFace::Clock {
                        time: &state.time,
                        date: &state.date,
                    },
                    STATUS_ID => TileFace::Status {
                        network: state.network,
                        volume: glyph::VOLUME,
                        battery: state.battery.as_deref(),
                    },
                    _ => TileFace::Desktop,
                };
                let name = match id.as_str() {
                    CLOCK_ID => state.long.clone(),
                    STATUS_ID => state.status_label(),
                    _ => desktop_label().to_owned(),
                };
                let icon = self
                    .gfx
                    .tile_brush(wanted, &face)
                    .inspect_err(|error| eprintln!("muelle: mosaico `{id}`: {error:#}"))
                    .ok();
                let label = self.gfx.label_brush(&name, scale, light, edge).ok();
                self.assets.insert(
                    id.clone(),
                    Asset {
                        icon,
                        label,
                        drawn_for: Vec::new(),
                    },
                );
                continue;
            }
            let variant = if id == recycle_bin::PARSING_NAME {
                if self.bin_full {
                    recycle_bin::FULL
                } else {
                    recycle_bin::EMPTY
                }
            } else {
                ""
            };
            let visual = if id == START_ID || window_of(id).is_some() {
                None
            } else {
                self.icons.get(id, variant)
            };
            if self.assets.contains_key(id) {
                continue;
            }
            if let Some(hwnd) = window_of(id) {
                let title = shorten(&tracker::title(hwnd), WINDOW_TITLE_CHARS);
                let label = self.gfx.label_brush(&title, scale, light, edge).ok();
                self.assets.insert(
                    id.clone(),
                    Asset {
                        icon: None,
                        label,
                        drawn_for: Vec::new(),
                    },
                );
                continue;
            }
            if id == START_ID {
                let icon = self.gfx.start_brush(wanted).ok();
                let label = self.gfx.label_brush(text().start, scale, light, edge).ok();
                self.assets.insert(
                    id.clone(),
                    Asset {
                        icon,
                        label,
                        drawn_for: Vec::new(),
                    },
                );
                continue;
            }
            // A missing icon should not prevent the rest of the dock from rendering.
            let icon = visual
                .and_then(|visual| {
                    let image = visual.unbadged.as_ref().unwrap_or(&visual.icon);
                    let side = wanted.min(image.width);
                    self.gfx
                        .icon_brush(image, side)
                        .inspect_err(|error| eprintln!("muelle: icono de `{id}`: {error:#}"))
                        .ok()
                })
                .or_else(|| self.placeholder.clone());
            let name = visual.map_or_else(|| fallback_name(id), |visual| visual.name.clone());
            let label = self
                .gfx
                .label_brush(&name, scale, light, edge)
                .inspect_err(|error| eprintln!("muelle: etiqueta de `{id}`: {error:#}"))
                .ok();
            self.assets.insert(
                id.clone(),
                Asset {
                    icon,
                    label,
                    drawn_for: Vec::new(),
                },
            );
        }
        let entries = &self.entries;
        self.assets
            .retain(|id, _| entries.iter().any(|entry| entry.id.as_ref() == Some(id)));
        let windows = &self.windows;
        let explorer = explorer_id();
        // The apps in groups keep their icons: their group's tile and its
        // unfolded view draw them.
        self.icons.retain(|id| {
            id == explorer
                || entries.iter().any(|entry| {
                    entry.id.as_deref() == Some(id) || entry.members.iter().any(|app| app == id)
                })
                || windows.iter().any(|window| window.app_id == id)
        });
    }

    pub(super) fn assets_ready(&mut self) -> Result<()> {
        let loaded = self.icons.collect();
        if loaded.is_empty() {
            return Ok(());
        }
        for id in &loaded {
            self.assets.remove(id);
            self.names.remove(id);
        }
        // A group's tile and label show its apps' icons and names.
        let groups: Vec<String> = self
            .entries
            .iter()
            .filter(|entry| entry.members.iter().any(|app| loaded.contains(app)))
            .filter_map(|entry| entry.id.clone())
            .collect();
        for id in &groups {
            self.assets.remove(id);
        }
        self.stage = None;
        self.refresh()?;
        self.update_menu_bar_app()
    }
}

/// Versión de Arturo: lo que muestran los mosaicos en este momento.
pub(super) struct TilesState {
    pub time: String,
    pub date: String,
    /// Fecha y hora completas, para la etiqueta al pasar el mouse.
    pub long: String,
    pub network: char,
    network_name: &'static str,
    pub battery: Option<String>,
}

impl TilesState {
    pub(super) fn now() -> Self {
        use muelle_shell::{status, system};
        let (time, date) = system::dock_clock();
        let (network, network_name) = match status::network() {
            status::Network::Offline => (glyph::OFFLINE, "Sin conexión"),
            status::Network::Ethernet => (glyph::ETHERNET, "Ethernet"),
            status::Network::Wifi { bars, .. } => (
                crate::gfx::network_glyph::WIFI[usize::from(bars.clamp(1, 4)) - 1],
                "Wi-Fi",
            ),
        };
        let battery = system::battery().map(|battery| {
            if battery.charging {
                format!("{}% \u{26A1}", battery.percent)
            } else {
                format!("{}%", battery.percent)
            }
        });
        Self {
            long: system::clock_text(),
            time,
            date,
            network,
            network_name,
            battery,
        }
    }

    /// Cambia cuando hay que volver a dibujar algún mosaico.
    pub(super) fn key(&self) -> String {
        format!(
            "{}|{}|{}|{:?}",
            self.time, self.date, self.network, self.battery
        )
    }

    fn status_label(&self) -> String {
        match &self.battery {
            Some(battery) => format!("{} · Volumen · Batería {battery}", self.network_name),
            None => format!("{} · Volumen", self.network_name),
        }
    }
}

fn desktop_label() -> &'static str {
    "Mostrar escritorio"
}
