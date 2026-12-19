//! Installed display names are informational. They never authorize a restore.
use serde::Serialize;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalInventory {
    pub items: Vec<LocalItem>,
    pub truncated: bool,
    pub partial: bool,
    pub servicing: bool,
    pub servicing_known: bool,
}

#[derive(Serialize)]
pub struct LocalItem {
    pub name: String,
    pub version: String,
}

#[cfg(not(windows))]
pub fn local_inventory() -> crate::Result<LocalInventory> {
    Err("failed")
}

#[cfg(any(test, windows))]
mod collect {
    use super::{LocalInventory, LocalItem};
    use std::collections::BTreeMap;

    const LIMIT: usize = 3000;
    #[derive(Default)]
    pub(super) struct Entries {
        unique: BTreeMap<(String, String), LocalItem>,
        #[cfg(windows)]
        pub(super) book: crate::review::Book,
        pub(super) partial: bool,
        pub(super) truncated: bool,
    }

    pub(super) fn hidden(value: &str) -> bool {
        !matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "" | "0" | "no" | "false"
        )
    }

    pub(super) fn update(value: &str) -> bool {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "update" | "security update" | "hotfix" | "update rollup" | "service pack"
        )
    }

    impl Entries {
        // Retain distinct versions. A name alone cannot identify a WinGet package.
        pub(super) fn add(&mut self, name: &str, version: &str) -> bool {
            let (name, version) = (name.trim(), version.trim());
            if name.is_empty() {
                return true;
            }
            if !crate::valid_text(name, 1536) || !crate::valid_text(version, 1536) {
                self.partial = true;
                return true;
            }
            let key = (name.to_lowercase(), version.to_lowercase());
            if self.unique.len() >= LIMIT && !self.unique.contains_key(&key) {
                self.truncated = true;
                return false;
            }
            self.unique.entry(key).or_insert_with(|| LocalItem {
                name: name.into(),
                version: version.into(),
            });
            true
        }
        pub(super) fn finish(self, status: Option<bool>) -> LocalInventory {
            LocalInventory {
                items: self.unique.into_values().collect(),
                partial: self.partial,
                truncated: self.truncated,
                servicing: status.unwrap_or(false),
                servicing_known: status.is_some(),
            }
        }
    }
}

#[cfg(windows)]
mod registry {
    use super::collect::{hidden, update, Entries};
    use std::ptr::{null, null_mut};
    use windows_sys::{
        core::{w, PCWSTR},
        Win32::{
            Foundation::{
                ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_PATH_NOT_FOUND,
                ERROR_SUCCESS,
            },
            System::Registry::*,
        },
    };
    const UNINSTALL: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall");

    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: Only owned handles from RegOpenKeyExW are wrapped.
            unsafe {
                RegCloseKey(self.0);
            }
        }
    }

    #[derive(Debug)]
    enum Issue {
        Partial,
        Long,
    }

    impl Key {
        // SAFETY: Caller passes a valid parent and a NUL-terminated name.
        unsafe fn open(parent: HKEY, name: PCWSTR, flags: u32) -> Result<Self, u32> {
            let mut key = null_mut();
            match unsafe { RegOpenKeyExW(parent, name, 0, flags, &mut key) } {
                ERROR_SUCCESS => Ok(Self(key)),
                e => Err(e),
            }
        }
        // Only fixed value names are read. REG_EXPAND_SZ is never expanded.
        fn value(&self, name: PCWSTR, flag: bool) -> Result<String, Issue> {
            self.read_value(name, flag, false)
        }
        fn read_value(&self, name: PCWSTR, flag: bool, plain: bool) -> Result<String, Issue> {
            let mut buf = [0u16; 512];
            let mut bytes = std::mem::size_of_val(&buf) as u32;
            let mut kind = 0;
            // SAFETY: Every caller uses a static UTF-16 literal. The length is in bytes.
            match unsafe {
                RegQueryValueExW(
                    self.0,
                    name,
                    null(),
                    &mut kind,
                    buf.as_mut_ptr().cast(),
                    &mut bytes,
                )
            } {
                ERROR_FILE_NOT_FOUND => Ok(String::new()),
                ERROR_MORE_DATA => Err(Issue::Long),
                ERROR_SUCCESS => match kind {
                    REG_DWORD if flag && bytes == 4 => {
                        Ok(if buf[0] != 0 || buf[1] != 0 { "1" } else { "0" }.into())
                    }
                    REG_SZ | REG_EXPAND_SZ
                        if (!plain || kind == REG_SZ) && bytes.is_multiple_of(2) =>
                    {
                        let units = &buf[..(bytes as usize) / 2];
                        let end = units.iter().position(|v| *v == 0).unwrap_or(units.len());
                        if units[end..].iter().any(|&unit| unit != 0) {
                            return Err(Issue::Partial);
                        }
                        String::from_utf16(&units[..end]).map_err(|_| Issue::Partial)
                    }
                    _ => Err(Issue::Partial),
                },
                _ => Err(Issue::Partial),
            }
        }
        fn collect(&self, entries: &mut Entries, source: String) -> Result<bool, Issue> {
            let name = self.value(w!("DisplayName"), false)?;
            let excluded = name.trim().is_empty()
                || hidden(&self.value(w!("SystemComponent"), true)?)
                || hidden(&self.value(w!("NoDisplay"), true)?)
                || hidden(&self.value(w!("Hidden"), true)?)
                || !self.value(w!("ParentKeyName"), false)?.trim().is_empty()
                || update(&self.value(w!("ReleaseType"), false)?);
            let path = self
                .read_value(w!("InstallLocation"), false, true)
                .unwrap_or_else(|_| {
                    entries.book.bad_path();
                    String::new()
                });
            let version = if excluded {
                String::new()
            } else {
                self.value(w!("DisplayVersion"), false)?
            };
            entries
                .book
                .record(source, &name, &version, &path, !excluded);
            Ok(excluded || entries.add(&name, &version))
        }
    }

    fn view(hive: HKEY, view: u32, entries: &mut Entries) -> bool {
        // SAFETY: Predefined hive and static literal. No creation or write permissions.
        let key = match unsafe { Key::open(hive, UNINSTALL, KEY_ENUMERATE_SUB_KEYS | view) } {
            Ok(key) => key,
            Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => return true,
            Err(_) => {
                entries.partial = true;
                return true;
            }
        };
        // Keep traversal bounded even when most entries are hidden or duplicated.
        for i in 0..8192 {
            let mut name = [0u16; 260];
            let mut length = name.len() as u32;
            // SAFETY: Space for a complete registry subkey, including a terminator.
            match unsafe {
                RegEnumKeyExW(
                    key.0,
                    i,
                    name.as_mut_ptr(),
                    &mut length,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            } {
                ERROR_NO_MORE_ITEMS => return true,
                ERROR_MORE_DATA => {
                    entries.truncated = true;
                    continue;
                }
                ERROR_SUCCESS if length > 0 && length < name.len() as u32 => (),
                _ => {
                    entries.partial = true;
                    return true;
                }
            }
            // SAFETY: Successful enumeration produced a NUL-terminated subkey name.
            let Ok(item) = (unsafe { Key::open(key.0, name.as_ptr(), KEY_QUERY_VALUE | view) })
            else {
                entries.partial = true;
                continue;
            };
            let Ok(key_name) = String::from_utf16(&name[..length as usize]) else {
                entries.partial = true;
                continue;
            };
            let source = format!("{}:{}", hive == HKEY_CURRENT_USER, key_name.to_lowercase());
            match item.collect(entries, source) {
                Ok(false) => return false,
                Ok(true) => (),
                Err(Issue::Partial) => entries.partial = true,
                Err(Issue::Long) => entries.truncated = true,
            }
        }
        entries.truncated = true;
        true
    }

    pub(super) fn read() -> Entries {
        let mut entries = Entries::default();
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            for flags in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
                if !view(hive, flags, &mut entries) {
                    return entries;
                }
            }
        }
        entries
    }
}

#[cfg(windows)]
fn probe() -> windows::core::Result<bool> {
    use windows::{
        core::HSTRING,
        Management::Deployment::PackageManager,
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    };
    // SAFETY: The dedicated thread balances every successful initialization.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    struct Runtime;
    impl Drop for Runtime {
        fn drop(&mut self) {
            // SAFETY: WinRT objects have been released on the initializing thread.
            unsafe { RoUninitialize() };
        }
    }
    let _runtime = Runtime;
    let manager = PackageManager::new()?;
    let list = manager.FindPackagesByUserSecurityIdPackageFamilyName(
        &HSTRING::new(),
        &HSTRING::from("Microsoft.Winget.Source_8wekyb3d8bbwe"),
    )?;
    let iter = list.First()?;
    while iter.HasCurrent()? {
        if iter.Current()?.Status()?.Servicing()? {
            return Ok(true);
        }
        iter.MoveNext()?;
    }
    Ok(false)
}

#[cfg(windows)]
pub(crate) fn servicing() -> Option<bool> {
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        thread,
        time::Duration,
    };
    // No repeated threads if package services are unresponsive.
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::AcqRel) {
        return None;
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            BUSY.store(false, Ordering::Release);
        }
    }
    let guard = Reset;
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .spawn(move || {
            let status = probe().ok();
            drop(guard);
            let _ = sender.send(status);
        })
        .ok()?;
    receiver
        .recv_timeout(Duration::from_millis(500))
        .ok()
        .flatten()
}

#[cfg(windows)]
pub(crate) fn read_for_review() -> (LocalInventory, crate::review::Book) {
    let mut entries = registry::read();
    let book = std::mem::take(&mut entries.book);
    (entries.finish(servicing()), book)
}

#[cfg(windows)]
pub fn local_inventory() -> crate::Result<LocalInventory> {
    Ok(registry::read().finish(servicing()))
}

#[cfg(any(test, windows))]
pub(crate) fn ready(
    cancel: &std::sync::atomic::AtomicBool,
    status: impl FnOnce() -> Option<bool>,
) -> crate::Result<()> {
    use std::sync::atomic::Ordering;
    if cancel.load(Ordering::Acquire) {
        return Err("scanCancelled");
    }
    let active = status();
    if cancel.load(Ordering::Acquire) {
        return Err("scanCancelled");
    }
    if active == Some(true) {
        return Err("sourceServicing");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::collect::{hidden, update, Entries};

    #[test]
    fn check_deployment_before_export() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let cancel = AtomicBool::new(false);
        assert_eq!(super::ready(&cancel, || Some(true)), Err("sourceServicing"));
        assert!(super::ready(&cancel, || Some(false)).is_ok());
        assert!(super::ready(&cancel, || None).is_ok());
        assert_eq!(
            super::ready(&cancel, || {
                cancel.store(true, Ordering::Release);
                Some(false)
            }),
            Err("scanCancelled")
        );
        assert_eq!(
            super::ready(&cancel, || panic!("cancelled")),
            Err("scanCancelled")
        );
    }

    #[test]
    fn local_metadata_has_no_package_id_or_preferences() {
        let mut list = Entries::default();
        list.add("Fixture", "1.2");
        let value = serde_json::to_value(list.finish(Some(false))).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "items":[{"name":"Fixture","version":"1.2"}],
                "truncated":false,"partial":false,"servicing":false,"servicingKnown":true
            })
        );
    }

    #[test]
    fn filter_flags_and_updates() {
        for x in ["1", "True", "yes", "2"] {
            assert!(hidden(x))
        }
        for x in [" 0 ", "False", "no", ""] {
            assert!(!hidden(x))
        }
        assert!(update(" security UPDATE "));
        assert!(update("Hotfix"));
        assert!(!update("Application"));
    }
    #[test]
    fn distinct_versions_and_limits() {
        let mut list = Entries::default();
        for (n, v) in [
            (" App ", "v1"),
            ("app", " V1 "),
            ("App", "v2"),
            ("", ""),
            ("中文", ""),
            ("unsafe\nname", ""),
        ] {
            assert!(list.add(n, v));
        }
        let result = list.finish(None);
        assert_eq!(result.items.len(), 3);
        assert!(result.partial && !result.truncated && !result.servicing_known);
        let mut list = Entries::default();
        for i in 0..3000 {
            assert!(list.add(&format!("App {i}"), ""))
        }
        assert!(list.add("App 1", ""));
        assert!(!list.add("New", ""));
        let result = list.finish(Some(true));
        assert!(result.truncated && result.servicing_known && result.servicing);
        assert_eq!(result.items.len(), 3000);
    }
}

#[cfg(all(windows, test))]
#[test]
#[ignore = "Read installed display metadata only / 仅读取已安装软件的显示信息"]
fn local_counts_only() {
    let clock = std::time::Instant::now();
    let report = local_inventory().unwrap();
    assert!(report.items.len() <= 3000);
    assert!(report.items.iter().all(|item| !item.name.trim().is_empty()));
    println!(
        "count={} truncated={} partial={} servicing={} known={} elapsed_us={}",
        report.items.len(),
        report.truncated,
        report.partial,
        report.servicing,
        report.servicing_known,
        clock.elapsed().as_micros()
    );
}
