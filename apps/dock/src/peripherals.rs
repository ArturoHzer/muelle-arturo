//! Versión de Arturo: batería del mouse y del teclado para la bandeja. La lee
//! WirelessBattery (la copia arreglada de Luis), que ya entiende los dos; la
//! barra de Windows está oculta y su ícono ahí no se ve.

use std::{
    io::Read,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use windows::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, WAIT_TIMEOUT, WPARAM},
    System::Threading::WaitForSingleObject,
    UI::WindowsAndMessaging::PostMessageW,
};

// Cada lectura tarda ~1.6 s y casi no usa procesador.
const EVERY: Duration = Duration::from_secs(60);
// Al abrir, un equipo dormido puede faltar en la primera lectura: se insiste.
const AT_START: [Duration; 3] = [Duration::from_secs(8); 3];
const DEADLINE_MS: u32 = 60_000;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Device {
    pub id: String,
    pub name: String,
    pub percent: u8,
    pub charging: bool,
}

pub(crate) struct Monitor {
    devices: Arc<Mutex<Vec<Device>>>,
}

impl Monitor {
    /// Lee en su propio hilo y avisa con `message` a `window` si algo cambió.
    pub(crate) fn new(window: isize, message: u32) -> Self {
        let devices = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&devices);
        thread::spawn(move || {
            for pause in AT_START.into_iter().chain(std::iter::repeat(EVERY)) {
                // Si la lectura falla se conserva lo último que se supo.
                if let Some(found) = read()
                    && let Ok(mut current) = shared.lock()
                    && merge(&mut current, found)
                {
                    drop(current);
                    // SAFETY: Solo se manda un mensaje sin punteros.
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(window as *mut _)),
                            message,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
                thread::sleep(pause);
            }
        });
        Self { devices }
    }

    pub(crate) fn devices(&self) -> Vec<Device> {
        self.devices
            .lock()
            .map(|devices| devices.clone())
            .unwrap_or_default()
    }
}

fn program() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("USERPROFILE")?)
        .join("WirelessBattery-Fix")
        .join("WirelessBattery.exe");
    path.is_file().then_some(path)
}

fn read() -> Option<Vec<Device>> {
    let mut child = Command::new(program()?)
        .arg("--list")
        .creation_flags(0x0800_0000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // SAFETY: `child` es dueño del identificador durante la espera.
    let timed_out =
        unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), DEADLINE_MS) == WAIT_TIMEOUT };
    if timed_out {
        // Solo termina la consulta propia, no el WirelessBattery que ya corre.
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    // shortcut: la salida se lee al final; son unas líneas y caben en la tubería.
    let mut bytes = Vec::new();
    child.stdout.take()?.read_to_end(&mut bytes).ok()?;
    let _ = child.wait();
    Some(parse(&String::from_utf8_lossy(&bytes)))
}

/// Actualiza lo conocido y dice si cambió. Un equipo dormido puede faltar en
/// una lectura: conserva su último dato en vez de desaparecer de la barra.
// shortcut: un equipo retirado sigue ahí hasta reiniciar el dock.
fn merge(known: &mut Vec<Device>, found: Vec<Device>) -> bool {
    let mut changed = false;
    for mut device in found {
        // Por identificador: el mismo equipo a veces llega con el nombre a medias.
        match known.iter_mut().find(|old| old.id == device.id) {
            Some(old) if names_kind(&old.name) && !names_kind(&device.name) => {
                device.name.clone_from(&old.name);
                changed |= *old != device;
                *old = device;
            }
            Some(old) if *old == device => {}
            Some(old) => {
                *old = device;
                changed = true;
            }
            None => {
                known.push(device);
                changed = true;
            }
        }
    }
    changed
}

fn names_kind(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("mouse") || name.contains("keyboard")
}

/// Líneas como `Nombre  [transporte]  68%   (id)`; tras el `%` puede venir el
/// estado: `99%, charging   (id)`.
fn parse(output: &str) -> Vec<Device> {
    output
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once("  [")?;
            let (_, after) = rest.split_once(']')?;
            let (percent, rest) = after.trim_start().split_once('%')?;
            let percent = percent.parse::<u8>().ok().filter(|&p| p <= 100)?;
            let (state, id) = rest.rsplit_once('(')?;
            let id = id.split_once(')')?.0;
            // Ninguna pila de estas pasa de 5 V: es una respuesta mal leída.
            if millivolts(state).is_some_and(|mv| mv > 5_000) {
                return None;
            }
            // Sin el número de unidad, Logitech es una lectura a medias del mismo
            // equipo (nombre y batería falsos).
            // shortcut: un Logitech que nunca dé su unidad no se mostraría.
            if id.starts_with("logi:") && !id.starts_with("logi:unit:") {
                return None;
            }
            Some(Device {
                id: id.to_owned(),
                name: name.trim().to_owned(),
                percent,
                charging: state.contains("charging"),
            })
        })
        .collect()
}

fn millivolts(state: &str) -> Option<u32> {
    let (before, _) = state.split_once(" mV")?;
    before.split_whitespace().last()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{Device, merge, parse};

    fn device(id: &str, name: &str, percent: u8) -> Device {
        Device {
            id: id.to_owned(),
            name: name.to_owned(),
            percent,
            charging: false,
        }
    }

    #[test]
    fn a_charging_keyboard_replaces_its_old_reading() {
        let mut known = vec![device("aula:3554:FA09", "AULA wireless keyboard", 5)];
        let found = parse(
            "AULA wireless keyboard  [2.4 GHz receiver]  99%, charging   (aula:3554:FA09)\r\n",
        );
        assert!(merge(&mut known, found));
        assert_eq!((known[0].percent, known[0].charging), (99, true));
        // Al quitar el cable cambia aunque el número sea el mismo.
        let found = parse("AULA wireless keyboard  [2.4 GHz receiver]  99%   (aula:3554:FA09)");
        assert!(merge(&mut known, found));
        assert!(!known[0].charging);
    }

    #[test]
    fn notes_after_the_level_do_not_confuse_the_reading() {
        let asleep = parse("AULA wireless keyboard  [2.4 GHz receiver]  68% (last known)   (k)");
        assert_eq!(asleep, [device("k", "AULA wireless keyboard", 68)]);
        let line =
            |mv| format!("Logitech G305  [Logitech receiver]  100%, {mv} mV   (logi:unit:1)");
        assert!(parse(&line(23090)).is_empty());
        assert_eq!(parse(&line(4100)).len(), 1);
    }

    #[test]
    fn a_missing_device_keeps_its_last_reading() {
        let keyboard = |percent| device("k", "keyboard", percent);
        let mouse = device("m", "mouse", 90);
        let mut known = vec![keyboard(68)];
        assert!(merge(&mut known, vec![mouse.clone()]));
        assert!(merge(&mut known, vec![keyboard(67)]));
        assert!(!merge(&mut known, vec![keyboard(67)]));
        assert_eq!(known, [keyboard(67), mouse]);
    }

    #[test]
    fn a_half_read_name_does_not_add_a_second_device() {
        let mut known = vec![device("logi:unit:1", "G305 Mouse", 90)];
        assert!(!merge(
            &mut known,
            vec![device("logi:unit:1", "Logitech B", 90)]
        ));
        assert_eq!(known, [device("logi:unit:1", "G305 Mouse", 90)]);
        assert!(
            parse("Logitech wireless device  [Logitech receiver]  71%   (logi:C53F:1)").is_empty()
        );
    }

    #[test]
    fn reads_each_device_and_skips_other_lines() {
        let output = "AULA wireless keyboard  [2.4 GHz receiver]  68%   (aula:3554:FA09)\r\n\
                      Logitech G305  [Logitech receiver]  90%   (logi:unit:1)\r\n\
                      Apagado  [Bluetooth]  --   (x)\r\n\
                      No devices found\r\n";
        assert_eq!(
            parse(output),
            [
                device("aula:3554:FA09", "AULA wireless keyboard", 68),
                device("logi:unit:1", "Logitech G305", 90)
            ]
        );
    }
}
