use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Fast,
    #[default]
    Normal,
    Slow,
}

impl Profile {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "fast" | "performance" | "turbo" | "67w" => Some(Self::Fast),
            "normal" | "balanced" | "default" => Some(Self::Normal),
            "slow" | "battery_saver" | "battery-saver" => Some(Self::Slow),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self { Self::Fast => "fast", Self::Normal => "normal", Self::Slow => "slow" }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileValues {
    /// Driver-defined raw value. This is deliberately not guessed by VOLTRIX.
    pub level_value: Option<String>,
    /// Requested current in mA; used only when a validated current path is configured.
    pub current_ma: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct HardwareMap {
    /// Exact sysfs node supplied by a device profile. Empty means do not write.
    pub charge_level_path: String,
    /// Exact sysfs node supplied by a device profile. Empty means do not write.
    pub input_current_path: String,
    /// Exact sysfs node supplied by a device profile. Empty means do not write.
    pub charging_enabled_path: String,
    pub charging_enabled_value: String,
    pub charging_disabled_value: String,
    /// Some drivers expect microamps instead of milliamps.
    pub current_unit: CurrentUnit,
    /// Hard ceiling for current overrides. Zero disables current writes.
    pub max_current_ma: u32,
}
impl Default for HardwareMap {
    fn default() -> Self { Self {
        charge_level_path: "/sys/class/power_supply/battery/charge_control_limit".into(),
        // Exact nodes found in the supplied original VOLTRIX source.
        input_current_path: "/sys/class/power_supply/battery/constant_charge_current".into(),
        charging_enabled_path: "/sys/class/qcom-battery/input_suspend".into(),
        // input_suspend=0 allows charging; 1 suspends input.
        charging_enabled_value: "0".into(), charging_disabled_value: "1".into(),
        current_unit: CurrentUnit::Microamp, max_current_ma: 13400,
    }}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurrentUnit {
    #[default]
    Milliamp,
    Microamp,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct NightConfig {
    pub enabled: bool,
    pub target_percent: u8,
    /// Local time in 24-hour HH:MM form. Charging resumes at this time.
    pub finish_by: String,
}
impl Default for NightConfig {
    fn default() -> Self { Self { enabled: false, target_percent: 80, finish_by: "07:00".into() } }
}

fn legacy_config_version() -> u32 { 0 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Missing means an older on-disk config that needs a one-time migration.
    #[serde(default = "legacy_config_version")]
    pub config_version: u32,
    pub profile: Profile,
    pub fast: ProfileValues,
    pub normal: ProfileValues,
    pub slow: ProfileValues,
    pub slow_duration_hours: u8,
    pub slow_until_epoch: Option<i64>,
    pub slow_restore_profile: Profile,
    /// 0 disables the generic charge cap. Values 50..=99 are accepted.
    pub charge_limit_percent: u8,
    pub charge_limit_hysteresis: u8,
    pub night: NightConfig,
    pub night_until_epoch: Option<i64>,
    pub hardware: HardwareMap,
    /// Notification popup is optional; charging control never depends on it.
    pub popup_enabled: bool,
}
impl Default for Config {
    fn default() -> Self { Self {
        config_version: 2,
        profile: Profile::Normal,
        fast: ProfileValues { level_value: Some("16".into()), current_ma: Some(13400) },
        normal: ProfileValues { level_value: Some("12".into()), current_ma: Some(5000) },
        slow: ProfileValues { level_value: Some("5".into()), current_ma: Some(1500) },
        slow_duration_hours: 4, slow_until_epoch: None, slow_restore_profile: Profile::Normal,
        charge_limit_percent: 0, charge_limit_hysteresis: 5, night: NightConfig::default(),
        night_until_epoch: None, hardware: HardwareMap::default(), popup_enabled: true,
    }}
}

impl Config {
    pub fn values(&self, profile: Profile) -> &ProfileValues {
        match profile { Profile::Fast => &self.fast, Profile::Normal => &self.normal, Profile::Slow => &self.slow }
    }
    pub fn effective_limit(&self) -> Option<u8> {
        let global = (self.charge_limit_percent > 0).then_some(self.charge_limit_percent);
        let night = (self.night.enabled && self.night_until_epoch.is_some()).then_some(self.night.target_percent);
        match (global, night) { (Some(a), Some(b)) => Some(a.min(b)), (Some(a), None) => Some(a), (None, Some(b)) => Some(b), (None, None) => None }
    }
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!((1..=12).contains(&self.slow_duration_hours), "slow_duration_hours must be 1..=12");
        anyhow::ensure!(self.charge_limit_percent == 0 || (50..=99).contains(&self.charge_limit_percent), "charge limit must be 0 or 50..=99");
        anyhow::ensure!((1..=10).contains(&self.charge_limit_hysteresis), "charge-limit hysteresis must be 1..=10");
        anyhow::ensure!((50..=99).contains(&self.night.target_percent), "night target must be 50..=99");
        anyhow::ensure!(self.hardware.charging_enabled_value != self.hardware.charging_disabled_value,
            "charging_enabled_value and charging_disabled_value must differ");
        anyhow::ensure!(normalize_hhmm(&self.night.finish_by).is_some(), "night.finish_by must be HH:MM");
        Ok(())
    }
    pub fn load_or_migrate(data_dir: &Path) -> Result<Self> {
        fs::create_dir_all(data_dir).with_context(|| format!("create {}", data_dir.display()))?;
        let current = data_dir.join("config.toml");
        if current.exists() {
            let raw = fs::read_to_string(&current).context("read config.toml")?;
            let mut cfg: Self = toml::from_str(&raw).context("parse config.toml")?;
            if cfg.config_version < 2 {
                let defaults = Self::default();
                // Upgrade the previous Rust baseline's all-empty no-op map.
                // If a user configured any device path, preserve their map and units.
                let legacy_empty_map = cfg.hardware.input_current_path.is_empty()
                    && cfg.hardware.charging_enabled_path.is_empty()
                    && cfg.hardware.charge_level_path.is_empty();
                if legacy_empty_map {
                    cfg.hardware.input_current_path = defaults.hardware.input_current_path.clone();
                    cfg.hardware.charging_enabled_path = defaults.hardware.charging_enabled_path.clone();
                    cfg.hardware.charge_level_path = defaults.hardware.charge_level_path.clone();
                    cfg.hardware.max_current_ma = defaults.hardware.max_current_ma;
                    cfg.hardware.current_unit = defaults.hardware.current_unit;
                    cfg.hardware.charging_enabled_value = defaults.hardware.charging_enabled_value.clone();
                    cfg.hardware.charging_disabled_value = defaults.hardware.charging_disabled_value.clone();
                }
                if cfg.fast.current_ma.is_none() { cfg.fast.current_ma = defaults.fast.current_ma; }
                if cfg.normal.current_ma.is_none() { cfg.normal.current_ma = defaults.normal.current_ma; }
                if cfg.slow.current_ma.is_none() { cfg.slow.current_ma = defaults.slow.current_ma; }
                if cfg.fast.level_value.is_none() { cfg.fast.level_value = defaults.fast.level_value; }
                if cfg.normal.level_value.is_none() { cfg.normal.level_value = defaults.normal.level_value; }
                if cfg.slow.level_value.is_none() { cfg.slow.level_value = defaults.slow.level_value; }
                if cfg.charge_limit_hysteresis == 2 { cfg.charge_limit_hysteresis = 5; }
                cfg.config_version = 2;
                cfg.save(data_dir)?;
            }
            cfg.validate()?;
            return Ok(cfg);
        }
        let mut cfg = Self::default();
        let legacy = data_dir.join("config.sh");
        if legacy.exists() {
            let raw = fs::read_to_string(&legacy).context("read legacy config.sh")?;
            cfg.apply_legacy_assignments(&raw);
        }
        cfg.validate()?; cfg.save(data_dir)?; Ok(cfg)
    }
    pub fn save(&self, data_dir: &Path) -> Result<()> {
        self.validate()?; fs::create_dir_all(data_dir)?;
        let path = data_dir.join("config.toml"); let tmp = data_dir.join("config.toml.tmp");
        let encoded = toml::to_string_pretty(self).context("serialize config")?;
        fs::write(&tmp, encoded).context("write config temp")?; fs::rename(&tmp, &path).context("atomically replace config")?;
        Ok(())
    }
    /// Only known scalar assignments are parsed. Legacy shell code is never evaluated.
    fn apply_legacy_assignments(&mut self, raw: &str) {
        for line in raw.lines() {
            let line = line.trim(); if line.is_empty() || line.starts_with('#') { continue; }
            let Some((key, raw_value)) = line.split_once('=') else { continue };
            let key = key.trim(); let value = raw_value.trim().trim_matches('\'').trim_matches('"');
            match key {
                "PROFILE" => if let Some(p) = Profile::parse(value) { self.profile = p; },
                "CHARGE_LIMIT" => if let Ok(v) = value.parse::<u8>() { if v == 0 || (50..=99).contains(&v) { self.charge_limit_percent = v; } },
                "NIGHT_ENABLED" => if let Some(v) = parse_bool(value) { self.night.enabled = v; },
                "NIGHT_TARGET" => if let Ok(v) = value.parse::<u8>() { if (50..=99).contains(&v) { self.night.target_percent = v; } },
                "NIGHT_BY" => if let Some(v) = normalize_hhmm(value) { self.night.finish_by = v; },
                "SLOW_DURATION_HOURS" => if let Ok(v) = value.parse::<u8>() { if (1..=12).contains(&v) { self.slow_duration_hours = v; } },
                "BALANCED_LEVEL" => if let Ok(v) = value.parse::<u8>() { if v <= 16 { self.normal.level_value = Some(v.to_string()); } },
                "PERFORMANCE_LEVEL" => if let Ok(v) = value.parse::<u8>() { if v <= 16 { self.fast.level_value = Some(v.to_string()); } },
                "BATTERY_SAVER_LEVEL" => if let Ok(v) = value.parse::<u8>() { if v <= 16 { self.slow.level_value = Some(v.to_string()); } },
                "BALANCED_MA" => if let Ok(v) = value.parse::<u32>() { if (1..=13400).contains(&v) { self.normal.current_ma = Some(v); } },
                "PERFORMANCE_MA" => if let Ok(v) = value.parse::<u32>() { if (1..=13400).contains(&v) { self.fast.current_ma = Some(v); } },
                "BATTERY_SAVER_MA" => if let Ok(v) = value.parse::<u32>() { if (1..=13400).contains(&v) { self.slow.current_ma = Some(v); } },
                // Thermal and vendor safety toggles are intentionally not migrated.
                _ => {}
            }
        }
    }
}

fn parse_bool(s: &str) -> Option<bool> { match s.to_ascii_lowercase().as_str() { "true" | "1" => Some(true), "false" | "0" => Some(false), _ => None } }
pub fn normalize_hhmm(s: &str) -> Option<String> {
    let t = s.trim(); let (h,m) = t.split_once(':')?; if h.is_empty() || m.is_empty() || h.len()>2 || m.len()!=2 { return None; }
    let hour: u8 = h.parse().ok()?; let minute: u8 = m.parse().ok()?; if hour>23 || minute>59 { return None; }
    Some(format!("{hour:02}:{minute:02}"))
}

#[cfg(test)] mod tests { use super::*;
    #[test] fn profile_aliases() { assert_eq!(Profile::parse("67W"), Some(Profile::Fast)); assert_eq!(Profile::parse("normal"), Some(Profile::Normal)); assert_eq!(Profile::parse("slow"), Some(Profile::Slow)); }
    #[test] fn old_config_without_version_is_migratable() {
        let c: Config = toml::from_str("profile = \"normal\"").unwrap();
        assert_eq!(c.config_version, 0);
    }
    #[test] fn original_profile_defaults_are_preserved() {
        let c = Config::default();
        assert_eq!(c.fast.current_ma, Some(13400));
        assert_eq!(c.normal.current_ma, Some(5000));
        assert_eq!(c.slow.current_ma, Some(1500));
        assert_eq!(c.charge_limit_hysteresis, 5);
        assert_eq!(c.hardware.current_unit, CurrentUnit::Microamp);
        assert_eq!(c.hardware.charging_disabled_value, "1");
    }
    #[test] fn time_validation() { assert_eq!(normalize_hhmm("7:05").as_deref(), Some("07:05")); assert!(normalize_hhmm("29:60").is_none()); }
    #[test] fn legacy_shell_is_not_executed() { let mut c=Config::default(); c.apply_legacy_assignments("PROFILE=fast\nCHARGE_LIMIT=80\nALWAYS_FAST=$(touch /tmp/pwned)\n"); assert_eq!(c.profile,Profile::Fast); assert_eq!(c.charge_limit_percent,80); }
}
