use anyhow::{bail, Context, Result};
use std::{fs, fs::OpenOptions, io::Write, path::{Path, PathBuf}};

const POWER_SUPPLY_ROOT: &str = "/sys/class/power_supply";
const QCOM_ROOT: &str = "/sys/class/qcom-battery";

pub fn validate_sysfs_path(raw: &str) -> Result<PathBuf> {
    let p = Path::new(raw);
    if !p.is_absolute() { bail!("sysfs path must be absolute"); }
    // Resolve symlinks before checking the allowlist. Checking only the class
    // path would allow a crafted symlink to escape into an unrelated file.
    let normalized = p.canonicalize().with_context(|| format!("resolve sysfs path {raw}"))?;
    let canonical = normalized.to_string_lossy();
    let under_sys_devices = normalized.starts_with("/sys/devices");
    let is_power_supply = under_sys_devices && canonical.contains("/power_supply/");
    let node_name = normalized.file_name().and_then(|name| name.to_str()).unwrap_or("");
    let is_supported_power_supply = is_power_supply
        && matches!(node_name, "constant_charge_current" | "charge_control_limit");
    // qcom-battery is not under power_supply on several Xiaomi kernels.
    // Permit only its input_suspend control, never thermal/vendor throttle nodes.
    let is_qcom_suspend = under_sys_devices && canonical.ends_with("/qcom-battery/input_suspend");
    if !is_supported_power_supply && !is_qcom_suspend {
        bail!("refusing write outside approved charging sysfs nodes: {raw}");
    }
    let lower = canonical.to_ascii_lowercase();
    if ["thermal", "cooling_device", "batt_temp", "battery_temp", "temperature", "/temp", "_temp_"]
        .iter().any(|needle| lower.contains(needle)) {
        bail!("refusing to write a thermal/temperature-related sysfs node: {raw}");
    }
    if !normalized.exists() { bail!("sysfs node does not exist: {raw}"); }
    Ok(normalized)
}

pub fn read_text(path: impl AsRef<Path>) -> Option<String> { fs::read_to_string(path).ok().map(|s| s.trim().to_string()) }
pub fn read_u32(path: impl AsRef<Path>) -> Option<u32> { read_text(path)?.parse().ok() }

/// Write only to an explicitly configured sysfs node; capture, verify and restore prior state on failure.
pub fn write_verified(raw_path: &str, value: &str) -> Result<String> {
    let path = validate_sysfs_path(raw_path).with_context(|| format!("validate {raw_path}"))?;
    // Never mutate a control node unless its previous value can be captured first.
    let previous = fs::read_to_string(&path)
        .with_context(|| format!("read previous value from {}", path.display()))?
        .trim()
        .to_string();

    let write_result = (|| -> Result<()> {
        let mut file = OpenOptions::new().write(true).open(&path)
            .with_context(|| format!("open {} for writing", path.display()))?;
        file.write_all(value.as_bytes())
            .with_context(|| format!("write {}", path.display()))?;
        drop(file);
        Ok(())
    })();

    if let Err(error) = write_result {
        let rollback = restore_value(&path, &previous);
        return Err(error).context(if rollback.is_ok() {
            format!("write failed; previous value restored for {}", path.display())
        } else {
            format!("write failed; rollback also failed for {}", path.display())
        });
    }

    let actual = match fs::read_to_string(&path) {
        Ok(contents) => contents.trim().to_string(),
        Err(error) => {
            let rollback = restore_value(&path, &previous);
            return Err(error).context(if rollback.is_ok() {
                format!("readback failed; previous value restored for {}", path.display())
            } else {
                format!("readback failed; rollback also failed for {}", path.display())
            });
        }
    };
    if actual != value.trim() {
        let rollback = restore_value(&path, &previous);
        bail!("sysfs readback mismatch for {}: requested {:?}, got {:?}; rollback {}",
            path.display(), value, actual, if rollback.is_ok() { "succeeded" } else { "failed" });
    }
    Ok(actual)
}

fn restore_value(path: &Path, value: &str) -> Result<()> {
    let mut file = OpenOptions::new().write(true).open(path)
        .with_context(|| format!("open {} for rollback", path.display()))?;
    file.write_all(value.as_bytes())
        .with_context(|| format!("restore previous value to {}", path.display()))?;
    drop(file);
    let actual = fs::read_to_string(path)
        .with_context(|| format!("verify rollback for {}", path.display()))?;
    anyhow::ensure!(actual.trim() == value.trim(), "rollback verification failed for {}", path.display());
    Ok(())
}
