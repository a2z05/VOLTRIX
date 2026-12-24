//! VOLTRIX core: config, charging control and status. No dependencies.
use std::{collections::BTreeMap, env, fs, process::Command, thread, time::Duration};

const DIR: &str = "/data/adb/voltrix";
const CFG: &str = "/data/adb/voltrix/config";
const BATT: &str = "/sys/class/power_supply/battery";
const QB: &str = "/sys/class/qcom-battery";
const PKG: &str = "com.vnerxy.voltrix";
const DEFAULTS: [(&str, &str); 14] = [
    ("mode", "fast"), ("fast_w", "67"), ("normal_w", "27"), ("slow_w", "15"),
    ("limit", "0"), ("thermal", "1"), ("hot", "45"), ("cool", "40"),
    ("night", "0"), ("night_target", "80"), ("night_by", "0700"), ("popup", "1"),
    ("card_secs", "8"), ("card_top", "0"),
];

struct Cfg(BTreeMap<String, String>);
impl Cfg {
    fn load() -> Cfg {
        let mut m: BTreeMap<String, String> =
            DEFAULTS.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        for line in fs::read_to_string(CFG).unwrap_or_default().lines() {
            if let Some((k, v)) = line.split_once('=') {
                if valid(k, v).is_some() { m.insert(k.into(), v.into()); }
            }
        }
        Cfg(m)
    }
    fn save(&self) -> std::io::Result<()> {
        fs::create_dir_all(DIR)?;
        let body: String = self.0.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let tmp = format!("{CFG}.tmp{}", std::process::id());
        fs::write(&tmp, body)?;
        fs::rename(tmp, CFG)
    }
    fn s(&self, k: &str) -> &str { self.0.get(k).map(String::as_str).unwrap_or("") }
    fn n(&self, k: &str) -> i64 { self.s(k).parse().unwrap_or(0) }
    fn on(&self, k: &str) -> bool { self.s(k) == "1" }
}

/// Returns the value to store, or None if the key or value is not acceptable.
fn valid(k: &str, v: &str) -> Option<String> {
    let num = |lo: i64, hi: i64| v.parse::<i64>().ok().map(|x| x.clamp(lo, hi).to_string());
    match k {
        "mode" => ["fast", "normal", "slow"].contains(&v).then(|| v.into()),
        "fast_w" | "normal_w" | "slow_w" => num(5, 240),
        "limit" => num(0, 100),
        "hot" => num(35, 48),
        "cool" => num(30, 46),
        "night_target" => num(20, 100),
        "card_secs" => num(3, 60),
        "thermal" | "night" | "popup" | "card_top" => num(0, 1),
        "night_by" => {
            let ok = v.len() == 4 && v.bytes().all(|b| b.is_ascii_digit())
                && v[..2] < *"24" && v[2..] < *"60";
            ok.then(|| v.into())
        }
        _ => None,
    }
}

fn read(p: &str) -> Option<String> { fs::read_to_string(p).ok().map(|s| s.trim().to_string()) }
fn int(p: &str) -> Option<i64> { read(p)?.parse().ok() }

/// Write only when the node differs, so a tick costs a few reads.
fn put(p: &str, v: i64) -> bool {
    if int(p) == Some(v) { return true; }
    fs::write(p, v.to_string()).is_ok()
}

fn online() -> bool {
    let mut seen = false;
    if let Ok(dir) = fs::read_dir("/sys/class/power_supply") {
        for e in dir.flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.starts_with("usb") || name.starts_with("dc") || name.starts_with("wireless") {
                if let Some(v) = int(&format!("{}/online", e.path().display())) {
                    seen = true;
                    if v == 1 { return true; }
                }
            }
        }
    }
    !seen && matches!(read(&format!("{BATT}/status")).as_deref(), Some("Charging" | "Full"))
}

/// Minutes from now until HHMM, using the device clock.
fn minutes_until(hhmm: &str) -> i64 {
    let out = Command::new("date").arg("+%H%M").output().ok();
    let now = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let m = |s: &str| s.parse::<i64>().map(|x| x / 100 * 60 + x % 100).unwrap_or(0);
    (m(hhmm) - m(&now)).rem_euclid(1440)
}

fn wakelock(hold: bool) {
    let node = if hold { "/sys/power/wake_lock" } else { "/sys/power/wake_unlock" };
    let _ = fs::write(node, "voltrix");
}

/// Hand the hardware back to the kernel defaults.
fn reset() {
    put(&format!("{QB}/thermal_remove"), 0);
    put(&format!("{QB}/input_suspend"), 0);
    put(&format!("{BATT}/charge_control_limit"), 0);
    wakelock(false);
}

fn apply(c: &Cfg) {
    let thermal = format!("{QB}/thermal_remove");
    let suspend = format!("{QB}/input_suspend");
    if !online() {
        put(&thermal, 0);
        put(&suspend, 0);
        wakelock(false);
        let _ = fs::remove_file(format!("{DIR}/method"));
        return;
    }
    for n in ["night_charging", "smart_chg", "restrict_chg", "restrict_cur"] {
        put(&format!("{QB}/{n}"), 0);
    }
    let cap = int(&format!("{BATT}/capacity")).unwrap_or(0);
    let mode = c.s("mode");
    let mut watts = c.n(&format!("{mode}_w"));
    let mut limit = c.n("limit");
    if c.on("night") {
        limit = c.n("night_target");
        if cap < limit && minutes_until(c.s("night_by")) > 60 { watts = c.n("slow_w"); }
    }

    // Charge limit with 5% hysteresis.
    let held = int(&suspend) == Some(1);
    let stop = limit > 0 && limit < 100 && (cap >= limit || (held && cap > limit - 5));
    put(&suspend, stop as i64);

    // Thermal gate. An unreadable temperature counts as hot.
    let temp = int(&format!("{BATT}/temp")).unwrap_or(999);
    let (hot, cool) = (c.n("hot") * 10, c.n("cool").min(c.n("hot") - 2) * 10);
    let was_open = int(&thermal) == Some(1);
    let open = !stop && mode == "fast" && c.on("thermal") && temp < hot && (was_open || temp < cool);
    put(&thermal, open as i64);
    // Stay awake while protection is off, so the temperature keeps being checked.
    wakelock(open);

    // Current target from watts at the present battery voltage, in 100 mA steps.
    let uv = int(&format!("{BATT}/voltage_now")).unwrap_or(4_200_000).max(3_000_000);
    let ma = ((watts * 1_000_000_000 / uv) / 100 * 100).clamp(500, 22_000);
    let fcc = format!("{BATT}/constant_charge_current");
    let wrote = put(&fcc, ma * 1000);
    let honoured = wrote && int(&fcc).is_some_and(|x| x <= ma * 1100);
    // charge_control_limit is a throttle step: 0 = full speed.
    // It is only used to slow down when the current node is ignored.
    let step = if honoured || watts >= 33 { 0 } else if watts >= 18 { 4 } else { 7 };
    // When hot, leave the step alone so the kernel can throttle.
    if temp < hot { put(&format!("{BATT}/charge_control_limit"), step); }
    let _ = fs::write(format!("{DIR}/method"), if honoured { "current" } else { "step" });
}

fn status(c: &Cfg) -> String {
    let cap = int(&format!("{BATT}/capacity")).unwrap_or(0);
    let temp = int(&format!("{BATT}/temp")).unwrap_or(0) as f64 / 10.0;
    let ua = int(&format!("{BATT}/current_now")).unwrap_or(0).unsigned_abs() as f64;
    let uv = int(&format!("{BATT}/voltage_now")).unwrap_or(0) as f64;
    let mut j = format!(
        "{{\"cap\":{cap},\"temp\":{temp:.1},\"watts\":{:.1},\"online\":{},\"open\":{},\"paused\":{},\"method\":\"{}\"",
        ua * uv / 1e12,
        online(),
        int(&format!("{QB}/thermal_remove")) == Some(1),
        int(&format!("{QB}/input_suspend")) == Some(1),
        read(&format!("{DIR}/method")).filter(|m| m == "step" || m == "current").unwrap_or_default(),
    );
    for (k, v) in &c.0 {
        j.push_str(&format!(",\"{k}\":\"{v}\"")); // values are validated, safe to embed
    }
    j.push('}');
    j
}

fn am(args: &[&str]) { let _ = Command::new("/system/bin/am").args(args).output(); }

fn daemon() {
    let card = format!("{PKG}/.Card");
    let mut was = false;
    loop {
        let c = Cfg::load();
        let now = online();
        // On battery nothing is written; one last pass runs after unplugging.
        if now || was { apply(&c); }
        if now && !was && c.on("popup") {
            let _ = Command::new("/system/bin/appops").args(["set", PKG, "SYSTEM_ALERT_WINDOW", "allow"]).output();
            let _ = Command::new("/system/bin/cmd").args(["package", "set-stopped-state", PKG, "false"]).output();
            // Allow-listed apps may be started while in the background.
            let _ = Command::new("/system/bin/cmd").args(["deviceidle", "whitelist", &format!("+{PKG}")]).output();
            am(&["start-service", "-n", &card]);
        } else if !now && was {
            am(&["stopservice", "-n", &card]);
        }
        was = now;
        thread::sleep(Duration::from_secs(if now { 1 } else { 5 }));
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("daemon") => daemon(),
        Some("reset") => reset(),
        Some("defaults") => {
            let _ = fs::remove_file(CFG);
            let c = Cfg::load();
            apply(&c);
            println!("{}", status(&c));
        }
        Some("status") => println!("{}", status(&Cfg::load())),
        Some("set") if args.len() >= 3 && args.len() % 2 == 1 => {
            let mut c = Cfg::load();
            for pair in args[1..].chunks(2) {
                match valid(&pair[0], &pair[1]) {
                    Some(v) => { c.0.insert(pair[0].clone(), v); }
                    None => { eprintln!("bad value: {} {}", pair[0], pair[1]); std::process::exit(2) }
                }
            }
            if let Err(e) = c.save() { eprintln!("cannot save: {e}"); std::process::exit(1) }
            apply(&c); // applied before this command returns
            println!("{}", status(&c));
        }
        _ => { eprintln!("usage: voltrix daemon|status|reset|defaults|set KEY VALUE..."); std::process::exit(2) }
    }
}
