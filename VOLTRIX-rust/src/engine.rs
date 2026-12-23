use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

use crate::{
    config::{Config, CurrentUnit, Profile},
    device::DeviceSnapshot,
    sysfs,
    DATA_DIR,
};

const OVERRIDE_STATE: &str = "/data/adb/voltrix/charge-limit-override.json";

#[derive(Debug, Default)]
pub struct ApplyReport {
    pub writes: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ChargeLimitOverride {
    path: String,
    previous_value: String,
    disabled_value: String,
}

pub fn apply_profile(cfg: &Config, profile: Profile, charger_type: Option<&str>) -> Result<ApplyReport> {
    let values = cfg.values(profile);
    let mut report = ApplyReport::default();
    let mut operations: Vec<(&str, String, String)> = Vec::new();

    if let Some(level) = values.level_value.as_deref().filter(|v| !v.trim().is_empty()) {
        if cfg.hardware.charge_level_path.is_empty() {
            report.warnings.push("profile has a level value but no charge_level_path is configured".into());
        } else {
            // The original shell module calibrated this driver's direction by
            // sampling current at levels 0 and 16. Never repeat those active
            // writes automatically; reuse only a previously recorded result.
            let calibration = fs::read_to_string(Path::new(DATA_DIR).join("level_calibration"))
                .unwrap_or_default();
            let intent = level.parse::<u8>().ok();
            let resolved = match (calibration.trim(), intent) {
                ("sixteen_is_fast", Some(v)) if v <= 16 => Some(v.to_string()),
                ("zero_is_fast", Some(v)) if v <= 16 => Some((16 - v).to_string()),
                _ => None,
            };
            if let Some(value) = resolved {
                if Path::new(&cfg.hardware.charge_level_path).exists() {
                    operations.push((&cfg.hardware.charge_level_path, value, "charge_level".into()));
                } else {
                    report.warnings.push("charge-level node is absent; skipped".into());
                }
            } else {
                report.warnings.push("charge-level direction is not calibrated; skipped level write to avoid reversing fast/slow".into());
            }
        }
    }

    if let Some(ma) = values.current_ma.filter(|v| *v > 0) {
        // Match the original VOLTRIX policy: leave AFC/Samsung and unknown
        // negotiation alone; only request current for identified PD/DCP/SDP/QC.
        let charger_type = charger_type.unwrap_or("unknown");
        if matches!(charger_type, "unknown" | "samsung" | "wireless" | "mains") {
            report.warnings.push(format!("current override skipped for {charger_type} charger; native negotiation left untouched"));
        } else if cfg.hardware.input_current_path.is_empty() || cfg.hardware.max_current_ma == 0 {
            report.warnings.push("current override skipped: no validated current path/max_current_ma configured".into());
        } else if ma > cfg.hardware.max_current_ma {
            report.warnings.push(format!(
                "current override {ma}mA exceeds configured ceiling {}mA; skipped",
                cfg.hardware.max_current_ma
            ));
        } else {
            let raw = match cfg.hardware.current_unit {
                CurrentUnit::Milliamp => ma.to_string(),
                CurrentUnit::Microamp => ma.saturating_mul(1000).to_string(),
            };
            if Path::new(&cfg.hardware.input_current_path).exists() {
                operations.push((&cfg.hardware.input_current_path, raw, "input_current".into()));
            } else {
                report.warnings.push("constant_charge_current node is absent; current override skipped".into());
            }
        }
    }

    // Validate every node and capture previous values before the first write.
    let mut previous: Vec<(String, String)> = Vec::new();
    for (path, _, _) in &operations {
        let validated = sysfs::validate_sysfs_path(path).with_context(|| format!("validate {path}"))?;
        let old = sysfs::read_text(&validated)
            .with_context(|| format!("read old value from {}", validated.display()))?;
        previous.push((validated.to_string_lossy().into_owned(), old));
    }

    for (index, (path, value, label)) in operations.iter().enumerate() {
        match sysfs::write_verified(path, value) {
            Ok(actual) => report.writes.push(format!("{label}={actual}")),
            Err(error) => {
                for (rollback_path, old_value) in previous[..index].iter().rev() {
                    let _ = sysfs::write_verified(rollback_path, old_value);
                }
                return Err(error).with_context(|| {
                    format!("apply profile {profile:?}; previous writes rolled back where possible")
                });
            }
        }
    }

    if report.writes.is_empty() && report.warnings.is_empty() {
        report.warnings.push("no hardware mapping configured; no charging-control sysfs writes were made".into());
    }
    Ok(report)
}

fn load_override() -> Result<Option<ChargeLimitOverride>> {
    let path = Path::new(OVERRIDE_STATE);
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path).context("read charge-limit override state")?;
    let state = serde_json::from_str(&raw).context("parse charge-limit override state")?;
    Ok(Some(state))
}

fn save_override(state: &ChargeLimitOverride) -> Result<()> {
    fs::create_dir_all(DATA_DIR).context("create VOLTRIX data directory")?;
    let path = Path::new(OVERRIDE_STATE);
    let tmp = Path::new(DATA_DIR).join("charge-limit-override.json.tmp");
    fs::write(&tmp, serde_json::to_vec(state)?).context("write charge-limit override state")?;
    fs::rename(&tmp, path).context("commit charge-limit override state")?;
    Ok(())
}

fn remove_override() -> Result<()> {
    let path = Path::new(OVERRIDE_STATE);
    if path.exists() {
        fs::remove_file(path).context("remove charge-limit override state")?;
    }
    Ok(())
}

/// Restore only a value that VOLTRIX previously changed and that has not been
/// changed again by the driver/ROM since then.
pub fn release_charge_limit_override() -> Result<Option<String>> {
    let Some(state) = load_override()? else {
        return Ok(None);
    };
    let current = sysfs::read_text(&state.path)
        .with_context(|| format!("read current state for {}", state.path))
        .context("cannot safely restore charge-limit override without reading the current node")?;
    let message = if current == state.disabled_value {
        let restored = sysfs::write_verified(&state.path, &state.previous_value)
            .with_context(|| format!("restore previous charging state at {}", state.path))?;
        format!("restored previous charging state: {restored}")
    } else {
        "charging control changed outside VOLTRIX; left it untouched".to_string()
    };
    remove_override()?;
    Ok(Some(message))
}

pub fn enforce_charge_limit(cfg: &Config, snapshot: &DeviceSnapshot) -> Result<Option<String>> {
    if !snapshot.connected {
        return release_charge_limit_override();
    }
    let Some(limit) = cfg.effective_limit() else {
        return release_charge_limit_override();
    };
    let Some(capacity) = snapshot.capacity_percent else {
        return Ok(None);
    };

    let path = cfg.hardware.charging_enabled_path.trim();
    if path.is_empty() {
        if load_override()?.is_some() {
            return release_charge_limit_override();
        }
        return Ok(Some("charge cap configured but charging_enabled_path is not mapped; no write performed".into()));
    }

    // If the device map changed while an override was active, restore the old
    // node first, then consider the new mapping.
    if let Some(state) = load_override()? {
        if state.path != path || state.disabled_value != cfg.hardware.charging_disabled_value {
            let _ = release_charge_limit_override()?;
        } else {
            let current = sysfs::read_text(path).context("read charging control state")?;
            if current == state.disabled_value {
                if capacity <= limit.saturating_sub(cfg.charge_limit_hysteresis) {
                    return release_charge_limit_override();
                }
                return Ok(None);
            }
            // The ROM/driver changed the node after VOLTRIX's override. Do not
            // fight it; discard our stale ownership record.
            remove_override()?;
        }
    }

    if capacity <= limit.saturating_sub(cfg.charge_limit_hysteresis) {
        return Ok(None);
    }
    if capacity < limit {
        return Ok(None);
    }

    let current = sysfs::read_text(path).context("read charging control state before limit")?;
    if current != cfg.hardware.charging_enabled_value {
        return Ok(Some(format!(
            "charge cap reached, but charging node is not in the configured enabled state ({current:?}); left untouched"
        )));
    }

    let state = ChargeLimitOverride {
        path: path.to_string(),
        previous_value: current,
        disabled_value: cfg.hardware.charging_disabled_value.clone(),
    };
    save_override(&state)?;
    match sysfs::write_verified(path, &state.disabled_value) {
        Ok(actual) => Ok(Some(format!("charge cap: charging disabled at {capacity}% (limit {limit}%, node={actual})"))),
        Err(error) => {
            let _ = remove_override();
            Err(error).context("apply charge limit")
        }
    }
}
