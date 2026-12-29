//! Auto-update description shared by the CLI/TUI and the Windows GUI.

pub use kuro_update::{InstallKind, Update};

pub const APP: kuro_update::App = kuro_update::App {
    name: "akko-deck",
    repo: "sh1neiNouzen86/akko-deck",
    version: env!("CARGO_PKG_VERSION"),
    public_key: include_str!("../../../packaging/update.pub"),
    msi_dir: "AkkoDeck\\bin",
    files: if cfg!(windows) {
        &["akko-deck.exe", "akko-deck-win.exe"]
    } else {
        &["akko-deck"]
    },
    gui: "akko-deck-win.exe",
};
