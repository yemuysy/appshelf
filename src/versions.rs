// Release metadata is user-initiated. The WebView cannot supply a URL or command.
use serde_json::{json, Value};
use std::process::Command;
const REPO: &str = "yemuysy/appshelf";
fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
fn parts(v: &str) -> Option<[u32; 3]> {
    let mut a = v.split('.');
    let mut n = [0; 3];
    for slot in &mut n {
        let x = a.next()?;
        if !x.bytes().all(|c| c.is_ascii_digit()) || x.len() > 8 {
            return None;
        }
        *slot = x.parse().ok()?;
    }
    a.next().is_none().then_some(n)
}
fn inspect() -> Result<Value, ()> {
    inspect_for(REPO, "AppShelf", current())
}
fn inspect_for(repo: &str, app: &str, version: &str) -> Result<Value, ()> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let mut c = Command::new("curl");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    let out = c
        .args([
            "-q",
            "-fsS",
            "--proto",
            "=https",
            "--max-time",
            "18",
            "--max-filesize",
            "2000000",
            &url,
        ])
        .output()
        .map_err(|_| ())?;
    if !out.status.success() {
        return Err(());
    }
    let release: Value = serde_json::from_slice(&out.stdout).map_err(|_| ())?;
    let v = release["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .ok_or(())?;
    let newer = parts(v).ok_or(())? > parts(version).ok_or(())?;
    let name = format!("{app}-v{v}-windows-x64.zip");
    let bytes = release["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|asset| asset["name"] == name))
        .and_then(|a| a["size"].as_u64());
    Ok(
        json!({"latest":v,"newer":newer,"bytes":bytes,"notes":release["body"].as_str().unwrap_or("").chars().take(1400).collect::<String>()}),
    )
}
#[tauri::command]
pub async fn release_info(check: bool) -> Result<Value, ()> {
    if !check {
        return Ok(
            json!({"version":current(),"windows":cfg!(all(windows,target_arch="x86_64")),"repo":REPO}),
        );
    }
    tauri::async_runtime::spawn_blocking(inspect)
        .await
        .map_err(|_| ())?
}
#[tauri::command]
pub fn release_task(rollback: bool, zh: bool, version: String) -> Result<(), ()> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return Err(());
    }
    if !rollback && parts(&version).ok_or(())? <= parts(current()).ok_or(())? {
        return Err(());
    }
    let exe = std::env::current_exe().map_err(|_| ())?;
    let root = exe.parent().ok_or(())?;
    if exe.file_name().and_then(|x| x.to_str()) != Some("AppShelf.exe") {
        return Err(());
    }
    run_task(root, "AppShelf", REPO, rollback, zh, version)
}
fn run_task(
    root: &std::path::Path,
    app: &str,
    repo: &str,
    rollback: bool,
    zh: bool,
    version: String,
) -> Result<(), ()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let shell = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or(())?)
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        Command::new(shell)
            .current_dir(root)
            .creation_flags(0x10)
            .env("SUITE_MODE", if rollback { "rollback" } else { "install" })
            .env("SUITE_LANG", if zh { "zh" } else { "en" })
            .env("SUITE_VERSION", version)
            .args([
                "-NoProfile",
                "-Command",
                &include_str!("../Manage-Version.ps1")
                    .replace(REPO, repo)
                    .replace("AppShelf", app),
            ])
            .spawn()
            .map_err(|_| ())?;
    }
    let _ = (zh, root);
    Ok(())
}

const APPS: &[(&str, &str)] = &[
    ("BackupManager", "yemuysy/backup-manager"),
    ("AppShelf", "yemuysy/appshelf"),
    ("FileSort", "yemuysy/filesort"),
    ("DevPanel", "yemuysy/devpanel"),
    ("LanBridge", "yemuysy/lanbridge"),
    ("DocNest", "yemuysy/docnest"),
    ("QuickFind", "yemuysy/quickfind"),
    ("AutoFlow", "yemuysy/autoflow"),
];
// Inventory only. resolve() accepts the APPS list above, never these entries.
const INVENTORY_ONLY: &[(&str, &str)] = &[
    ("SnapKit", "yemuysy/snapkit"),
    ("DiskMap", "yemuysy/diskmap"),
    ("ApiDesk", "yemuysy/apidesk"),
];
fn targets() -> Result<Vec<Value>, ()> {
    let exe = std::env::current_exe().map_err(|_| ())?;
    targets_for(&exe)
}
fn available_paths(exe: &std::path::Path) -> Result<Vec<Value>, ()> {
    let base = exe.parent().and_then(std::path::Path::parent).ok_or(())?;
    let mut paths = vec![];
    for (name, _) in APPS.iter().chain(INVENTORY_ONLY) {
        let read_only = INVENTORY_ONLY.iter().any(|(app, _)| app == name);
        let mut dirs = vec![base.join(name)];
        if *name == "DevPanel" {
            dirs.push(base.join(name).join("Preview"))
        }
        if *name == "AppShelf" {
            dirs = vec![exe.parent().ok_or(())?.into()]
        }
        for dir in dirs {
            let file = dir.join(format!("{name}.exe"));
            #[cfg(windows)]
            if read_only {
                use std::os::windows::fs::MetadataExt;
                if [&dir, &file].iter().any(|p| {
                    !p.symlink_metadata()
                        .is_ok_and(|m| m.file_attributes() & 0x400 == 0)
                }) {
                    continue;
                }
            }
            if file.is_file()
                && file.canonicalize().ok().is_some_and(|v| {
                    v.to_string_lossy()
                        .trim_start_matches(r"\\?\")
                        .eq_ignore_ascii_case(&file.to_string_lossy())
                })
            {
                paths.push(json!({"name":name,"path":file,"readOnly":read_only}))
            }
        }
    }
    Ok(paths)
}
fn targets_for(exe: &std::path::Path) -> Result<Vec<Value>, ()> {
    let mut paths = available_paths(exe)?;
    if paths.is_empty() {
        return Ok(paths);
    }
    let shell = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or(())?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut c = Command::new(shell);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    let out = c
        .env(
            "PORTABLE_JSON",
            serde_json::to_string(&paths).map_err(|_| ())?,
        )
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("portable.ps1"),
        ])
        .output()
        .map_err(|_| ())?;
    if !out.status.success() {
        return Err(());
    }
    let values: Vec<Value> = serde_json::from_slice(&out.stdout).map_err(|_| ())?;
    if values.len() != paths.len() {
        return Err(());
    }
    for (p, v) in paths.iter_mut().zip(values) {
        p["version"] = v["version"].clone();
        p["rollback"] = if p["readOnly"] == true {
            Value::Bool(false)
        } else {
            v["rollback"].clone()
        };
    }
    Ok(paths)
}
#[tauri::command]
pub async fn portable_list() -> Result<Vec<Value>, ()> {
    tauri::async_runtime::spawn_blocking(targets)
        .await
        .map_err(|_| ())?
}
fn resolve(path: &str, version: &str) -> Result<(&'static str, &'static str), ()> {
    resolve_for(&targets()?, path, version)
}
fn resolve_for(
    list: &[Value],
    path: &str,
    version: &str,
) -> Result<(&'static str, &'static str), ()> {
    let target = list
        .iter()
        .find(|p| p["readOnly"] == false && p["path"] == path && p["version"] == version)
        .ok_or(())?;
    APPS.iter()
        .copied()
        .find(|(name, _)| target["name"] == *name)
        .ok_or(())
}
#[tauri::command]
pub async fn portable_check(path: String, version: String) -> Result<Value, ()> {
    tauri::async_runtime::spawn_blocking(move || {
        let (app, repo) = resolve(&path, &version)?;
        inspect_for(repo, app, &version)
    })
    .await
    .map_err(|_| ())?
}
#[tauri::command]
pub async fn portable_task(
    path: String,
    version: String,
    latest: String,
    rollback: bool,
    zh: bool,
) -> Result<(), ()> {
    tauri::async_runtime::spawn_blocking(move || {
        let (app, repo) = resolve(&path, &version)?;
        if !rollback && parts(&latest).ok_or(())? <= parts(&version).ok_or(())? {
            return Err(());
        }
        let dir = std::path::Path::new(&path).parent().ok_or(())?;
        run_task(dir, app, repo, rollback, zh, latest)
    })
    .await
    .map_err(|_| ())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_entries_require_sibling_files_and_have_no_update_rights() {
        use std::{
            env, fs,
            time::{SystemTime, UNIX_EPOCH},
        };
        let base = env::temp_dir().join(format!(
            "appshelf-readonly-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&base).unwrap();
        // Hosted runners can expose TEMP through a short name or a junction.
        // Build the fixture under its physical path, as current_exe would.
        // Keep inventory's stricter path comparison unchanged.
        let physical = base.canonicalize().unwrap();
        #[cfg(windows)]
        let physical =
            std::path::PathBuf::from(physical.to_str().unwrap().trim_start_matches(r"\\?\"));
        let base = physical;
        let app = base.join("AppShelf").join("AppShelf.exe");
        assert!(available_paths(&app).unwrap().is_empty());
        for (index, &(name, _)) in INVENTORY_ONLY.iter().enumerate() {
            let dir = base.join(name);
            let file = dir.join(format!("{name}.exe"));
            fs::create_dir(&dir).unwrap();
            assert_eq!(available_paths(&app).unwrap().len(), index);
            fs::write(&file, b"synthetic").unwrap();
            let mut rows = available_paths(&app).unwrap();
            assert_eq!(rows.len(), index + 1);
            assert_eq!(rows[index]["name"], name);
            assert_eq!(rows[index]["readOnly"], true);
            rows[index]["version"] = json!("0.1.0");
            let path = file.to_str().unwrap();
            assert!(resolve_for(&rows, path, "0.1.0").is_err());
            rows[index]["readOnly"] = json!(false);
            assert!(resolve_for(&rows, path, "0.1.0").is_err());
        }
        for &(name, _) in INVENTORY_ONLY {
            let dir = base.join(name);
            fs::remove_file(dir.join(format!("{name}.exe"))).unwrap();
            fs::remove_dir(dir).unwrap();
        }
        fs::remove_dir(base).unwrap();
    }

    #[test]
    fn managed_entries_still_require_a_matching_version_and_path() {
        for &(name, repo) in APPS {
            let path = format!("D:/Apps/{name}/{name}.exe");
            let rows = [json!({"name": name, "path": path, "readOnly": false, "version": "0.2.5"})];
            assert_eq!(resolve_for(&rows, &path, "0.2.5"), Ok((name, repo)));
            assert!(resolve_for(&rows, &path, "0.2.4").is_err());
            assert!(resolve_for(&rows, "another.exe", "0.2.5").is_err());
        }
    }

    #[test]
    fn catalog_only_contains_active_apps() {
        let mut names = std::collections::BTreeSet::new();
        let mut repos = std::collections::BTreeSet::new();
        for &(app, repo) in APPS.iter().chain(INVENTORY_ONLY) {
            assert!(names.insert(app));
            assert!(repos.insert(repo));
            assert!(repo.starts_with("yemuysy/"));
        }
        assert_eq!(APPS.len(), 8);
        assert_eq!(INVENTORY_ONLY.len(), 3);
        assert!(["SnapKit", "DiskMap", "ApiDesk"]
            .iter()
            .all(|&app| INVENTORY_ONLY.iter().any(|(name, _)| *name == app)));
        assert!(!names.contains("CodePinyin"));
        assert!(APPS.contains(&("QuickFind", "yemuysy/quickfind")));
        assert!(names.contains("DocNest"));
        assert!(!names.contains("ModelHub"));
        assert!(!names.contains("ProjectHub"));
        assert!(!repos.contains("yemuysy/projecthub"));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Read file versions only from a nominated installation / 只读核对指定安装目录"]
    fn verify_local_catalog() {
        let root = std::env::var_os("APPSHELF_VERIFY_EXE").unwrap();
        let list = targets_for(std::path::Path::new(&root)).unwrap();
        assert!(!list.is_empty());
        for item in &list {
            assert!(item["version"].as_str().and_then(parts).is_some());
            let name = item["name"].as_str().unwrap();
            let version = item["version"].as_str().unwrap();
            let path = item["path"].as_str().unwrap();
            let managed = APPS.iter().any(|(app, _)| *app == name);
            assert_eq!(item["readOnly"], !managed);
            assert_eq!(resolve_for(&list, path, version).is_ok(), managed);
            if !managed {
                assert_eq!(item["rollback"], false);
            }
            println!(
                "{name} {version} readOnly={} rollback={}",
                item["readOnly"], item["rollback"]
            );
        }
    }
}
