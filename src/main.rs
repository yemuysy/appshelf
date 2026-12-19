#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod versions;
use appshelf::{Inventory, Manifest, Options, Result};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{Manager, WebviewWindow};

enum Work {
    Scan { id: u64, cancel: Arc<AtomicBool> },
    Restore,
}

#[derive(Default)]
struct Session {
    installed: Option<Manifest>,
    plan: Option<Manifest>,
    work: Option<Work>,
    closing: bool,
    cancelled_scan: Option<u64>,
}

impl Session {
    fn begin(&mut self, work: Work) -> Result<()> {
        if self.closing {
            return Err("closing");
        }
        if self.work.is_some() {
            return Err("inProgress");
        }
        if let Work::Scan { id, .. } = &work {
            // The UI keeps its previous selection. Only a completed full scan can
            // authorize another install or settings restore, even after cancellation.
            self.installed = None;
            if self.cancelled_scan.take() == Some(*id) {
                return Err("scanCancelled");
            }
        }
        if matches!(work, Work::Restore) && self.installed.is_none() {
            return Err("scanFailed");
        }
        self.work = Some(work);
        Ok(())
    }
    fn cancel(&mut self, id: u64) {
        match &self.work {
            Some(Work::Scan { id: active, cancel }) if *active == id => {
                cancel.store(true, Ordering::Release)
            }
            // IPC can deliver cancellation before the async scan is scheduled.
            None => self.cancelled_scan = Some(id),
            _ => (),
        }
    }
    fn request_close(&mut self) -> bool {
        self.closing = true;
        if let Some(Work::Scan { cancel, .. }) = &self.work {
            cancel.store(true, Ordering::Release);
        }
        self.work.is_some()
    }
    fn finish(&mut self) -> bool {
        self.work = None;
        self.closing
    }
}

fn close_after_work(window: WebviewWindow, show_result: bool) {
    // Keep the last result visible briefly. No polling or persistent background worker.
    std::thread::spawn(move || {
        if show_result {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        if window.close().is_err() {
            if let Ok(mut s) = window.state::<Mutex<Session>>().lock() {
                s.closing = false;
            }
            let _ = window.eval("window.dispatchEvent(new Event('appshelf-close-failed'))");
        }
    });
}

async fn background<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| "failed")?
}
#[tauri::command]
async fn local_inventory(
    reviews: tauri::State<'_, appshelf::review::Reviews>,
) -> Result<appshelf::review::LocalReport> {
    // Never write registry results into Session::installed.
    let state = reviews.inner().clone();
    background(move || state.refresh()).await
}
#[tauri::command]
async fn location(
    batch: u32,
    name: String,
    version: String,
    watch: bool,
    reviews: tauri::State<'_, appshelf::review::Reviews>,
) -> Result<appshelf::review::Details> {
    let state = reviews.inner().clone();
    background(move || state.details(batch, name, version, watch)).await
}
#[tauri::command]
fn forget_location(reviews: tauri::State<'_, appshelf::review::Reviews>) -> Result<()> {
    reviews.forget()
}
#[tauri::command]
async fn installed_apps(window: WebviewWindow) -> Result<()> {
    if window.label() != "main" {
        return Err("openSettingsError");
    }
    #[cfg(windows)]
    return background(|| {
        use std::ptr::{null, null_mut};
        use windows_sys::{core::w, Win32::UI::Shell::ShellExecuteW};
        // SAFETY: The only handoff is a constant system URI. No user arguments.
        let code = unsafe {
            ShellExecuteW(
                null_mut(),
                w!("open"),
                w!("ms-settings:appsfeatures"),
                null(),
                null(),
                1,
            )
        };
        if code as isize > 32 {
            Ok(())
        } else {
            Err("openSettingsError")
        }
    })
    .await;
    #[cfg(not(windows))]
    Err("openSettingsError")
}

#[tauri::command]
async fn scan(
    id: u64,
    window: WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Result<Inventory> {
    let cancel = Arc::new(AtomicBool::new(false));
    session.lock().map_err(|_| "failed")?.begin(Work::Scan {
        id,
        cancel: cancel.clone(),
    })?;
    let flag = cancel.clone();
    let mut result = background(move || appshelf::inventory_with_cancel(&flag)).await;
    let close = {
        let mut s = session.lock().map_err(|_| "failed")?;
        if cancel.load(Ordering::Acquire) && !matches!(result, Err("scanCleanup")) {
            result = Err("scanCancelled");
        }
        if let Ok(value) = &result {
            s.installed = Some(value.manifest.clone());
        }
        s.finish()
    };
    if close {
        close_after_work(window, matches!(result, Err("scanCleanup")));
    }
    result
}

#[tauri::command]
fn cancel_scan(id: u64, session: tauri::State<'_, Mutex<Session>>) -> Result<()> {
    session.lock().map_err(|_| "failed")?.cancel(id);
    Ok(())
}
#[tauri::command]
async fn save(manifest: Manifest) -> Result<bool> {
    background(move || {
        manifest.check()?;
        let Some(p) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("AppShelf.appshelf.json")
            .save_file()
        else {
            return Ok(false);
        };
        appshelf::save_file(&p, &manifest)?;
        Ok(true)
    })
    .await
}
#[tauri::command]
async fn load(session: tauri::State<'_, Mutex<Session>>) -> Result<Option<Manifest>> {
    let m = background(|| {
        let Some(p) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return Ok(None);
        };
        Ok(Some(appshelf::import_file(&p)?))
    })
    .await?;
    if let Some(ref plan) = m {
        session.lock().map_err(|_| "failed")?.plan = Some(plan.clone());
    }
    Ok(m)
}
#[tauri::command]
async fn install(
    id: String,
    window: WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Result<i64> {
    {
        let mut s = session.lock().map_err(|_| "failed")?;
        if !s
            .plan
            .as_ref()
            .is_some_and(|m| m.packages.iter().any(|p| p.id == id))
        {
            return Err("invalid");
        }
        if s.installed
            .as_ref()
            .ok_or("scanFailed")?
            .packages
            .iter()
            .any(|p| p.id.eq_ignore_ascii_case(&id))
        {
            return Err("already");
        }
        s.begin(Work::Restore)?;
    }
    let pkg = id.clone();
    let code = background(move || appshelf::install_one(&pkg)).await;
    let close = {
        let mut s = session.lock().map_err(|_| "failed")?;
        if code == Ok(0) {
            if let Some(m) = &mut s.installed {
                m.packages.push(appshelf::Package {
                    id,
                    version: String::new(),
                });
            }
        }
        s.finish()
    };
    if close {
        close_after_work(window, true);
    }
    code
}
#[tauri::command]
async fn preferences(
    app: String,
    updates: Options,
    window: WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Result<()> {
    {
        let mut s = session.lock().map_err(|_| "failed")?;
        let plan = s.plan.as_ref().ok_or("invalid")?;
        if updates
            .iter()
            .any(|(k, v)| plan.preferences.get(k) != Some(v))
        {
            return Err("invalid");
        }
        s.begin(Work::Restore)?;
    }
    let result = background(move || appshelf::apply(&app, &updates)).await;
    if session.lock().map_err(|_| "failed")?.finish() {
        close_after_work(window, true);
    }
    result
}
fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(Session::default()))
        .manage(appshelf::review::Reviews::default())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Mutex<Session>>();
                let pending = state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .request_close();
                if pending {
                    api.prevent_close();
                    if let Some(view) = window.get_webview_window(window.label()) {
                        let _ = view.eval("window.dispatchEvent(new Event('appshelf-closing'))");
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            versions::portable_list,
            versions::portable_check,
            versions::portable_task,
            versions::release_info,
            versions::release_task,
            local_inventory,
            location,
            forget_location,
            installed_apps,
            scan,
            cancel_scan,
            save,
            load,
            install,
            preferences
        ])
        .run(tauri::generate_context!())
        .expect("AppShelf failed to start / 软件管家启动失败");
}

#[cfg(test)]
mod lifecycle {
    use super::*;

    #[test]
    fn failed_or_cancelled_scan_revokes_restore_access() {
        let mut s = Session {
            plan: Some(Manifest::default()),
            ..Session::default()
        };
        let scan = |id| Work::Scan {
            id,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        assert_eq!(s.begin(Work::Restore), Err("scanFailed"));
        s.installed = Some(Manifest::default());
        s.begin(scan(1)).unwrap();
        assert!(!s.finish());
        assert!(s.plan.is_some());
        assert_eq!(s.begin(Work::Restore), Err("scanFailed"));
        s.installed = Some(Manifest::default());
        s.cancel(2);
        assert_eq!(s.begin(scan(2)), Err("scanCancelled"));
        assert_eq!(s.begin(Work::Restore), Err("scanFailed"));
        s.begin(scan(3)).unwrap();
        s.installed = Some(Manifest::default());
        assert!(!s.finish());
        s.begin(Work::Restore).unwrap();
    }

    #[test]
    fn pending_close_blocks_the_next_item() {
        let mut s = Session {
            installed: Some(Manifest::default()),
            ..Session::default()
        };
        s.begin(Work::Restore).unwrap();
        assert_eq!(s.begin(Work::Restore), Err("inProgress"));
        assert!(s.request_close());
        assert!(s.request_close());
        assert!(s.finish());
        assert_eq!(s.begin(Work::Restore), Err("closing"));
        assert!(!s.request_close());
    }

    #[test]
    fn scan_cancellation_is_scoped() {
        let mut s = Session::default();
        let flag = Arc::new(AtomicBool::new(false));
        let request = |id| Work::Scan {
            id,
            cancel: flag.clone(),
        };
        s.cancel(1);
        assert_eq!(s.begin(request(1)), Err("scanCancelled"));
        s.begin(request(2)).unwrap();
        s.cancel(1);
        assert!(!flag.load(Ordering::Acquire));
        s.cancel(2);
        assert!(flag.load(Ordering::Acquire));
        assert!(!s.finish());
        flag.store(false, Ordering::Release);
        s.begin(request(3)).unwrap();
        assert!(s.request_close());
        assert!(flag.load(Ordering::Acquire));
        assert!(s.finish());
    }
}
