use anyhow::{Context, Result};
use chrono::{Local, TimeZone};
use libc::{self, c_void};
use std::{fs, io, mem, os::fd::RawFd, path::Path, process::Command, time::{SystemTime, UNIX_EPOCH}};
use crate::{config::{normalize_hhmm, Config, Profile}, device, engine, DATA_DIR, POPUP_ACTION, POPUP_PACKAGE};

const PID_FILE: &str = "/data/adb/voltrix/voltrixd.pid";

fn now_epoch() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64 }
fn next_local_time(hhmm: &str, after: i64) -> Option<i64> {
    let normalized = normalize_hhmm(hhmm)?; let (h,m) = normalized.split_once(':')?;
    let hour = h.parse::<u32>().ok()?; let minute = m.parse::<u32>().ok()?;
    let local_now = Local.timestamp_opt(after, 0).single()?;
    let mut date = local_now.date_naive();
    let mut candidate = Local.from_local_datetime(&date.and_hms_opt(hour, minute, 0)?).earliest()?;
    if candidate.timestamp() <= after { date = date.succ_opt()?; candidate = Local.from_local_datetime(&date.and_hms_opt(hour, minute, 0)?).earliest()?; }
    Some(candidate.timestamp())
}

fn open_uevent_socket() -> Result<RawFd> { unsafe {
    let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, libc::NETLINK_KOBJECT_UEVENT);
    if fd < 0 { return Err(io::Error::last_os_error()).context("open NETLINK_KOBJECT_UEVENT"); }
    let mut addr: libc::sockaddr_nl = mem::zeroed(); addr.nl_family = libc::AF_NETLINK as u16; addr.nl_pid = 0; addr.nl_groups = 1;
    if libc::bind(fd, &addr as *const _ as *const libc::sockaddr, mem::size_of::<libc::sockaddr_nl>() as u32) < 0 { let e=io::Error::last_os_error(); libc::close(fd); return Err(e).context("bind power-supply uevent socket"); }
    Ok(fd)
}}
fn create_signal_fd() -> Result<RawFd> { unsafe {
    let mut set: libc::sigset_t = mem::zeroed(); libc::sigemptyset(&mut set);
    libc::sigaddset(&mut set, libc::SIGTERM); libc::sigaddset(&mut set, libc::SIGINT); libc::sigaddset(&mut set, libc::SIGHUP);
    let rc=libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()); if rc != 0 { return Err(io::Error::from_raw_os_error(rc)).context("block daemon signals"); }
    let fd=libc::signalfd(-1, &set, libc::SFD_CLOEXEC); if fd<0 { return Err(io::Error::last_os_error()).context("create signalfd"); } Ok(fd)
}}
fn create_timer_fd() -> Result<RawFd> { let fd=unsafe { libc::timerfd_create(libc::CLOCK_BOOTTIME, libc::TFD_CLOEXEC) }; if fd<0 { return Err(io::Error::last_os_error()).context("create timerfd"); } Ok(fd) }
fn arm_timer(fd: RawFd, deadline: Option<i64>) -> Result<()> {
    let mut spec: libc::itimerspec = unsafe { mem::zeroed() };
    if let Some(epoch) = deadline { let secs=(epoch-now_epoch()).max(1); spec.it_value.tv_sec=secs as libc::time_t; spec.it_value.tv_nsec=0; }
    let rc=unsafe { libc::timerfd_settime(fd, 0, &spec, std::ptr::null_mut()) }; if rc<0 { return Err(io::Error::last_os_error()).context("arm timerfd"); } Ok(())
}
fn read_event(fd: RawFd) -> Result<Vec<u8>> { let mut buf=vec![0u8; 8192]; let n=unsafe { libc::recv(fd, buf.as_mut_ptr() as *mut c_void, buf.len(), 0) }; if n<0 { return Err(io::Error::last_os_error()).context("read uevent"); } buf.truncate(n as usize); Ok(buf) }
fn notify_popup(event: &str, enabled: bool) {
    if !enabled { return; }
    let component = format!("{POPUP_PACKAGE}/.ChargeEventReceiver");
    let status = Command::new("/system/bin/am").arg("broadcast").arg("--user").arg("0").arg("-a").arg(POPUP_ACTION).arg("-n").arg(component).arg("--es").arg("event").arg(event).status();
    match status {
        Ok(result) if !result.success() => eprintln!("VOLTRIX: popup bridge returned status {result}"),
        Err(error) => eprintln!("VOLTRIX: popup bridge unavailable: {error}"),
        _ => {}
    }
}
fn save_runtime(cfg: &Config, snap: &device::DeviceSnapshot, message: &str) {
    let value=serde_json::json!({"version":crate::VERSION,"profile":cfg.profile.as_str(),"connected":snap.connected,"charger_type":snap.charger_type,"charging":snap.charging,"capacity_percent":snap.capacity_percent,"voltage_now_uv":snap.voltage_now_uv,"current_now_ua":snap.current_now_ua,"slow_until_epoch":cfg.slow_until_epoch,"night_until_epoch":cfg.night_until_epoch,"message":message,"supplies":snap.supplies});
    let _=fs::create_dir_all(DATA_DIR); let tmp=Path::new(DATA_DIR).join("status.json.tmp"); let dst=Path::new(DATA_DIR).join("status.json");
    if fs::write(&tmp, value.to_string()).is_ok() { let _=fs::rename(tmp,dst); }
}
fn apply_current(cfg: &Config, snap: &device::DeviceSnapshot) -> String {
    let mut messages=Vec::new();
    // Preserve the original night-charge pacing: use the saver profile while
    // more than one hour remains, then return to the selected profile.
    let mut selected = cfg.profile;
    if cfg.night.enabled && cfg.night_until_epoch.is_some()
        && snap.capacity_percent.map(|v| v < cfg.night.target_percent).unwrap_or(false)
        && cfg.night_until_epoch.unwrap_or(0) - now_epoch() > 3600 {
        selected = Profile::Slow;
        messages.push("night schedule: slow-cruise phase".into());
    }
    match engine::apply_profile(cfg,selected,snap.charger_type.as_deref()) { Ok(r)=>{ messages.extend(r.writes); messages.extend(r.warnings); }, Err(e)=>messages.push(format!("profile apply failed: {e:#}")) }
    match engine::enforce_charge_limit(cfg,snap) { Ok(Some(m))=>messages.push(m), Ok(None)=>{}, Err(e)=>messages.push(format!("charge-limit apply failed: {e:#}")) }
    if messages.is_empty() { "profile reconciled".into() } else { messages.join("; ") }
}
fn update_deadline(cfg: &mut Config, snap: &device::DeviceSnapshot) {
    if cfg.profile == Profile::Slow && cfg.slow_until_epoch.is_none() { cfg.slow_until_epoch=Some(now_epoch() + (cfg.slow_duration_hours as i64 * 3600)); }
    if cfg.profile != Profile::Slow { cfg.slow_until_epoch=None; }
    if cfg.night.enabled && snap.connected && cfg.night_until_epoch.is_none() { cfg.night_until_epoch=next_local_time(&cfg.night.finish_by,now_epoch()); }
    if !cfg.night.enabled || !snap.connected { cfg.night_until_epoch=None; }
}
fn next_deadline(cfg: &Config) -> Option<i64> {
    let now = now_epoch();
    let night_transition = cfg.night_until_epoch.map(|finish| {
        if finish > now + 3600 { finish - 3600 } else { finish }
    });
    [cfg.slow_until_epoch, night_transition].into_iter().flatten().filter(|deadline| *deadline > now).min()
}

pub fn run_daemon() -> Result<()> {
    let data=Path::new(DATA_DIR); let mut cfg=Config::load_or_migrate(data)?;
    let uevent=open_uevent_socket()?; let signal=create_signal_fd()?; let timer=create_timer_fd()?;
    fs::create_dir_all(data)?; fs::write(PID_FILE,std::process::id().to_string())?;
    let mut snap=device::snapshot(); let mut was_connected=snap.connected; update_deadline(&mut cfg,&snap);
    let mut message=if snap.connected {
        apply_current(&cfg,&snap)
    } else {
        match engine::release_charge_limit_override() {
            Ok(Some(restored)) => restored,
            Ok(None) => "idle; waiting for kernel power-supply events".into(),
            Err(error) => format!("idle; charge-limit restore failed: {error:#}"),
        }
    };
    save_runtime(&cfg,&snap,&message); arm_timer(timer,next_deadline(&cfg))?;
    if snap.connected { notify_popup("connected",cfg.popup_enabled); }
    eprintln!("VOLTRIX {} started (event-driven, no polling)",crate::VERSION);
    loop {
        let mut fds=[libc::pollfd{fd:uevent,events:libc::POLLIN,revents:0},libc::pollfd{fd:timer,events:libc::POLLIN,revents:0},libc::pollfd{fd:signal,events:libc::POLLIN,revents:0}];
        let rc=unsafe { libc::poll(fds.as_mut_ptr(),fds.len() as libc::nfds_t,-1) }; if rc<0 { let e=io::Error::last_os_error(); if e.kind()==io::ErrorKind::Interrupted { continue; } return Err(e).context("poll event descriptors"); }
        if fds[2].revents & libc::POLLIN != 0 {
            let mut info: libc::signalfd_siginfo=unsafe{mem::zeroed()}; let n=unsafe{libc::read(signal,&mut info as *mut _ as *mut c_void,mem::size_of::<libc::signalfd_siginfo>())};
            if n as usize==mem::size_of::<libc::signalfd_siginfo>() {
                match info.ssi_signo as i32 {
                    libc::SIGTERM|libc::SIGINT => break,
                    libc::SIGHUP => {
                        cfg=Config::load_or_migrate(data)?;
                        snap=device::snapshot();
                        let connection_changed = snap.connected != was_connected;
                        was_connected = snap.connected;
                        update_deadline(&mut cfg,&snap);
                        message=if snap.connected {
                            apply_current(&cfg,&snap)
                        } else {
                            match engine::release_charge_limit_override() {
                                Ok(Some(restored)) => format!("configuration reloaded; {restored}"),
                                Ok(None) => "configuration reloaded".into(),
                                Err(error) => format!("configuration reloaded; charge-limit restore failed: {error:#}"),
                            }
                        };
                        if connection_changed {
                            notify_popup(if snap.connected { "connected" } else { "disconnected" }, cfg.popup_enabled);
                        }
                        cfg.save(data)?;
                        save_runtime(&cfg,&snap,&message);
                        arm_timer(timer,next_deadline(&cfg))?;
                    },
                    _=>{}
                }
            }
        }
        if fds[0].revents & libc::POLLIN != 0 {
            let raw=read_event(uevent)?; if device::is_power_supply_uevent(&raw) {
                snap=device::snapshot(); let connected=snap.connected;
                if connected != was_connected {
                    was_connected=connected;
                    if connected { update_deadline(&mut cfg,&snap); message=apply_current(&cfg,&snap); notify_popup("connected",cfg.popup_enabled); }
                    else {
                        cfg.night_until_epoch=None;
                        message=match engine::release_charge_limit_override() {
                            Ok(Some(restored)) => format!("charger disconnected; {restored}"),
                            Ok(None) => "charger disconnected; waiting for kernel power-supply events".into(),
                            Err(error) => format!("charger disconnected; charge-limit restore failed: {error:#}"),
                        };
                        notify_popup("disconnected",cfg.popup_enabled);
                    }
                    let _=cfg.save(data);
                } else {
                    if let Ok(Some(limit_message))=engine::enforce_charge_limit(&cfg,&snap) { message=limit_message; }
                }
                save_runtime(&cfg,&snap,&message); arm_timer(timer,next_deadline(&cfg))?;
            }
        }
        if fds[1].revents & libc::POLLIN != 0 {
            let mut expirations=0u64; let _=unsafe{libc::read(timer,&mut expirations as *mut _ as *mut c_void,mem::size_of::<u64>())};
            let now=now_epoch();
            if cfg.slow_until_epoch.map(|x|x<=now).unwrap_or(false) { cfg.profile=cfg.slow_restore_profile; cfg.slow_until_epoch=None; message="slow-charge session finished; restored previous profile".into(); if snap.connected { message=format!("{}; {}",message,apply_current(&cfg,&snap)); } }
            if cfg.night_until_epoch.map(|x|x<=now).unwrap_or(false) {
                cfg.night_until_epoch=None;
                message=format!("{}; night-charge hold finished",message);
                if snap.connected {
                    match engine::enforce_charge_limit(&cfg,&snap) {
                        Ok(Some(m)) => message=format!("{}; {}",message,m),
                        Ok(None) => {},
                        Err(error) => message=format!("{}; charge-limit restore failed: {error:#}",message),
                    }
                }
            } else if cfg.night_until_epoch.map(|x| x <= now + 3600).unwrap_or(false) && snap.connected {
                message=format!("{}; night-charge final-hour phase",message);
                message=format!("{}; {}",message,apply_current(&cfg,&snap));
            }
            let _=cfg.save(data); snap=device::snapshot(); save_runtime(&cfg,&snap,&message); arm_timer(timer,next_deadline(&cfg))?;
        }
    }
    if let Err(error) = engine::release_charge_limit_override() {
        eprintln!("VOLTRIX: shutdown restore failed: {error:#}");
    }
    let _=fs::remove_file(PID_FILE); unsafe { libc::close(uevent); libc::close(timer); libc::close(signal); }
    eprintln!("VOLTRIX daemon stopped"); Ok(())
}

fn daemon_pid() -> Option<i32> {
    let pid_text = fs::read_to_string(PID_FILE).ok()?;
    let pid = pid_text.trim().parse::<i32>().ok()?;
    let cmdline = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    String::from_utf8_lossy(&cmdline).contains("voltrixd").then_some(pid)
}

pub fn is_running() -> bool {
    daemon_pid().is_some()
}

pub fn request_reload() {
    if let Some(pid) = daemon_pid() {
        unsafe { libc::kill(pid, libc::SIGHUP); }
    }
}
pub fn set_slow_session(cfg: &mut Config, restore: Profile) { cfg.slow_restore_profile=restore; cfg.profile=Profile::Slow; cfg.slow_until_epoch=Some(now_epoch()+(cfg.slow_duration_hours as i64*3600)); }
