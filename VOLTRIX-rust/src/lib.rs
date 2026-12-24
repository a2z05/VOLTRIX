pub mod cli;
pub mod config;
pub mod daemon;
pub mod device;
pub mod engine;
pub mod sysfs;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DATA_DIR: &str = "/data/adb/voltrix";
pub const DEFAULT_MODULE_DIR: &str = "/data/adb/modules/voltrix";
pub const POPUP_PACKAGE: &str = "com.vnerxy.voltrix.popup";
pub const POPUP_ACTION: &str = "com.vnerxy.voltrix.popup.CHARGE_EVENT";
