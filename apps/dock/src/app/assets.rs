//! DPI/theme-aware icon and label cache; bounded shell asset delivery.

use anyhow::Result;
use muelle_core::frame::DockEdge;
use muelle_shell::{icons::IconImage, recycle_bin, tracker};

use crate::{
    assets::fallback_name,
    gfx::tiles::{TileFace, glyph},
    strings::text,
};

use super::{
    App, Asset, CLOCK_ID, DESKTOP_ID, GROUP_LABEL_CHARS, PERIPHERAL_ID_PREFIX, Role, START_ID,
    STATUS_BATTERY_ID, STATUS_BLUETOOTH_ID, STATUS_ID, STATUS_NET_ID, STATUS_TRAY_ID,
    STATUS_VOLUME_ID, USAGE_ID_PREFIX, WINDOW_TITLE_CHARS, preferences::explorer_id, shorten,
    window_of,
};

impl App {
    /// Versión de Arturo: vuelve a dibujar el reloj y el estado cuando cambian.
    pub(super) fn tick_tiles(&mut self) -> Result<()> {
        self.check_companion()?;
        // Cada 30 s: qué IA están abiertas (el uso se consulta cada 5 min).
        self.usage_ticks = self.usage_ticks.wrapping_add(1);
        if self.usage_ticks.is_multiple_of(6) {
            self.tick_usage(false);
        }
        if !(self.config.show_clock || self.config.show_status) {
            return Ok(());
        }
        let bluetooth = self
            .bluetooth
            .as_ref()
            .is_some_and(crate::bluetooth::Monitor::is_on);
        let key = format!("{}|{bluetooth}", TilesState::now().key());
        if key == self.tiles_key {
            return Ok(());
        }
        self.tiles_key = key;
        self.assets.remove(CLOCK_ID);
        self.assets.remove(STATUS_ID);
        self.assets.remove(STATUS_NET_ID);
        self.assets.remove(STATUS_VOLUME_ID);
        self.assets.remove(STATUS_BLUETOOTH_ID);
        self.assets.remove(STATUS_BATTERY_ID);
        self.refresh()
    }

    /// Versión de Arturo: la barra tipo Windows solo existe abajo.
    pub(super) fn taskbar_mode(&self) -> bool {
        self.config.taskbar_layout
            && self.config.dock_position == muelle_config::DockPosition::Bottom
    }

    /// Versión de Arturo: qué IA están abiertas y su uso. `force` vuelve a
    /// consultar aunque no hayan pasado los 5 minutos de siempre.
    pub(super) fn tick_usage(&mut self, force: bool) {
        if !self.taskbar_mode() {
            if !self.usage_visible.is_empty() {
                self.usage_visible.clear();
                let _ = self.refresh();
            }
            return;
        }
        let Some(usage) = &mut self.usage else {
            return;
        };
        let active = crate::usage::active_providers();
        if active.any() {
            usage.refresh(force);
        } else {
            usage.mark_inactive();
        }
        let snapshot = usage.snapshot();
        let visible = snapshot.visible_providers(active);
        let claude = crate::usage::Provider::Claude;
        let expired = snapshot.get(claude).windows.is_empty()
            && self.stage.as_ref().is_some_and(|stage| {
                self.usage_visible
                    .iter()
                    .position(|p| *p == claude)
                    .and_then(|index| stage.key.tiles.1.get(index))
                    .is_some_and(|values| !values.is_empty())
            });
        let list: Vec<crate::usage::Provider> = crate::usage::Provider::ALL
            .into_iter()
            .filter(|provider| visible.has(*provider))
            .collect();
        if expired || list != self.usage_visible {
            self.usage_visible = list;
            self.forget_usage_assets();
            let _ = self.refresh();
        }
    }

    /// Versión de Arturo: llegó uso nuevo de las IA.
    pub(super) fn usage_ready(&mut self) -> Result<()> {
        self.forget_usage_assets();
        self.usage_visible.clear();
        self.tick_usage(false);
        self.refresh()
    }

    /// Versión de Arturo: se prendió o apagó el Bluetooth.
    pub(super) fn bluetooth_changed(&mut self) -> Result<()> {
        self.tiles_key.clear();
        self.tick_tiles()
    }

    /// Versión de Arturo: llegó una lectura nueva de las baterías.
    pub(super) fn peripherals_ready(&mut self) -> Result<()> {
        self.assets
            .retain(|id, _| !id.starts_with(PERIPHERAL_ID_PREFIX));
        self.refresh()
    }

    fn forget_usage_assets(&mut self) {
        self.assets.retain(|id, _| !id.starts_with(USAGE_ID_PREFIX));
    }

    /// `wanted` is the pixel side icons are drawn at: their magnified size.
    pub(super) fn prepare_assets(
        &mut self,
        wanted: u32,
        rest: u32,
        scale: f32,
        look: crate::appearance::Look,
        edge: DockEdge,
    ) {
        let light = look.light;
        let taskbar = self.taskbar_mode();
        // Renderizar desde el original al tamaño final, sin reducir la textura del zoom.
        let compact_side = crate::scene::compact_side(rest as f32).round().max(1.0) as u32;
        if self.assets_for != Some((scale, look, wanted, rest, edge, taskbar)) {
            self.assets.clear();
            self.remove_label = None;
            self.placeholder = None;
            self.assets_for = Some((scale, look, wanted, rest, edge, taskbar));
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
                        compact: None,
                        icon,
                        label,
                        drawn_for: entry.members.clone(),
                    },
                );
                continue;
            }
            // Versión de Arturo: uso de una IA.
            if let Some(index) = id
                .strip_prefix(USAGE_ID_PREFIX)
                .and_then(|index| index.parse::<usize>().ok())
            {
                if self.assets.contains_key(id) {
                    continue;
                }
                let Some(provider) = crate::usage::Provider::ALL.get(index).copied() else {
                    continue;
                };
                let snapshot = self
                    .usage
                    .as_ref()
                    .map(crate::usage::Monitor::snapshot)
                    .unwrap_or_default();
                let usage = snapshot.get(provider);
                let percent = usage.main_window().map(|window| window.used_percent);
                let face = TileFace::Usage {
                    percent,
                    logo: crate::usage::logo(provider),
                };
                let mut name = provider.name().to_owned();
                for window in &usage.windows {
                    name.push_str(&format!(" · {} {}%", window.title(), window.used_percent));
                }
                if usage.windows.is_empty() {
                    name.push_str(" · sin datos todavía");
                }
                // Los lados no se agrandan: se dibujan a su tamaño real.
                let width = (rest as f32 * tile_aspect(id, taskbar)).round() as u32;
                let icon = self
                    .gfx
                    .tile_brush(width, rest, &face)
                    .inspect_err(|error| eprintln!("muelle: mosaico `{id}`: {error:#}"))
                    .ok();
                let label = self.gfx.label_brush(&name, scale, light, edge).ok();
                self.assets.insert(
                    id.clone(),
                    Asset {
                        compact: None,
                        icon,
                        label,
                        drawn_for: Vec::new(),
                    },
                );
                continue;
            }
            // Versión de Arturo: reloj, estado y escritorio se dibujan aquí.
            if id == CLOCK_ID || id.starts_with(STATUS_ID) || id == DESKTOP_ID {
                if self.assets.contains_key(id) {
                    continue;
                }
                let state = TilesState::now();
                let (time, date) = if taskbar {
                    muelle_shell::system::taskbar_clock()
                } else {
                    (state.time.clone(), state.date.clone())
                };
                let peripheral = id
                    .strip_prefix(PERIPHERAL_ID_PREFIX)
                    .and_then(|index| index.parse::<usize>().ok())
                    .and_then(|index| self.peripherals.as_ref()?.devices().into_iter().nth(index));
                let laptop = muelle_shell::system::battery();
                let (percent, charging) = laptop
                    .as_ref()
                    .map_or((0, false), |b| (b.percent, b.charging));
                let face = match id.as_str() {
                    STATUS_BATTERY_ID => TileFace::Peripheral {
                        symbol: glyph::battery(percent, charging),
                        percent,
                        // Su símbolo ya trae el rayo.
                        charging: false,
                    },
                    _ if peripheral.is_some() => {
                        let device = peripheral.as_ref();
                        TileFace::Peripheral {
                            symbol: device.map_or(glyph::BATTERY, |d| peripheral_glyph(&d.name)),
                            percent: device.map_or(0, |d| d.percent),
                            charging: device.is_some_and(|d| d.charging),
                        }
                    }
                    STATUS_TRAY_ID => TileFace::Glyph(glyph::CHEVRON_UP),
                    CLOCK_ID => TileFace::Clock {
                        time: &time,
                        date: &date,
                        right: taskbar,
                    },
                    STATUS_ID => TileFace::Status {
                        network: state.network,
                        volume: glyph::VOLUME,
                        bluetooth: self
                            .bluetooth
                            .as_ref()
                            .is_some_and(crate::bluetooth::Monitor::is_on),
                        battery: state.battery.as_deref(),
                    },
                    STATUS_NET_ID => TileFace::Glyph(state.network),
                    STATUS_VOLUME_ID => TileFace::Glyph(glyph::VOLUME),
                    STATUS_BLUETOOTH_ID => TileFace::Glyph(glyph::BLUETOOTH),
                    _ => TileFace::Desktop,
                };
                let name = match id.as_str() {
                    STATUS_BATTERY_ID if charging => format!("Batería · {percent}% · cargando"),
                    STATUS_BATTERY_ID => format!("Batería · {percent}%"),
                    _ if peripheral.is_some() => peripheral
                        .map(|d| {
                            let state = if d.charging { " · cargando" } else { "" };
                            format!("{} · {}%{state}", d.name, d.percent)
                        })
                        .unwrap_or_default(),
                    STATUS_TRAY_ID => "Iconos ocultos".to_owned(),
                    CLOCK_ID => state.long.clone(),
                    STATUS_ID | STATUS_NET_ID | STATUS_VOLUME_ID | STATUS_BLUETOOTH_ID => {
                        state.status_label()
                    }
                    _ => desktop_label().to_owned(),
                };
                let side = if taskbar { rest } else { wanted };
                let width = (side as f32 * tile_aspect(id, taskbar)).round() as u32;
                let icon = self
                    .gfx
                    .tile_brush(width, side, &face)
                    .inspect_err(|error| eprintln!("muelle: mosaico `{id}`: {error:#}"))
                    .ok();
                let label = self.gfx.label_brush(&name, scale, light, edge).ok();
                self.assets.insert(
                    id.clone(),
                    Asset {
                        compact: None,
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
                        compact: None,
                        icon: None,
                        label,
                        drawn_for: Vec::new(),
                    },
                );
                continue;
            }
            if id == START_ID {
                let icon = self.gfx.start_brush(wanted, taskbar).ok();
                let label = self.gfx.label_brush(text().start, scale, light, edge).ok();
                self.assets.insert(
                    id.clone(),
                    Asset {
                        compact: taskbar
                            .then(|| self.gfx.start_brush(compact_side, true).ok())
                            .flatten(),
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
                    compact: if taskbar {
                        visual.and_then(|v| {
                            let original = v.unbadged.as_ref().unwrap_or(&v.icon);
                            self.gfx.icon_brush(original, compact_side).ok()
                        })
                    } else {
                        None
                    },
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

/// El dibujo según el nombre que reporta WirelessBattery.
fn peripheral_glyph(name: &str) -> char {
    let name = name.to_ascii_lowercase();
    if name.contains("mouse") {
        glyph::MOUSE
    } else if name.contains("keyboard") {
        glyph::KEYBOARD
    } else {
        glyph::BATTERY
    }
}

fn desktop_label() -> &'static str {
    "Mostrar escritorio"
}

/// Versión de Arturo: ancho de un elemento, en veces su alto. Solo la barra
/// tipo Windows usa mosaicos que no son cuadrados.
pub(super) fn tile_aspect(id: &str, taskbar: bool) -> f32 {
    if !taskbar {
        1.0
    } else if id.starts_with(USAGE_ID_PREFIX) {
        1.6
    } else if id == CLOCK_ID {
        2.2
    } else if id.starts_with(PERIPHERAL_ID_PREFIX) || id == STATUS_BATTERY_ID {
        1.6
    } else if id.starts_with(STATUS_ID) || id == DESKTOP_ID {
        0.83
    } else {
        1.0
    }
}
