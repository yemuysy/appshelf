use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::AtomicBool,
    time::{SystemTime, UNIX_EPOCH},
};

mod local;
pub mod review;
#[cfg(windows)]
mod scan;
pub use local::{local_inventory, LocalInventory, LocalItem};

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
    #[serde(default, deserialize_with = "read_preferences")]
    pub preferences: Options,
}
// Keep duplicate preference keys from being silently overwritten by the map.
fn read_preferences<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Options, D::Error> {
    struct Unique;
    impl<'de> serde::de::Visitor<'de> for Unique {
        type Value = Options;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unique settings / 不重复的偏好")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> std::result::Result<Options, M::Error> {
            let mut values = Options::new();
            while let Some((key, value)) = map.next_entry()? {
                if values.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate setting / 重复偏好"));
                }
            }
            Ok(values)
        }
    }
    d.deserialize_map(Unique)
}
#[derive(Serialize, Debug)]
pub struct Inventory {
    pub manifest: Manifest,
    pub issues: Vec<String>,
    pub multiple: Vec<String>,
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
        if self.format != "appshelf/1"
            || self.packages.len() > 3000
            || self.manual.len() > 3000
            || self
                .manual
                .iter()
                .any(|s| s.trim().is_empty() || !valid_text(s, 500))
            || self.preferences.keys().any(|k| !valid_key(k))
        {
            return Err("invalid");
        }
        let mut seen = HashMap::new();
        for package in &self.packages {
            package.check()?;
            if let Some(previous) = seen.insert(package.id.to_ascii_lowercase(), &package.version) {
                return Err(if previous == &package.version {
                    "invalid"
                } else {
                    "versionConflict"
                });
            }
        }
        Ok(())
    }
}
impl Package {
    fn check(&self) -> Result<()> {
        if !valid_id(&self.id) || !valid_text(&self.version, 120) {
            return Err("invalid");
        }
        Ok(())
    }
}

// Typed fields also reject duplicate JSON identifiers and versions. Allow
// unrelated WinGet metadata, but never reinterpret an AppShelf plan as WinGet.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Export {
    sources: Vec<Source>,
    #[serde(flatten)]
    metadata: BTreeMap<String, serde::de::IgnoredAny>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Source {
    source_details: SourceDetails,
    packages: Vec<ExportPackage>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SourceDetails {
    name: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ExportPackage {
    package_identifier: String,
    #[serde(default)]
    version: String,
}

fn parse_export(data: &str) -> Result<Manifest> {
    let (manifest, multiple) = parse_inventory(data)?;
    if !multiple.is_empty() {
        return Err("versionConflict");
    }
    Ok(manifest)
}

fn parse_inventory(data: &str) -> Result<(Manifest, Vec<String>)> {
    let export: Export =
        serde_json::from_str(data.trim_start_matches('\u{feff}')).map_err(|_| "invalid")?;
    if ["format", "packages", "preferences", "manual"]
        .iter()
        .any(|k| export.metadata.contains_key(*k))
    {
        return Err("invalid");
    }
    let mut unique: BTreeMap<String, (Package, bool)> = BTreeMap::new();
    for source in export.sources {
        if !source.source_details.name.eq_ignore_ascii_case("winget") {
            return Err("source");
        }
        for entry in source.packages {
            let p = Package {
                id: entry.package_identifier,
                version: entry.version,
            };
            p.check()?;
            let key = p.id.to_ascii_lowercase();
            if let Some((old, multiple)) = unique.get_mut(&key) {
                if old.version != p.version {
                    // Local side-by-side installations are already present. Keep
                    // the ID for skip checks without choosing an arbitrary version.
                    old.version.clear();
                    *multiple = true;
                }
            } else {
                if unique.len() >= 3000 {
                    return Err("invalid");
                }
                unique.insert(key, (p, false));
            }
        }
    }
    let mut manifest = Manifest {
        format: "appshelf/1".into(),
        ..Default::default()
    };
    let mut multiple = Vec::new();
    for (key, (p, conflict)) in unique {
        if conflict {
            multiple.push(key);
        }
        manifest.packages.push(p);
    }
    Ok((manifest, multiple))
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
#[cfg(any(windows, test))]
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
    inventory_with_cancel(&AtomicBool::new(false))
}
pub fn inventory_with_cancel(cancel: &AtomicBool) -> Result<Inventory> {
    #[cfg(not(windows))]
    {
        let _ = cancel;
        Err("noWinget")
    }
    #[cfg(windows)]
    {
        local::ready(cancel, local::servicing)?;
        let (mut manifest, multiple) = scan::export(cancel)?;
        let mut issues = vec![];
        for app in ["ShareX", "Everything"] {
            if cancel.load(std::sync::atomic::Ordering::Acquire) {
                return Err("scanCancelled");
            }
            if let Ok(p) = config_file(app) {
                if p.exists() {
                    match read_text(&p).and_then(|s| values(app, &s)) {
                        Ok(v) => manifest.preferences.extend(v),
                        Err(_) => issues.push(app.into()),
                    }
                }
            }
        }
        Ok(Inventory {
            manifest,
            issues,
            multiple,
        })
    }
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
    fn conflicting_manifests() {
        for (a, b) in [("1", "2"), ("2", "1"), ("", "1")] {
            let data = serde_json::json!({"Sources":[{"SourceDetails":{"Name":"winget"},"Packages":[{"PackageIdentifier":"Faux.Tool","Version":a},{"PackageIdentifier":"faux.TOOL","Version":b}]}]});
            assert_eq!(parse_export(&data.to_string()), Err("versionConflict"));
            let m = Manifest {
                format: "appshelf/1".into(),
                packages: vec![
                    Package {
                        id: "Faux.Tool".into(),
                        version: a.into(),
                    },
                    Package {
                        id: "faux.TOOL".into(),
                        version: b.into(),
                    },
                ],
                ..Default::default()
            };
            assert_eq!(m.check(), Err("versionConflict"));
        }
        let bad = r#"{"Sources":[{"SourceDetails":{"Name":"winget"},"Packages":[{"PackageIdentifier":"A.Tool","Version":"2"},{"PackageIdentifier":"a.Tool","Version":"bad\n"}]}]}"#;
        assert_eq!(parse_export(bad), Err("invalid"));
        assert_eq!(
            parse_export(r#"{"Sources":[],"format":"appshelf/1","packages":[]}"#),
            Err("invalid")
        );
        assert!(serde_json::from_str::<Manifest>(r#"{"format":"appshelf/1","packages":[],"preferences":{"ShareX.ShowTray":false,"ShareX.ShowTray":true}}"#).is_err());
    }
    #[test]
    fn multiple_installed_versions_are_still_installed() {
        let data = r#"{"CreationDate":"example","Sources":[{"SourceDetails":{"Name":"winget","Identifier":"winget"},"Packages":[{"PackageIdentifier":"Tool.A","Version":"1"},{"PackageIdentifier":"tool.a","Version":"2"},{"PackageIdentifier":"Tool.B","Version":"3"}]}]}"#;
        let (m, multiple) = parse_inventory(data).unwrap();
        assert_eq!(multiple, vec!["tool.a"]);
        assert_eq!(m.packages.len(), 2);
        assert_eq!(m.packages[0].version, "");
        assert_eq!(m.packages[1].version, "3");
        assert_eq!(parse_export(data), Err("versionConflict"));
        let duplicate = r#"{"Sources":[{"SourceDetails":{"Name":"winget"},"Packages":[{"PackageIdentifier":"Tool.A","Version":"1","Version":"2"}]}]}"#;
        assert_eq!(parse_export(duplicate), Err("invalid"));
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
