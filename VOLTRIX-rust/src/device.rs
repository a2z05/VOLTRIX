use serde::Serialize;
use std::{fs, path::Path};
use crate::sysfs::{read_text, read_u32};

#[derive(Clone, Debug, Default, Serialize)]
pub struct SupplyInfo { pub name: String, pub supply_type: Option<String>, pub online: Option<bool>, pub status: Option<String> }
#[derive(Clone, Debug, Default, Serialize)]
pub struct DeviceSnapshot {
    pub connected: bool,
    pub charger_type: Option<String>, pub charging: bool, pub capacity_percent: Option<u8>,
    pub voltage_now_uv: Option<u64>, pub current_now_ua: Option<i64>,
    pub supplies: Vec<SupplyInfo>,
    pub vendor_real_type: Option<String>,
    pub quick_charge_type: Option<String>,
}

pub fn snapshot() -> DeviceSnapshot {
    let root = Path::new("/sys/class/power_supply"); let mut out = DeviceSnapshot::default();
    let Ok(entries) = fs::read_dir(root) else { return out };
    out.vendor_real_type = read_text("/sys/class/qcom-battery/real_type");
    out.quick_charge_type = read_text("/sys/class/qcom-battery/quick_charge_type");
    for entry in entries.flatten() {
        let path = entry.path(); let name = entry.file_name().to_string_lossy().to_string();
        let supply_type = read_text(path.join("type"));
        let online = read_u32(path.join("online")).map(|v| v != 0);
        let status = read_text(path.join("status"));
        if let Some(true) = online {
            let t = supply_type.as_deref().unwrap_or("").to_ascii_lowercase();
            if t.contains("usb") || t.contains("mains") || t.contains("wireless")
                || name == "usb" || name.starts_with("usb") || name == "ac"
                || name.starts_with("DC") || name.starts_with("ucsi-source-psy")
                || name.contains("charger") {
                out.connected = true;
                out.charger_type = Some(if t.contains("wireless") { "wireless".into() } else if t.contains("mains") || name == "ac" { "mains".into() } else if t.contains("usb") { "usb".into() } else { "unknown".into() });
            }
        }
        if matches!(status.as_deref(), Some("Charging") | Some("Full")) { out.charging = true; }
        if name == "battery" {
            out.capacity_percent = read_u32(path.join("capacity")).and_then(|v| u8::try_from(v).ok());
            out.voltage_now_uv = read_u32(path.join("voltage_now")).map(u64::from);
            out.current_now_ua = read_text(path.join("current_now")).and_then(|s| s.parse::<i64>().ok());
        }
        out.supplies.push(SupplyInfo { name, supply_type, online, status });
    }
    if !out.connected && out.charging {
        // Fallback for kernels that omit an online node but expose battery status.
        out.connected = true;
    }
    let real = out.vendor_real_type.as_deref().unwrap_or("").to_ascii_lowercase();
    let qc = out.quick_charge_type.as_deref().unwrap_or("").to_ascii_lowercase();
    if out.connected {
        if real.contains("pd") { out.charger_type = Some("pd".into()); }
        else if real.contains("dcp") { out.charger_type = Some("dcp".into()); }
        else if real.contains("sdp") { out.charger_type = Some("sdp".into()); }
        else if qc.contains("samsung") || qc.contains("afc") { out.charger_type = Some("samsung".into()); }
        else if qc.contains("qc") { out.charger_type = Some("qc".into()); }
        else { out.charger_type = Some("unknown".into()); }
    } else { out.charger_type = None; }
    out
}

/// True only for power-supply uevents. Charger status is re-read from sysfs after each event.
pub fn is_power_supply_uevent(data: &[u8]) -> bool {
    data.split(|b| *b == 0).any(|p| p == b"SUBSYSTEM=power_supply")
}
