#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bindings;
mod config;
mod gpupref;
mod hardware;
mod pcsetup;
mod process;
mod runtimes;
mod settings;
mod updater;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use config::{Config, LaunchOptions, validate_path};
use serde::Serialize;
use settings::Values;
use tauri::{AppHandle, Manager, State, WindowEvent, async_runtime};

#[derive(Clone)]
struct Launcher {
    base: PathBuf,
    operations: Arc<Mutex<()>>,
    settings_io: Arc<Mutex<()>>,
    runner: process::Runner,
}

type Reply<T> = std::result::Result<T, String>;

fn reply<T>(result: Result<T>) -> Reply<T> {
    result.map_err(|error| format!("{error:#}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    app_version: String,
    config: Config,
    config_path: PathBuf,
    default_launch: LaunchOptions,
    definitions: Vec<settings::Definition>,
    notice: Option<String>,
}

#[tauri::command]
fn bootstrap(state: State<'_, Launcher>) -> Bootstrap {
    let (config, notice) = match Config::load(&state.base) {
        Ok(config) => (config, None),
        Err(error) => (Config::initial(&state.base), Some(format!("{error:#}"))),
    };
    Bootstrap {
        app_version: updater::CURRENT_VERSION.to_owned(),
        config,
        config_path: state.base.join("launcher-config.json"),
        default_launch: LaunchOptions::default(),
        definitions: settings::definitions(),
        notice,
    }
}

#[tauri::command]
fn hardware_info() -> hardware::Hardware {
    hardware::detect()
}

#[tauri::command]
fn check_path(key: String, path: PathBuf) -> Reply<()> {
    reply(validate_path(&key, &path))
}

#[tauri::command]
fn save_config(state: State<'_, Launcher>, config: Config) -> Reply<()> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config.save(&state.base))
}

#[tauri::command]
fn load_settings(state: State<'_, Launcher>, data_dir: PathBuf) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::load(&dir)))
}

#[tauri::command]
fn save_settings(state: State<'_, Launcher>, data_dir: PathBuf, changes: Values) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::save(&dir, &changes)))
}

#[tauri::command]
fn load_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::load(&target))
}

#[tauri::command]
fn save_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
    bindings: bindings::Bindings,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings))
}

#[tauri::command]
fn reset_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings::Bindings::default()))
}

#[tauri::command]
fn start_process(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
    kind: process::Kind,
    changes: Values,
) -> Reply<()> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| "Runtime installation is in progress".to_owned())?;
    let _settings = state.settings_io.lock().unwrap();
    reply(state.runner.start(app, &state.base, config, kind, changes))
}

#[tauri::command]
fn stop_process(state: State<'_, Launcher>) -> Reply<()> {
    reply(state.runner.stop())
}

#[tauri::command]
async fn runtime_status(larp_exe: PathBuf) -> Reply<Vec<runtimes::Status>> {
    async_runtime::spawn_blocking(move || {
        let root = process::runtime_dir(&larp_exe).ok();
        runtimes::list(root.as_deref())
    })
    .await
    .map_err(|error| error.to_string())
}

fn runtime_operation(
    state: &Launcher,
    exe: &Path,
    action: impl FnOnce(&Path) -> Result<()>,
) -> Result<Vec<runtimes::Status>> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("An installation is already in progress"))?;
    ensure!(
        !state.runner.busy(),
        "Stop the current LARP operation before installing runtimes"
    );
    let root = process::runtime_dir(exe)?;
    action(&root)?;
    Ok(runtimes::list(Some(&root)))
}

#[tauri::command]
async fn install_runtimes(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: Option<String>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::install(&app, root, id.as_deref())
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_runtime(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: String,
    files: Vec<PathBuf>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::import(&app, root, &id, &files)
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn check_update() -> Reply<updater::UpdateInfo> {
    async_runtime::spawn_blocking(|| reply(updater::check()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
) -> Reply<updater::UpdateInfo> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply((|| {
            let _operation = state
                .operations
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Another installation or update is already in progress"))?;
            ensure!(
                !state.runner.busy(),
                "Stop VODKA before installing an update"
            );
            updater::install_and_restart(&app, &state.base, &larp_exe)
        })())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Community links the launcher may open. Only these fixed URLs are accepted.
const COMMUNITY_LINKS: &[(&str, &str)] = &[
    ("fluxer", "https://fluxer.gg/KWtkSeP9"),
    ("kofi", "https://ko-fi.com/skuza"),
    ("larpcity-releases", "https://github.com/larpcity/larp/releases"),
    ("nvidia-driver", "https://www.nvidia.com/en-us/geforce/drivers/"),
];

/// The folder `vodka.exe` runs from (its runtimes, the MFG ini), or the
/// launcher's own folder when vodka.exe is not chosen yet.
fn runtime_root(state: &Launcher, config: &Config) -> PathBuf {
    process::runtime_dir(&config.paths.larp_exe).unwrap_or_else(|_| state.base.clone())
}

#[tauri::command]
async fn pc_checks(state: State<'_, Launcher>, config: Config, console: String, texture: String) -> Reply<Vec<pcsetup::Check>> {
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || pcsetup::run_checks(&config, &root, &console, &texture))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn pc_fix(state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let root = runtime_root(&state, &config);
    let result = async_runtime::spawn_blocking(move || pcsetup::apply(&id, &config, &root))
        .await
        .map_err(|error| error.to_string())?;
    reply(result)
}

#[tauri::command]
fn find_saves(data_dir: PathBuf, extra: Option<PathBuf>) -> Vec<pcsetup::SaveSource> {
    pcsetup::find_saves(&data_dir, extra.as_deref())
}

#[tauri::command]
fn import_saves(state: State<'_, Launcher>, source: PathBuf, data_dir: PathBuf) -> Reply<String> {
    let _settings = state.settings_io.lock().unwrap();
    reply(pcsetup::import_saves(&source, &data_dir))
}

#[tauri::command]
fn open_link(name: String) -> Reply<()> {
    reply((|| {
        let url = COMMUNITY_LINKS
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, url)| *url)
            .context("Unknown link")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(url)
            .spawn()
            .context("Opening the link in your browser")?;
        Ok(())
    })())
}

#[tauri::command]
fn open_logs(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let logs = state.base.join("logs");
        fs::create_dir_all(&logs).context("Creating the logs folder")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(logs)
            .spawn()
            .context("Opening the logs folder")?;
        Ok(())
    })())
}

/// The build's identity (`build.rs`), kept in the executable as
/// `VODKA-BUILD-ID:<id>;` for scripts/build-release.ps1 to check.
#[used]
static BUILD_ID: &str = concat!("VODKA-BUILD-ID:", env!("VODKA_BUILD_ID"), ";");

const LOCAL_DATA_FOLDER: &str = "apexlauncher";
const LEGACY_APPDATA_DIRS: &[&str] = &["com.kevin.apexlauncher"];

fn dir_is_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".write-test-{}", std::process::id()));
    match fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(probe);
            true
        }
        Err(_) => false,
    }
}

fn choose_base(exe_dir: Option<&Path>, fallback_app_dir: PathBuf) -> PathBuf {
    if let Some(dir) = exe_dir {
        if dir.join("launcher-config.json").is_file() {
            return dir.to_path_buf();
        }
        if !config::is_in_source_tree(dir) {
            let local_data = dir.join(LOCAL_DATA_FOLDER);
            if dir_is_writable(&local_data) {
                return local_data;
            }
        }
    }
    fallback_app_dir
}

fn copy_path_all(src: &Path, dst: &Path) -> Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_path_all(&entry.path(), &dst.join(entry.file_name()))?;
        }
        return Ok(());
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dst)?;
    Ok(())
}

fn move_entry(src: &Path, dst: &Path) -> Result<()> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_path_all(src, dst)?;
    if src.is_dir() {
        fs::remove_dir_all(src)?;
    } else {
        fs::remove_file(src)?;
    }
    Ok(())
}

fn rewrite_legacy_config_paths(base: &Path, legacy: &Path) {
    let Ok(mut cfg) = Config::load(base) else {
        return;
    };
    let mut changed = false;
    if cfg.paths.data_dir.starts_with(legacy) {
        cfg.paths.data_dir = base.join("data");
        changed = true;
    }
    if cfg.paths.cache_dir.starts_with(legacy) {
        cfg.paths.cache_dir = base.join("cache");
        changed = true;
    }
    if changed {
        let _ = cfg.save(base);
    }
}

fn migrate_legacy_dir(base: &Path, legacy: &Path) {
    const ITEMS: &[&str] = &["launcher-config.json", "data", "cache", "logs"];
    if base == legacy || !legacy.is_dir() {
        return;
    }
    if base.join("launcher-config.json").exists() || base.join("data").exists() {
        rewrite_legacy_config_paths(base, legacy);
        return;
    }
    if !ITEMS.iter().any(|name| legacy.join(name).exists()) {
        return;
    }
    if fs::create_dir_all(base).is_err() {
        return;
    }
    let mut all_ok = true;
    for name in ITEMS {
        let src = legacy.join(name);
        let dst = base.join(name);
        if src.exists() && !dst.exists() && move_entry(&src, &dst).is_err() {
            all_ok = false;
        }
    }
    rewrite_legacy_config_paths(base, legacy);
    if all_ok {
        let only_webview = fs::read_dir(legacy).ok().is_some_and(|entries| {
            entries.flatten().all(|entry| entry.file_name() == "webview")
        });
        if only_webview {
            let _ = fs::remove_dir_all(legacy.join("webview"));
        }
        let _ = fs::remove_dir(legacy);
    }
}

fn legacy_appdata_candidates(fallback_app_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        for dir in LEGACY_APPDATA_DIRS {
            out.push(appdata.join(dir));
        }
    }
    if !out.iter().any(|p| p == fallback_app_dir) {
        out.push(fallback_app_dir.to_path_buf());
    }
    out
}

fn main() {
    std::hint::black_box(BUILD_ID);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            updater::cleanup_old_launcher();
            let exe_dir = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_owned));
            let fallback_app_dir = app.path().app_config_dir()?;
            let base = choose_base(exe_dir.as_deref(), fallback_app_dir.clone());
            for legacy in legacy_appdata_candidates(&fallback_app_dir) {
                migrate_legacy_dir(&base, &legacy);
            }
            let webview_data = base.join("webview");
            fs::create_dir_all(&webview_data)?;
            app.manage(Launcher {
                base,
                operations: Arc::default(),
                settings_io: Arc::default(),
                runner: process::Runner::default(),
            });
            let window = &app.config().app.windows[0];
            tauri::WebviewWindowBuilder::from_config(app, window)?
                .data_directory(webview_data)
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. }) {
                let _ = window.state::<Launcher>().runner.stop();
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            hardware_info,
            check_path,
            save_config,
            load_settings,
            save_settings,
            load_bindings,
            save_bindings,
            reset_bindings,
            start_process,
            stop_process,
            runtime_status,
            install_runtimes,
            import_runtime,
            check_update,
            install_update,
            open_logs,
            open_link,
            pc_checks,
            pc_fix,
            find_saves,
            import_saves,
        ])
        .run(tauri::generate_context!())
        .expect("LARP Launcher failed to start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choose_base_uses_subfolder_next_to_launcher_exe() {
        let dir = tempfile::tempdir().unwrap();
        let fallback = tempfile::tempdir().unwrap();
        let chosen = choose_base(Some(dir.path()), fallback.path().to_path_buf());
        assert_eq!(chosen, dir.path().join(LOCAL_DATA_FOLDER));
        assert!(chosen.is_dir());
    }

    #[test]
    fn choose_base_preserves_legacy_root_portable_config() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("launcher-config.json"), b"{}").unwrap();
        let fallback = tempfile::tempdir().unwrap();
        assert_eq!(
            choose_base(Some(dir.path()), fallback.path().to_path_buf()),
            dir.path()
        );
    }

    #[test]
    fn choose_base_falls_back_inside_source_tree() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join(".larp-root"), b"").unwrap();
        let nested = root.path().join("target").join("release");
        fs::create_dir_all(&nested).unwrap();
        let fallback = tempfile::tempdir().unwrap();
        assert_eq!(
            choose_base(Some(&nested), fallback.path().to_path_buf()),
            fallback.path()
        );
    }

    #[test]
    fn migrate_legacy_dir_moves_data_and_updates_paths() {
        let legacy_root = tempfile::tempdir().unwrap();
        let legacy = legacy_root.path().join("com.kevin.apexlauncher");
        fs::create_dir_all(legacy.join("data").join("7952987A")).unwrap();
        fs::create_dir_all(legacy.join("cache")).unwrap();
        fs::create_dir_all(legacy.join("logs")).unwrap();
        fs::create_dir_all(legacy.join("webview")).unwrap();
        fs::write(legacy.join("data").join("7952987A").join("settings.ini"), b"vsync = off\n").unwrap();
        fs::write(legacy.join("cache").join("test.bin"), b"abc").unwrap();
        fs::write(legacy.join("logs").join("launcher.log"), b"ok").unwrap();
        fs::write(legacy.join("webview").join("lockfile"), b"x").unwrap();

        let mut cfg = Config::default();
        cfg.paths.data_dir = legacy.join("data");
        cfg.paths.cache_dir = legacy.join("cache");
        cfg.save(&legacy).unwrap();

        let base_root = tempfile::tempdir().unwrap();
        let base = base_root.path().join(LOCAL_DATA_FOLDER);
        migrate_legacy_dir(&base, &legacy);

        assert!(base.join("data").join("7952987A").join("settings.ini").is_file());
        assert!(base.join("cache").join("test.bin").is_file());
        assert!(base.join("logs").join("launcher.log").is_file());
        let migrated = Config::load(&base).unwrap();
        assert_eq!(migrated.paths.data_dir, base.join("data"));
        assert_eq!(migrated.paths.cache_dir, base.join("cache"));
        assert!(!legacy.exists());
    }
}
