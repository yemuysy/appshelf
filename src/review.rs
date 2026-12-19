//! One selected uninstall entry, in memory. Never infer an executable or package ID.
use crate::{LocalInventory, Result};
use serde::Serialize;
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
pub struct Reviews(Arc<Mutex<State>>);
#[derive(Default)]
struct State {
    serial: u32,
    book: Book,
    pending: Option<Watch>,
}

#[derive(Default)]
pub(crate) struct Book {
    rows: Vec<Record>,
    #[cfg(any(windows, test))]
    bytes: usize,
    incomplete: bool,
    uncertain_path: bool,
}
#[derive(Clone, PartialEq)]
struct Record {
    key: String,
    name: String,
    version: String,
    path: String,
    visible: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Identity(u32, u64, u64);
struct Watch {
    row: Record,
    identity: Identity,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalReport {
    #[serde(flatten)]
    inventory: LocalInventory,
    batch: u32,
    comparison: Option<Comparison>,
}
#[derive(Serialize)]
struct Comparison {
    name: String,
    outcome: &'static str,
    path: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    path: String,
    can_compare: bool,
}

// Book::record has already removed a single optional trailing separator.
fn directory(path: &str) -> Option<&str> {
    if path.len() > 240
        || !path.as_bytes().first()?.is_ascii_alphabetic()
        || !path.get(1..)?.starts_with(":\\")
    {
        return None;
    }
    let mut parts = path[3..].split('\\');
    let root = parts.next()?.to_ascii_lowercase();
    if !matches!(
        root.as_str(),
        "program files" | "program files (x86)" | "apps" | "soft"
    ) {
        return None;
    }
    let mut depth = 0;
    for part in parts {
        depth += 1;
        if depth > 6
            || part.is_empty()
            || part.starts_with(['.', ' '])
            || part.ends_with(['.', ' '])
            || !part
                .chars()
                .all(|c| c.is_alphanumeric() || " _-+.()".contains(c))
        {
            return None;
        }
        let fold = part.to_ascii_lowercase();
        if fold.starts_with("windows")
            || matches!(
                fold.as_str(),
                "common files"
                    | "microsoft"
                    | "microsoft shared"
                    | "shared"
                    | "system"
                    | "system32"
                    | "programdata"
                    | "users"
                    | "documents and settings"
                    | "profiles"
                    | "appdata"
                    | "temp"
                    | "desktop"
                    | "downloads"
                    | "documents"
                    | "public"
                    | "default"
            )
        {
            return None;
        }
        let stem = fold.split('.').next()?.trim_end();
        if matches!(stem, "con" | "prn" | "aux" | "nul")
            || (stem.starts_with("com") || stem.starts_with("lpt"))
                && stem.chars().nth(3).is_some_and(char::is_numeric)
        {
            return None;
        }
    }
    (depth > 0).then_some(path)
}

fn overlaps(a: &str, b: &str) -> bool {
    let related = |x: &str, y: &str| {
        x.strip_prefix(y)
            .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with('\\'))
    };
    let a = a.to_lowercase();
    let b = b.to_lowercase();
    related(&a, &b) || related(&b, &a)
}

impl Book {
    #[cfg(windows)]
    pub(crate) fn bad_path(&mut self) {
        self.uncertain_path = true;
    }

    #[cfg(any(windows, test))]
    pub(crate) fn record(
        &mut self,
        key: String,
        name: &str,
        version: &str,
        path: &str,
        visible: bool,
    ) {
        let path = path.strip_suffix('\\').unwrap_or(path);
        let bytes = key.len() + name.len() + version.len() + path.len();
        if self.rows.len() >= 6000 || self.bytes + bytes > 2 * 1024 * 1024 {
            self.incomplete = true;
            return;
        }
        self.bytes += bytes;
        self.rows.push(Record {
            key,
            name: name.trim().to_owned(),
            version: version.trim().to_owned(),
            path: path.into(),
            visible,
        });
    }
    fn unique(&self, name: &str, version: &str) -> Option<&Record> {
        if self.incomplete {
            return None;
        }
        let (n, v) = (name.to_lowercase(), version.to_lowercase());
        let mut iter = self
            .rows
            .iter()
            .filter(|r| r.visible && r.name.to_lowercase() == n && r.version.to_lowercase() == v);
        let row = iter.next()?;
        // Identical views of a shared registry key are the only accepted duplicate.
        (iter.all(|other| other == row) && row.name == name && row.version == version)
            .then_some(row)
    }
    fn exclusive(&self, row: &Record, initial: bool) -> bool {
        let name = row.name.to_lowercase();
        let exact_leaf = row
            .path
            .rsplit('\\')
            .next()
            .is_some_and(|x| x.to_lowercase() == name);
        !self.incomplete
            && !self.uncertain_path
            && exact_leaf
            && name.chars().count() >= 3
            && !self.rows.iter().any(|other| {
                if initial && other == row {
                    return false;
                }
                if other.key == row.key || other.name.to_lowercase() == name {
                    return true;
                }
                if other.path.is_empty() {
                    return false;
                }
                // Ambiguous local aliases and unresolved variables cannot prove non-overlap.
                let p = other.path.trim().trim_matches('"').replace('/', "\\");
                if p.contains('%') || p.starts_with("\\\\?\\") || p.starts_with("\\\\.\\") {
                    return true;
                }
                if !p
                    .get(..2)
                    .is_some_and(|d| d.eq_ignore_ascii_case(&row.path[..2]))
                {
                    return false;
                }
                !p[2..].starts_with('\\')
                    || p.contains("\\\\")
                    || p.contains('~')
                    || p.split('\\')
                        .any(|c| c == ".." || c == "." || c.ends_with([' ', '.']))
                    || overlaps(&row.path, &p)
            })
    }
}

impl State {
    fn inspect(
        &mut self,
        batch: u32,
        name: &str,
        version: &str,
        watch: bool,
        probe: impl Fn(&str) -> Option<Identity>,
    ) -> Result<Details> {
        if self.serial != batch {
            return Err("staleList");
        }
        let row = self.book.unique(name, version).ok_or("noLocation")?;
        let path = directory(&row.path).ok_or("noLocation")?;
        let identity = probe(path).ok_or("noLocation")?;
        let can_compare = self.pending.is_none() && self.book.exclusive(row, true);
        if watch {
            if !can_compare {
                return Err("cannotCompare");
            }
            self.pending = Some(Watch {
                row: row.clone(),
                identity,
            });
        }
        Ok(Details {
            path: path.into(),
            can_compare,
        })
    }
    fn update(
        &mut self,
        inventory: LocalInventory,
        mut book: Book,
        probe: impl Fn(&str) -> Option<Identity>,
    ) -> Result<LocalReport> {
        book.incomplete |= inventory.partial || inventory.truncated;
        self.serial = self.serial.checked_add(1).ok_or("failed")?;
        self.book = book;
        let comparison = self.pending.take().map(|old| {
            let mut result = Comparison {
                name: old.row.name.clone(),
                outcome: "uncertain",
                path: None,
            };
            if self.book.incomplete || inventory.items.is_empty() {
                return result;
            }
            if self.book.rows.iter().any(|r| {
                r.key == old.row.key || r.name.to_lowercase() == old.row.name.to_lowercase()
            }) {
                result.outcome = "stillListed";
            } else if self.book.exclusive(&old.row, false)
                && probe(&old.row.path) == Some(old.identity)
            {
                result.outcome = "possibleLeftover";
                result.path = Some(old.row.path);
            }
            result
        });
        Ok(LocalReport {
            inventory,
            batch: self.serial,
            comparison,
        })
    }
}

impl Reviews {
    pub fn refresh(&self) -> Result<LocalReport> {
        let mut state = self.0.try_lock().map_err(|_| "failed")?;
        #[cfg(windows)]
        let (inventory, book) = crate::local::read_for_review();
        #[cfg(not(windows))]
        let (inventory, book) = (crate::local_inventory()?, Book::default());
        state.update(inventory, book, inspect_directory)
    }
    pub fn details(
        &self,
        batch: u32,
        name: String,
        version: String,
        watch: bool,
    ) -> Result<Details> {
        self.0.try_lock().map_err(|_| "failed")?.inspect(
            batch,
            &name,
            &version,
            watch,
            inspect_directory,
        )
    }
    pub fn forget(&self) -> Result<()> {
        self.0.try_lock().map_err(|_| "failed")?.pending = None;
        Ok(())
    }
}

#[cfg(not(windows))]
fn inspect_directory(_: &str) -> Option<Identity> {
    None
}

#[cfg(windows)]
fn inspect_directory(path: &str) -> Option<Identity> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, QueryDosDeviceW};
    let mut device = [0u16; 1024];
    let drive = [path.as_bytes()[0] as u16, 58, 0];
    let root = [drive[0], 58, 92, 0];
    // SAFETY: Both terminated strings and the writable array live for the calls.
    if unsafe { QueryDosDeviceW(drive.as_ptr(), device.as_mut_ptr(), device.len() as u32) } == 0 {
        return None;
    }
    let name = String::from_utf16(&device[..device.iter().position(|&x| x == 0)?]).ok()?;
    let number = name.strip_prefix(r"\Device\HarddiskVolume")?;
    if number.is_empty()
        || !number.bytes().all(|c| c.is_ascii_digit())
        || unsafe { GetDriveTypeW(root.as_ptr()) } != 3
    {
        return None;
    }
    identity(path)
}

#[cfg(windows)]
fn identity(path: &str) -> Option<Identity> {
    use std::{
        fs::OpenOptions,
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        path::Path,
    };
    use windows_sys::Win32::Storage::FileSystem::*;
    let mut parents = Vec::new();
    let mut leaf = None;
    for dir in Path::new(path)
        .ancestors()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let handle = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(dir)
            .ok()?;
        let mut data = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: The directory handle stays live and data is writable.
        if unsafe { GetFileInformationByHandle(handle.as_raw_handle(), &mut data) } == 0
            || data.dwFileAttributes
                & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE)
                != FILE_ATTRIBUTE_DIRECTORY
        {
            return None;
        }
        let index = (u64::from(data.nFileIndexHigh) << 32) | u64::from(data.nFileIndexLow);
        if index == 0 {
            return None;
        }
        let created = (u64::from(data.ftCreationTime.dwHighDateTime) << 32)
            | u64::from(data.ftCreationTime.dwLowDateTime);
        leaf = Some(Identity(data.dwVolumeSerialNumber, index, created));
        parents.push(handle);
    }
    leaf
}

#[cfg(test)]
mod tests {
    use super::*;
    const FOLDER: &str = r"D:\soft\Example";
    fn probe(_: &str) -> Option<Identity> {
        Some(Identity(123, 456, 789))
    }
    fn inventory() -> LocalInventory {
        let mut inv = LocalInventory::default();
        inv.items.push(crate::LocalItem {
            name: "Another".into(),
            version: "1".into(),
        });
        inv
    }
    fn fixture() -> Book {
        let mut book = Book::default();
        book.record("hkcu:fixture".into(), "Example", "1", FOLDER, true);
        book
    }
    fn prepare(book: Book) -> State {
        let mut state = State::default();
        state
            .update(inventory(), book, |_| panic!("no startup path probe"))
            .unwrap();
        state
    }
    fn watching() -> State {
        let mut state = prepare(fixture());
        state.inspect(1, "Example", "1", true, probe).unwrap();
        state
    }
    #[test]
    fn strict_path_scope() {
        for bad in [
            r"",
            r"\\host\share\app",
            r"C:\",
            r"D:\soft",
            r"D:\soft\",
            r"D:\Windows\system32",
            r"C:\Users\person\app",
            r"D:\soft\Users\Test",
            r"D:\soft\Documents",
            r"D:\soft\app.",
            r"D:\soft\app ",
            r"D:\soft\..\Windows",
            r"C:\Program Files\Common Files\lib",
            r"D:\soft\WindowsApps\app",
            r"D:\soft\%ProgramFiles%",
            r"D:\soft\PRN.txt",
            r"Z:\apps\COM2",
            r"D:\soft\Foo:bar",
            r"D:\soft\Example.exe /S",
            r"D:\soft\run & del",
            r"D:\soft\Foo~1",
            r"\\?\D:\soft\App",
            "D:\\soft\\a\u{202e}b",
            "C:\\Apps\\a\0b",
            "D:relative",
        ] {
            assert_eq!(directory(bad), None, "{bad:?}");
        }
        for path in [
            FOLDER,
            r"C:\Program Files (x86)\Example 1.0",
            r"D:\Apps\示例软件",
        ] {
            assert_eq!(directory(path), Some(path));
        }
    }
    #[test]
    fn only_one_trailing_separator_is_accepted() {
        for (path, valid) in [(r"D:\soft\Example\", true), (r"D:\soft\Example\\", false)] {
            let mut book = Book::default();
            book.record("id".into(), "Example", "1", path, true);
            let result = prepare(book).inspect(1, "Example", "1", false, probe);
            assert_eq!(result.is_ok(), valid);
            if let Ok(details) = result {
                assert_eq!(details.path, FOLDER);
                assert!(details.can_compare);
            }
        }
    }
    #[test]
    fn never_trust_a_path_from_a_caller() {
        let mut state = prepare(fixture());
        for (batch, name, version) in [(0, "Example", "1"), (1, FOLDER, "1"), (1, "Example", "2")] {
            assert!(state
                .inspect(batch, name, version, true, |_| panic!())
                .is_err());
        }
        for (other, path) in [
            ("hkcu:fixture", r"C:\Apps\Other"),
            ("hkcu:fixture", ""),
            ("hklm:fixture", FOLDER),
        ] {
            let mut book = fixture();
            book.record(other.into(), "Example", "1", path, true);
            assert!(prepare(book)
                .inspect(1, "Example", "1", false, |_| panic!())
                .is_err());
        }
        let mut book = fixture();
        book.record("hkcu:fixture".into(), "Example", "1", FOLDER, true);
        assert!(prepare(book)
            .inspect(1, "Example", "1", false, probe)
            .is_ok());
        assert!(state.inspect(1, "Example", "1", false, |_| None).is_err());
    }
    #[test]
    fn no_candidate_for_rename_version_upgrade_hidden_owner_or_overlap() {
        for (key, name, path) in [
            ("hkcu:fixture", "Renamed", r"C:\Apps\E"),
            ("new", "EXAMPLE", r"C:\Apps\E"),
            ("new", "Other", FOLDER),
            ("new", "Other", r"D:\SOFT"),
            ("new", "Other", r"D:\SOFT\example\child"),
            ("new", "Other", r"D:\soft\Example\lib"),
            ("new", "Other", r"%APPROOT%\app"),
            ("new", "Other", r"D:\soft\\Example"),
            ("new", "Other", r"D:Example"),
        ] {
            for visible in [true, false] {
                let mut book = Book::default();
                book.record(key.into(), name, "2", path, visible);
                let result = watching()
                    .update(inventory(), book, |_| panic!("blocked owner"))
                    .unwrap()
                    .comparison
                    .unwrap();
                assert_ne!(result.outcome, "possibleLeftover");
                assert!(result.path.is_none());
            }
        }
        let mut shared = fixture();
        shared.record("other".into(), "Service", "", FOLDER, false);
        assert!(
            !prepare(shared)
                .inspect(1, "Example", "1", false, probe)
                .unwrap()
                .can_compare
        );
    }
    #[test]
    fn incomplete_scans_missing_replaced_folders_and_unknown_identity() {
        for flag in 0..3 {
            let mut inv = inventory();
            match flag {
                0 => inv.truncated = true,
                1 => inv.partial = true,
                _ => inv.items.clear(),
            }
            let result = watching()
                .update(inv, Book::default(), |_| panic!())
                .unwrap()
                .comparison
                .unwrap();
            assert_eq!(result.outcome, "uncertain");
            assert!(result.path.is_none());
        }
        for id in [
            None,
            Some(Identity(123, 456, 790)),
            Some(Identity(456, 789, 123)),
        ] {
            let result = watching()
                .update(inventory(), Book::default(), |_| id)
                .unwrap()
                .comparison
                .unwrap();
            assert_eq!(result.outcome, "uncertain");
        }
        let mut inv = inventory();
        inv.partial = true;
        let mut state = State::default();
        state.update(inv, fixture(), probe).unwrap();
        assert!(state
            .inspect(1, "Example", "1", true, |_| panic!())
            .is_err());
    }
    #[test]
    fn positive_is_one_shot_only_and_paths_are_private() {
        let mut state = State::default();
        let first = state.update(inventory(), fixture(), probe).unwrap();
        assert!(!serde_json::to_string(&first).unwrap().contains("Example"));
        state.inspect(1, "Example", "1", true, probe).unwrap();
        assert!(state.inspect(1, "Example", "1", true, probe).is_err());
        let mut fresh = Book::default();
        fresh.record("other".into(), "Example2", "1", r"D:\soft\Example2", true);
        let result = state
            .update(inventory(), fresh, probe)
            .unwrap()
            .comparison
            .unwrap();
        assert_eq!(result.outcome, "possibleLeftover");
        assert_eq!(result.path.as_deref(), Some(FOLDER));
        assert!(state
            .update(inventory(), Book::default(), probe)
            .unwrap()
            .comparison
            .is_none());
    }
    #[test]
    fn bounded_on_demand() {
        let mut book = fixture();
        for i in 0..2999 {
            book.record(
                format!("machine:{i}"),
                &format!("Test {i}"),
                "1",
                &format!(r"C:\Apps\Test {i}"),
                true,
            )
        }
        let bytes = book.bytes;
        let mut state = prepare(book);
        let mut times = Vec::new();
        for _ in 0..31 {
            let start = std::time::Instant::now();
            let answer = state.inspect(1, "Example", "1", false, probe).unwrap();
            assert!(answer.can_compare);
            times.push(start.elapsed().as_micros());
        }
        times.remove(0);
        times.sort();
        println!(
            "3000 rows, metadata_bytes={bytes}, mock_probe_check_us_p95={} max={}",
            times[28], times[29]
        );
        for i in 0..3001 {
            state
                .book
                .record(format!("test:{i}"), "other", "", "", true)
        }
        assert!(state.book.incomplete);
        assert!(state
            .inspect(1, "Example", "1", true, |_| panic!())
            .is_err());
    }
}
#[cfg(all(test, windows))]
#[test]
fn synthetic_directory_identity() {
    use std::{
        env, fs,
        os::windows::fs::symlink_dir,
        time::{SystemTime, UNIX_EPOCH},
    };
    let tmp = env::temp_dir().join(format!(
        "appshelf-fixture-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&tmp).unwrap();
    let path = tmp.join("Example");
    fs::create_dir(&path).unwrap();
    let first = inspect_directory(path.to_str().unwrap()).unwrap();
    assert_eq!(inspect_directory(path.to_str().unwrap()), Some(first));
    let moved = tmp.join("Old");
    fs::rename(&path, &moved).unwrap();
    assert_eq!(inspect_directory(path.to_str().unwrap()), None);
    fs::create_dir(&path).unwrap();
    assert_ne!(inspect_directory(path.to_str().unwrap()).unwrap(), first);
    let link = tmp.join("Alias");
    match symlink_dir(&path, &link) {
        Ok(()) => {
            assert_eq!(inspect_directory(link.to_str().unwrap()), None);
            fs::remove_dir(&link).unwrap();
            println!("reparse rejected");
        }
        Err(e) => println!("symlink not exercised: {:?}", e.raw_os_error()),
    }
    fs::remove_dir(path).unwrap();
    fs::remove_dir(moved).unwrap();
    fs::remove_dir(tmp).unwrap();
}
