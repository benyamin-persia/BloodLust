//! The sign in the tray: the window comes back with a press on it, and its menu has what one wants
//! without a window.

use std::cell::Cell;

use bloodlust_host::system::APP_ID;
use bloodlust_link::protocol::Pulse;
use rune::{Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::keys::Command;
use crate::window;

const SMALL: &[u8] = include_bytes!("../../../assets/icon/tray.png");
const LARGE: &[u8] = include_bytes!("../../../assets/icon/tray-2x.png");

/// What the menu has, in its order. `None` is a line between two groups.
const MENU: [Option<(&str, &str, Command)>; 8] = [
    Some(("familiar", "Small window", Command::Familiar)),
    Some(("add", "Add links", Command::Add)),
    None,
    Some(("pause", "Pause all", Command::PauseAll)),
    Some(("resume", "Resume all", Command::ResumeAll)),
    Some(("limit", "Speed limit on or off", Command::Limit)),
    None,
    Some(("quit", "Quit", Command::Quit)),
];
const SHOW: &str = "show";

pub(crate) struct Sign {
    tray: Tray,
    /// What runs and what waits, as it was last told.
    told: Cell<Option<[u32; 2]>>,
}

impl Sign {
    /// `None` where the desktop has no tray.
    pub(crate) fn hang() -> Option<Self> {
        let icon = TrayIcon::from_png(SMALL)
            .ok()?
            .with_representation(TrayIcon::from_png(LARGE).ok()?)
            .template(true);
        let spec = TraySpec::new(APP_ID, "BloodLust", icon)
            .icon_name(format!("{APP_ID}-symbolic"))
            .menu(menu());
        let tray = Tray::new(spec, |event| match event {
            TrayEvent::Activate { .. } => window::show(),
            TrayEvent::Menu(id) => chosen(&id),
            _ => {}
        });
        Some(Self {
            tray: tray.ok()?,
            told: Cell::new(None),
        })
    }

    /// Whether a person can find it. Some desktops take the sign and show it nowhere.
    pub(crate) fn is_seen(&self) -> bool {
        self.tray.host_shown() == Some(true)
    }

    /// Writes what runs beside the sign. The speed would keep the desktop busy.
    pub(crate) fn tell(&self, pulse: &Pulse) {
        let now = [pulse.running, pulse.waiting];
        if self.told.replace(Some(now)) != Some(now) {
            self.tray.set_tooltip(words(now));
        }
    }
}

fn words([running, waiting]: [u32; 2]) -> String {
    match (running, waiting) {
        (0, 0) => "BloodLust".to_owned(),
        (running, 0) => format!("BloodLust: {running} running"),
        (running, waiting) => format!("BloodLust: {running} running, {waiting} waiting"),
    }
}

fn menu() -> Vec<TrayItem> {
    let line = |id: &str, label: &str| TrayItem::Action {
        id: id.to_owned(),
        label: label.to_owned(),
        enabled: true,
    };
    let lines = MENU.iter().map(|own| match own {
        Some((id, label, _)) => line(id, label),
        None => TrayItem::Separator,
    });
    [line(SHOW, "Open BloodLust")]
        .into_iter()
        .chain(lines)
        .collect()
}

/// Runs on a thread of the tray.
fn chosen(id: &str) {
    if id == SHOW {
        return window::show();
    }
    let own = MENU.iter().flatten().find(|own| own.0 == id);
    if let Some((_, _, command)) = own {
        if *command == Command::Add {
            window::show();
        }
        window::update(|state, tx| state.run(*command, tx));
    }
}
