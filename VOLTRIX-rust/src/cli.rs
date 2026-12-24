use anyhow::{bail, Context, Result};
use std::{fs, path::Path};
use crate::{config::{Config, Profile}, daemon, device, engine, DATA_DIR, VERSION};

fn data_dir() -> &'static Path { Path::new(DATA_DIR) }
fn write_profile(cfg: &mut Config, profile: Profile) {
    if profile == Profile::Slow { let restore=if cfg.profile==Profile::Slow { cfg.slow_restore_profile } else { cfg.profile }; daemon::set_slow_session(cfg,restore); }
    else { cfg.profile=profile; cfg.slow_until_epoch=None; }
}
fn print_status(json: bool) -> Result<()> {
    let cfg=Config::load_or_migrate(data_dir())?; let snap=device::snapshot();
    let status=serde_json::json!({"version":VERSION,"profile":cfg.profile.as_str(),"connected":snap.connected,"charger_type":snap.charger_type,"charging":snap.charging,"capacity_percent":snap.capacity_percent,"voltage_now_uv":snap.voltage_now_uv,"current_now_ua":snap.current_now_ua,"slow_duration_hours":cfg.slow_duration_hours,"slow_until_epoch":cfg.slow_until_epoch,"charge_limit_percent":cfg.charge_limit_percent,"night_enabled":cfg.night.enabled,"night_target_percent":cfg.night.target_percent,"night_finish_by":cfg.night.finish_by,"popup_enabled":cfg.popup_enabled,"supplies":snap.supplies});
    if json { println!("{}",status); } else { println!("VOLTRIX {VERSION}\nProfile: {}\nCharger: {}\nBattery: {}%\nSlow duration: {}h\nCharge limit: {}",cfg.profile.as_str(),if snap.connected {"connected"} else {"disconnected"},snap.capacity_percent.map(|x|x.to_string()).unwrap_or_else(||"?".into()),cfg.slow_duration_hours,if cfg.charge_limit_percent==0 {"off".into()} else {format!("{}%",cfg.charge_limit_percent)}); }
    Ok(())
}
pub fn run(args: &[String]) -> Result<()> {
    if args.is_empty() { print_status(false)?; return Ok(()); }
    let mut cfg=Config::load_or_migrate(data_dir())?;
    match args[0].as_str() {
        "status" => return print_status(args.iter().any(|a|a=="--json")),
        "version" => { println!("{VERSION}"); return Ok(()); },
        "set-profile" => { let Some(raw)=args.get(1) else {bail!("usage: voltrixctl set-profile fast|normal|slow")}; let Some(profile)=Profile::parse(raw) else {bail!("unknown profile: {raw}")}; write_profile(&mut cfg,profile); },
        "set-slow-duration" => { let raw=args.get(1).context("usage: voltrixctl set-slow-duration 1..12")?; let v=raw.parse::<u8>()?; if !(1..=12).contains(&v) {bail!("slow duration must be 1..=12 hours")}; cfg.slow_duration_hours=v; if cfg.profile==Profile::Slow { let restore=cfg.slow_restore_profile; daemon::set_slow_session(&mut cfg,restore); } },
        "set-charge-limit" => { let raw=args.get(1).context("usage: voltrixctl set-charge-limit 0|50..99")?; let v=raw.parse::<u8>()?; if v!=0 && !(50..=99).contains(&v) {bail!("charge limit must be 0 or 50..=99")}; cfg.charge_limit_percent=v; },
        "set-popup" => { let raw=args.get(1).context("usage: voltrixctl set-popup on|off")?; cfg.popup_enabled=match raw.as_str(){"on"=>true,"off"=>false,_=>bail!("expected on or off")}; },
        "set-night" => { let raw=args.get(1).context("usage: voltrixctl set-night on|off")?; cfg.night.enabled=match raw.as_str(){"on"=>true,"off"=>false,_=>bail!("expected on or off")}; cfg.night_until_epoch=None; },
        "set-night-target" => { let v=args.get(1).context("usage: voltrixctl set-night-target 50..99")?.parse::<u8>()?; if !(50..=99).contains(&v) {bail!("night target must be 50..=99")}; cfg.night.target_percent=v; },
        "set-night-finish" => { let v=args.get(1).context("usage: voltrixctl set-night-finish HH:MM")?; cfg.night.finish_by=crate::config::normalize_hhmm(v).context("invalid HH:MM")?; cfg.night_until_epoch=None; },
        "set-hardware-map" => { bail!("edit /data/adb/voltrix/config.toml [hardware] only after verifying the exact device sysfs nodes; VOLTRIX does not guess control paths") },
        "restore" => { match engine::release_charge_limit_override()? { Some(message) => println!("{message}"), None => println!("no VOLTRIX-owned charging override"), } return Ok(()); },
        "diagnose" => { let snap=device::snapshot(); println!("{}",serde_json::to_string_pretty(&snap)?); println!("\nRead-only supply scan complete. No sysfs writes were performed."); return Ok(()); },
        "reconcile" => {
            let snap=device::snapshot();
            if snap.connected {
                let report=engine::apply_profile(&cfg,cfg.profile,snap.charger_type.as_deref())?;
                let cap=engine::enforce_charge_limit(&cfg,&snap)?;
                println!("writes: {:?}\nwarnings: {:?}\ncharge limit: {:?}",report.writes,report.warnings,cap);
            } else { println!("charger disconnected; nothing applied"); }
            return Ok(());
        },
        _ => bail!("unknown command: {}",args[0]),
    }
    cfg.save(data_dir())?; daemon::request_reload();
    // When the daemon is not alive, perform one immediate, event-triggered reconciliation.
    if !daemon::is_running() {
        let snap=device::snapshot(); if snap.connected { let report=engine::apply_profile(&cfg,cfg.profile,snap.charger_type.as_deref())?; let cap=engine::enforce_charge_limit(&cfg,&snap)?; println!("daemon is not running; one-shot apply: {:?}; warnings: {:?}; charge cap: {:?}",report.writes,report.warnings,cap); }
    }
    let _=fs::write(Path::new(DATA_DIR).join("last-command"),args.join(" "));
    Ok(())
}
