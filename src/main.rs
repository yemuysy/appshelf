#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod versions;
use appshelf::{Inventory, Manifest, Options, Result};
use std::sync::Mutex;

#[derive(Default)]
struct Session {
    installed: Option<Manifest>,
    plan: Option<Manifest>,
}

async fn background<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| "failed")?
}
#[tauri::command]
async fn scan(session: tauri::State<'_, Mutex<Session>>) -> Result<Inventory> {
    let result = background(appshelf::inventory).await?;
    session.lock().map_err(|_| "failed")?.installed = Some(result.manifest.clone());
    Ok(result)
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
async fn install(id: String, session: tauri::State<'_, Mutex<Session>>) -> Result<i64> {
    {
        let s = session.lock().map_err(|_| "failed")?;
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
    }
    let pkg = id.clone();
    let code = background(move || appshelf::install_one(&pkg)).await?;
    if code == 0 {
        let mut s = session.lock().map_err(|_| "failed")?;
        if let Some(m) = &mut s.installed {
            m.packages.push(appshelf::Package {
                id,
                version: String::new(),
            });
        }
    }
    Ok(code)
}
#[tauri::command]
async fn preferences(
    app: String,
    updates: Options,
    session: tauri::State<'_, Mutex<Session>>,
) -> Result<()> {
    {
        let s = session.lock().map_err(|_| "failed")?;
        let plan = s.plan.as_ref().ok_or("invalid")?;
        if updates
            .iter()
            .any(|(k, v)| plan.preferences.get(k) != Some(v))
        {
            return Err("invalid");
        }
    }
    background(move || appshelf::apply(&app, &updates)).await
}
fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(Session::default()))
        .invoke_handler(tauri::generate_handler![
            versions::portable_list,
            versions::portable_check,
            versions::portable_task,
            versions::release_info,
            versions::release_task,
            scan,
            save,
            load,
            install,
            preferences
        ])
        .run(tauri::generate_context!())
        .expect("AppShelf failed to start / 软件管家启动失败");
}
