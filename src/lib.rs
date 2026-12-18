use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub type Result<T> = std::result::Result<T, &'static str>;
pub type Options = BTreeMap<String, bool>;
const MAX: u64 = 4 * 1024 * 1024;
const SHARE: &[&str] = &[
    "ShowStartScreen",
    "ShowTray",
    "TrayIconProgressEnabled",
    "TaskbarProgressEnabled",
    "UseWhiteShareXIcon",
    "ShowColumns",
    "ShowThumbnailTitle",
    "BinaryUnits",
    "ShowMostRecentTaskFirst",
];
const EVERYTHING: &[&str] = &[
    "alternate_row_color",
    "show_highlighted_search_terms",
    "hide_empty_search_results",
    "show_size_in_statusbar",
    "show_selected_item_in_statusbar",
    "show_mouseover",
];
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub id: String,
    #[serde(default)]
    pub version: String,
}
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub packages: Vec<Package>,
    #[serde(default)]
    pub manual: Vec<String>,
    #[serde(default)]
    pub preferences: Options,
}
#[derive(Serialize, Debug)]
pub struct Inventory {
    pub manifest: Manifest,
    pub issues: Vec<String>,
}
fn valid_text(s: &str, n: usize) -> bool {
    s.len() <= n
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn valid_id(s: &str) -> bool {
    s.len() <= 200
        && s.contains('.')
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-+_".contains(&b))
        && !s.contains("..")
        && !s.ends_with('.')
}
fn pref_list(app: &str) -> Result<&'static [&'static str]> {
    match app {
        "ShareX" => Ok(SHARE),
        "Everything" => Ok(EVERYTHING),
        _ => Err("invalid"),
    }
}
fn valid_key(key: &str) -> bool {
    key.split_once('.')
        .is_some_and(|(app, k)| pref_list(app).is_ok_and(|v| v.contains(&k)))
}
impl Manifest {
    pub fn check(&self) -> Result<()> {
        let mut seen = HashSet::new();
        if self.format != "appshelf/1"
            || self.packages.len() > 3000
            || self.manual.len() > 3000
            || self.packages.iter().any(|p| {
                !valid_id(&p.id)
                    || !valid_text(&p.version, 120)
                    || !seen.insert(p.id.to_ascii_lowercase())
            })
            || self
                .manual
                .iter()
                .any(|s| s.trim().is_empty() || !valid_text(s, 500))
            || self.preferences.keys().any(|k| !valid_key(k))
        {
            return Err("invalid");
        }
        Ok(())
    }
}
fn parse_export(data: &str) -> Result<Manifest> {
    let val: serde_json::Value =
        serde_json::from_str(data.trim_start_matches('\u{feff}')).map_err(|_| "invalid")?;
    let sources = val
        .get("Sources")
        .and_then(|s| s.as_array())
        .ok_or("invalid")?;
    let mut m = Manifest {
        format: "appshelf/1".into(),
        ..Default::default()
    };
    let mut seen = HashSet::new();
    for source in sources {
        let name = source["SourceDetails"]["Name"].as_str().unwrap_or_default();
        if !name.eq_ignore_ascii_case("winget") {
            return Err("source");
        }
        for pkg in source["Packages"].as_array().ok_or("invalid")? {
            let id = pkg["PackageIdentifier"].as_str().ok_or("invalid")?;
            if seen.insert(id.to_lowercase()) {
                m.packages.push(Package {
                    id: id.into(),
                    version: pkg["Version"].as_str().unwrap_or("").into(),
                });
            }
        }
    }
    m.packages.sort_by_key(|p| p.id.to_lowercase());
    m.check()?;
    Ok(m)
}
pub fn import_file(path: &Path) -> Result<Manifest> {
    let data = read_text(path)?;
    let json = data.trim_start_matches('\u{feff}');
    let m = match serde_json::from_str::<Manifest>(json) {
        Ok(m) => m,
        Err(_) => parse_export(json)?,
    };
    m.check()?;
    Ok(m)
}
fn read_text(path: &Path) -> Result<String> {
    let meta = path.symlink_metadata().map_err(|_| "read")?;
    if !meta.is_file() || meta.len() > MAX {
        return Err("size");
    }
    fs::read_to_string(path).map_err(|_| "read")
}
fn unique() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    )
}
fn write_new(p: &Path, data: &[u8]) -> Result<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(|_| "write")?;
    if f.write_all(data).and_then(|_| f.sync_all()).is_err() {
        drop(f);
        let _ = fs::remove_file(p);
        return Err("write");
    }
    Ok(())
}
pub fn save_file(path: &Path, m: &Manifest) -> Result<()> {
    m.check()?;
    if path
        .extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("json"))
    {
        return Err("jsonOnly");
    }
    let data = serde_json::to_vec_pretty(m).map_err(|_| "write")?;
    if data.len() as u64 > MAX {
        return Err("size");
    }
    if path.exists() {
        return Err("exists");
    }
    write_new(path, &data)
}

// Only explicitly supported boolean display options cross machines.
fn values(app: &str, text: &str) -> Result<Options> {
    let mut out = Options::new();
    let content = text.trim_start_matches('\u{feff}');
    let allowed = pref_list(app)?;
    if app == "ShareX" {
        let v: serde_json::Value = serde_json::from_str(content).map_err(|_| "read")?;
        for k in allowed {
            if let Some(b) = v[*k].as_bool() {
                out.insert(format!("{app}.{k}"), b);
            }
        }
    } else {
        let mut active = false;
        for line in content.lines() {
            if line.starts_with('[') {
                active = line.trim() == "[Everything]";
            }
            if active {
                if let Some((k, v)) = line.split_once('=') {
                    if allowed.contains(&k) && matches!(v, "0" | "1") {
                        out.insert(format!("{app}.{k}"), v == "1");
                    }
                }
            }
        }
    }
    Ok(out)
}
fn merge(app: &str, text: &str, updates: &Options) -> Result<String> {
    let current = values(app, text)?;
    if updates.is_empty() || updates.keys().any(|k| !current.contains_key(k)) {
        return Err("mismatch");
    }
    let bom = if text.starts_with('\u{feff}') {
        "\u{feff}"
    } else {
        ""
    };
    let content = text.trim_start_matches('\u{feff}');
    let mut out = String::from(bom);
    if app == "ShareX" {
        let mut v: serde_json::Value = serde_json::from_str(content).map_err(|_| "read")?;
        for (key, b) in updates {
            v[&key[7..]] = serde_json::Value::Bool(*b);
        }
        out.push_str(&serde_json::to_string_pretty(&v).map_err(|_| "write")?);
    } else {
        let mut active = false;
        for line in content.split_inclusive('\n') {
            if line.starts_with('[') {
                active = line.trim() == "[Everything]";
            }
            if active {
                let plain = line.trim_end_matches(['\n', '\r']);
                if let Some((k, _)) = plain.split_once('=') {
                    if let Some(b) = updates.get(&format!("Everything.{k}")) {
                        out.push_str(&format!("{k}={}{}", u8::from(*b), &line[plain.len()..]));
                        continue;
                    }
                }
            }
            out.push_str(line);
        }
    }
    Ok(out)
}
fn config_file(app: &str) -> Result<PathBuf> {
    match app {
        "ShareX" => Ok(dirs::document_dir()
            .ok_or("read")?
            .join("ShareX")
            .join("ApplicationConfig.json")),
        "Everything" => Ok(dirs::config_dir()
            .ok_or("read")?
            .join("Everything")
            .join("Everything.ini")),
        _ => Err("invalid"),
    }
}
fn replace_prefs(app: &str, p: &Path, opts: &Options) -> Result<()> {
    let old = read_text(p)?;
    let new = merge(app, &old, opts)?;
    if new == old {
        return Ok(());
    }
    let stamp = unique();
    let backup = p.with_extension(format!("appshelf-{stamp}.bak"));
    let tmp = p.with_extension(format!("appshelf-{stamp}.tmp"));
    write_new(&backup, old.as_bytes())?;
    write_new(&tmp, new.as_bytes())?;
    let unchanged = read_text(p).is_ok_and(|s| s == old);
    if !unchanged || fs::rename(&tmp, p).is_err() {
        let _ = fs::remove_file(tmp);
        return Err("changed");
    }
    Ok(())
}
fn hidden(path: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c
}
pub fn apply(app: &str, opts: &Options) -> Result<()> {
    let p = config_file(app)?;
    let exe = format!("{app}.exe");
    let task = PathBuf::from(std::env::var_os("SystemRoot").ok_or("unsupported")?)
        .join("System32/tasklist.exe");
    let list = hidden(&task)
        .args(["/FO", "CSV", "/NH", "/FI", &format!("IMAGENAME eq {exe}")])
        .output()
        .map_err(|_| "closeApp")?;
    if !list.status.success()
        || String::from_utf8_lossy(&list.stdout)
            .to_lowercase()
            .contains(&exe.to_lowercase())
    {
        return Err("closeApp");
    }
    replace_prefs(app, &p, opts)
}
pub fn winget() -> Result<PathBuf> {
    let p = dirs::data_local_dir()
        .ok_or("noWinget")?
        .join("Microsoft/WindowsApps/winget.exe");
    if !cfg!(windows) || !p.exists() {
        return Err("noWinget");
    }
    Ok(p)
}
fn manual_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for l in text.lines() {
        let tail = l.rsplit('\r').next().unwrap_or("").trim();
        for prefix in [
            "Installed package is not available from any source:",
            "已安装的程序包在任何源中均不可用:",
            "已安装的包在任何源中都不可用:",
        ] {
            if let Some(n) = tail.strip_prefix(prefix) {
                let n = n.trim();
                if !n.is_empty() && valid_text(n, 500) {
                    names.push(n.to_owned());
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names.truncate(3000);
    names
}
pub fn inventory() -> Result<Inventory> {
    let tmp = std::env::temp_dir().join(format!("appshelf-{}.json", unique()));
    let mut proc = hidden(&winget()?);
    proc.args([
        "export",
        "--source",
        "winget",
        "--include-versions",
        "--disable-interactivity",
        "--output",
    ])
    .arg(&tmp)
    .stdout(Stdio::piped())
    .stdin(Stdio::null())
    .stderr(Stdio::null());
    let mut child = proc.spawn().map_err(|_| "noWinget")?;
    let pipe = child.stdout.take().ok_or("scanFailed")?;
    let log = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = pipe.take(MAX).read_to_end(&mut b);
        b
    });
    let start = Instant::now();
    let result = (|| {
        loop {
            if let Some(s) = child.try_wait().map_err(|_| "scanFailed")? {
                if !s.success() {
                    return Err("scanFailed");
                }
                break;
            }
            if start.elapsed() > Duration::from_secs(100) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("timeout");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut manifest = parse_export(&read_text(&tmp)?)?;
        manifest.manual = manual_names(&String::from_utf8_lossy(&log.join().unwrap_or_default()));
        let mut issues = vec![];
        for app in ["ShareX", "Everything"] {
            if let Ok(p) = config_file(app) {
                if p.exists() {
                    match read_text(&p).and_then(|s| values(app, &s)) {
                        Ok(v) => manifest.preferences.extend(v),
                        Err(_) => issues.push(app.into()),
                    }
                }
            }
        }
        Ok(Inventory { manifest, issues })
    })();
    let _ = fs::remove_file(tmp);
    result
}
fn install_args(id: &str) -> Result<Vec<&str>> {
    if !valid_id(id) {
        return Err("invalid");
    }
    Ok(vec![
        "install",
        "--id",
        id,
        "--exact",
        "--source",
        "winget",
        "--no-upgrade",
        "--disable-interactivity",
    ])
}
pub fn install_one(id: &str) -> Result<i64> {
    let args = install_args(id)?;
    let status = hidden(&winget()?)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "installFailed")?;
    if status.success() {
        Ok(0)
    } else {
        Ok(status.code().map(|n| n as u32 as i64).unwrap_or(-1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn args() {
        for v in ["Microsoft.VCRedist.2015+.x64", "7zip.7zip", "Git.Git"] {
            let a = install_args(v).unwrap();
            assert!(a.contains(&"--exact") && a.contains(&"--no-upgrade"));
        }
        for v in [
            "--help",
            "X.App & whoami",
            "C:\\temp\\app",
            "A.B\n",
            "X.App --force",
            "X..App",
            "https://invalid.com",
        ] {
            assert!(install_args(v).is_err())
        }
    }
    #[test]
    fn win_export() {
        let x=parse_export(r#"{"Sources":[{"SourceDetails":{"Name":"winget"},"Packages":[{"PackageIdentifier":"Git.Git"},{"PackageIdentifier":"git.git"}]}]}"#).unwrap();
        assert_eq!(x.packages.len(), 1);
        assert!(parse_export(
            r#"{"Sources":[{"SourceDetails":{"Name":"alternate"},"Packages":[]}]}"#
        )
        .is_err())
    }
    #[test]
    fn untrusted() {
        let m = Manifest {
            format: "appshelf/1".into(),
            preferences: [("ShareX.Uploader".to_owned(), true)].into(),
            ..Default::default()
        };
        assert!(m.check().is_err());
        assert!(serde_json::from_str::<Manifest>(
            r#"{"format":"appshelf/1","packages":[],"script":"ignored"}"#
        )
        .is_err());
    }
    #[test]
    fn sharex_scope() {
        let s = r#"{"ShowTray":true,"ApiKey":"sample","Fake":true,"Nested":{"Custom":42}}"#;
        let mut v = values("ShareX", s).unwrap();
        assert_eq!(v.len(), 1);
        v.insert("ShareX.ShowTray".into(), false);
        let s = merge("ShareX", s, &v).unwrap();
        let j: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(j["ShowTray"], false);
        assert_eq!(j["Nested"]["Custom"], 42);
        assert_eq!(j["ApiKey"], "sample");
    }
    #[test]
    fn ini_scope() {
        let s="\u{feff}[Everything]\r\nalternate_row_color=0\r\npassword=sample\r\n[Other]\r\nalternate_row_color=0\r\n";
        let mut v = values("Everything", s).unwrap();
        assert_eq!(v.len(), 1);
        v.insert("Everything.alternate_row_color".into(), true);
        assert_eq!(
            merge("Everything", s, &v).unwrap(),
            s.replacen("color=0", "color=1", 1)
        );
    }
    #[test]
    fn backup() {
        let d = std::env::temp_dir().join(unique());
        fs::create_dir(&d).unwrap();
        let p = d.join("settings.ini");
        let s = "[Everything]\nshow_mouseover=1\n";
        fs::write(&p, s).unwrap();
        replace_prefs(
            "Everything",
            &p,
            &[("Everything.show_mouseover".to_owned(), false)].into(),
        )
        .unwrap();
        let bak = fs::read_dir(&d)
            .unwrap()
            .map(|f| f.unwrap().path())
            .find(|f| f.extension().unwrap() == "bak")
            .unwrap();
        assert_eq!(fs::read_to_string(&bak).unwrap(), s);
        assert!(read_text(&p).unwrap().contains("=0"));
        fs::remove_file(bak).unwrap();
        fs::remove_file(p).unwrap();
        fs::remove_dir(d).unwrap()
    }
    #[test]
    fn roundtrip() {
        let m = Manifest {
            format: "appshelf/1".into(),
            packages: vec![Package {
                id: "Git.Git".into(),
                version: "2".into(),
            }],
            manual: vec!["测试".into()],
            ..Default::default()
        };
        let p = std::env::temp_dir().join(format!("{}.json", unique()));
        save_file(&p, &m).unwrap();
        assert_eq!(save_file(&p, &m), Err("exists"));
        assert_eq!(m, import_file(&p).unwrap());
        fs::remove_file(&p).unwrap()
    }
    #[test]
    fn manual() {
        assert_eq!(
            manual_names("noise\rInstalled package is not available from any source: Test\n"),
            vec!["Test"]
        )
    }
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn real_inventory() {
        let i = inventory().unwrap();
        let m = i.manifest;
        println!(
            "{} packages / {} manual / {} options / issues {:?}",
            m.packages.len(),
            m.manual.len(),
            m.preferences.len(),
            i.issues
        );
        assert!(m.check().is_ok());
    }
}
