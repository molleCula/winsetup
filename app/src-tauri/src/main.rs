#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const DEFAULT_LIST: &str = include_str!("../programs.default.json");
#[cfg(not(windows))]
const DEFAULT_LIST: &str = include_str!("../programs.linux.json");
/// Кладётся в экспорт, чтобы нейросеть сразу понимала формат файла.
#[cfg(windows)]
const AI_INSTRUCTIONS: &str = include_str!("../ai-instructions.json");
#[cfg(not(windows))]
const AI_INSTRUCTIONS: &str = include_str!("../ai-instructions.linux.json");

static BUSY: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize, Clone)]
struct Item {
    name: String,
    source: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    group: String,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    asset: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    site: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    note: String,
    /// Только для копирования: приложение команды не запускает.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    command: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Section {
    name: String,
    items: Vec<Item>,
}

#[derive(Serialize)]
struct Found {
    name: String,
    id: String,
    source: String,
}

/// Файлы лежат рядом с .exe, чтобы переносить всё на флешке.
#[cfg(windows)]
fn data_file(name: &str) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe.parent().ok_or("нет папки приложения")?.join(name))
}

/// В Linux файлы лежат рядом с AppImage (тоже можно носить на флешке),
/// а у установленного пакета .deb или .rpm в ~/.config/winsetup.
#[cfg(not(windows))]
fn data_file(name: &str) -> Result<PathBuf, String> {
    let folder = match std::env::var_os("APPIMAGE") {
        Some(image) => PathBuf::from(image).parent().ok_or("нет папки приложения")?.to_path_buf(),
        None => {
            let home = std::env::var_os("HOME").ok_or("не задана домашняя папка")?;
            PathBuf::from(home).join(".config/winsetup")
        }
    };
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(folder.join(name))
}

fn valid_id(source: &str, id: &str) -> bool {
    let plain = |s: &str| {
        !s.is_empty()
            && !s.starts_with('-')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
    };
    match source {
        "region" => id.parse::<u32>().is_ok(),
        "github" => matches!(id.split_once('/'), Some((o, r)) if plain(o) && plain(r)),
        "winget" | "store" | "uninstall" | "onedrive" | "remove" | "flatpak" | "flatpak-remove" => plain(id),
        _ => false,
    }
}

#[tauri::command]
fn load_list() -> Result<Vec<Section>, String> {
    let path = data_file("programs.json")?;
    let text = if path.exists() {
        std::fs::read_to_string(&path).map_err(|e| e.to_string())?
    } else {
        DEFAULT_LIST.to_string()
    };
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Ошибка в programs.json: {e}"))
}

#[tauri::command]
fn save_list(sections: Vec<Section>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&sections).map_err(|e| e.to_string())?;
    std::fs::write(data_file("programs.json")?, text).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_settings() -> serde_json::Value {
    data_file("settings.json")
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

#[tauri::command]
fn save_settings(settings: serde_json::Value) -> Result<(), String> {
    std::fs::write(data_file("settings.json")?, settings.to_string()).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_site(url: String) -> Result<(), String> {
    if !["https://", "http://", "ms-settings:"].iter().any(|p| url.starts_with(p)) {
        return Err("Разрешены только ссылки на сайты".into());
    }
    open_target(url.as_ref())
}

#[cfg(windows)]
fn open_target(target: &std::ffi::OsStr) -> Result<(), String> {
    open::that(target).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn open_target(target: &std::ffi::OsStr) -> Result<(), String> {
    hidden("xdg-open").arg(target).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

/// Копия на случай, если сброс или импорт нажали по ошибке: programs.backup.json.
fn backup(name: &str) -> Result<(), String> {
    let path = data_file(name)?;
    if path.exists() {
        std::fs::copy(&path, path.with_extension("backup.json")).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn reset_list() -> Result<Vec<Section>, String> {
    backup("programs.json")?;
    let path = data_file("programs.json")?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    load_list()
}

/// Всё в одном файле: разделы, программы, тема и картинка фона.
#[derive(Serialize, Deserialize)]
struct Config {
    app: String,
    #[serde(default)]
    instructions: Vec<String>,
    sections: Vec<Section>,
    #[serde(default)]
    settings: serde_json::Value,
}

/// Чужой или испорченный файл не должен попасть в список.
fn parse_config(text: &str) -> Result<Config, String> {
    let mut config: Config = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| "Это не файл настроек этого приложения".to_string())?;
    if config.app != "winsetup" {
        return Err("Это не файл настроек этого приложения".into());
    }
    for item in config.sections.iter().flat_map(|s| &s.items) {
        let ids_ok = match item.source.as_str() {
            "manual" | "command" => true,
            source => !item.ids.is_empty() && item.ids.iter().all(|id| valid_id(source, id)),
        };
        let site_ok = item.site.is_empty()
            || ["https://", "http://", "ms-settings:"].iter().any(|p| item.site.starts_with(p));
        if !ids_ok || !site_ok {
            return Err(format!("В файле неверная карточка: {}", item.name));
        }
    }
    // Картинка только из самого файла, чтобы приложение не ходило за ней в сеть.
    if let Some(image) = config.settings.get("image").and_then(|v| v.as_str()) {
        if !image.is_empty() && !image.starts_with("data:image/") {
            config.settings["image"] = "".into();
        }
    }
    if !config.settings.is_object() {
        config.settings = serde_json::json!({});
    }
    Ok(config)
}

fn config_dialog(window: &tauri::WebviewWindow) -> rfd::FileDialog {
    rfd::FileDialog::new()
        .set_parent(window)
        .add_filter("Настройки (JSON)", &["json"])
}

fn build_config() -> Result<Config, String> {
    Ok(Config {
        app: "winsetup".into(),
        instructions: serde_json::from_str(AI_INSTRUCTIONS).map_err(|e| e.to_string())?,
        sections: load_list()?,
        settings: load_settings(),
    })
}

/// Возвращает путь сохранённого файла или None, если окно закрыли.
#[tauri::command(async)]
fn export_config(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    let config = build_config()?;
    let text = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    let Some(path) = config_dialog(&window).set_file_name("winsetup-config.json").save_file() else {
        return Ok(None);
    };
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command(async)]
fn import_config(window: tauri::WebviewWindow) -> Result<Option<Config>, String> {
    let Some(path) = config_dialog(&window).pick_file() else {
        return Ok(None);
    };
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 20 * 1024 * 1024 {
        return Err("Файл слишком большой".into());
    }
    let config = parse_config(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)?;
    backup("programs.json")?;
    backup("settings.json")?;
    save_list(config.sections.clone())?;
    save_settings(config.settings.clone())?;
    Ok(Some(config))
}

#[cfg(not(windows))]
fn hidden(program: &str) -> Command {
    let mut command = Command::new(program);
    // Библиотеки из AppImage не должны попадать в системные программы.
    if std::env::var_os("APPIMAGE").is_some() {
        command.env_remove("LD_LIBRARY_PATH");
    }
    command
}

#[cfg(windows)]
fn hidden(program: &str) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(not(windows))]
#[tauri::command(async)]
fn search_packages(query: String) -> Result<Vec<Found>, String> {
    let query = query.trim();
    if query.is_empty() || query.starts_with('-') {
        return Ok(Vec::new());
    }
    let out = hidden("flatpak")
        .args(["search", "--columns=name,application", query])
        .output()
        .map_err(|_| NO_FLATPAK.to_string())?;
    Ok(parse_flatpak(&String::from_utf8_lossy(&out.stdout)))
}

/// flatpak выводит колонки через табуляцию.
#[cfg(any(not(windows), test))]
fn parse_flatpak(text: &str) -> Vec<Found> {
    text.lines()
        .filter_map(|line| {
            let (name, id) = line.split_once('\t')?;
            let id = id.trim().to_string();
            (id.contains('.') && valid_id("flatpak", &id)).then(|| Found {
                name: name.trim().to_string(),
                id,
                source: "flatpak".to_string(),
            })
        })
        .take(30)
        .collect()
}

#[cfg(windows)]
#[tauri::command(async)]
fn search_packages(query: String) -> Result<Vec<Found>, String> {
    let query = query.trim();
    if query.is_empty() || query.starts_with('-') {
        return Ok(Vec::new());
    }
    let out = hidden("winget")
        .args(["search", "--query", query, "--accept-source-agreements", "--disable-interactivity"])
        .output()
        .map_err(|e| format!("WinGet не запускается: {e}"))?;
    Ok(parse_search(&String::from_utf8_lossy(&out.stdout)))
}

/// Колонки таблицы берутся из строки заголовка: её слова зависят от языка Windows.
#[cfg(any(windows, test))]
fn parse_search(text: &str) -> Vec<Found> {
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim_end().rsplit('\r').next().unwrap_or(""))
        .collect();
    let Some(sep) = lines.iter().position(|l| l.starts_with("----------")) else {
        return Vec::new();
    };
    if sep == 0 {
        return Vec::new();
    }
    let header: Vec<char> = lines[sep - 1].chars().collect();
    let starts: Vec<usize> = (0..header.len())
        .filter(|&i| !header[i].is_whitespace() && (i == 0 || header[i - 1].is_whitespace()))
        .collect();
    if starts.len() < 3 {
        return Vec::new();
    }
    lines[sep + 1..]
        .iter()
        .filter_map(|line| {
            let chars: Vec<char> = line.chars().collect();
            if chars.len() <= starts[1] {
                return None;
            }
            let id: String = chars[starts[1]..starts[2].min(chars.len())].iter().collect();
            let id = id.trim().to_string();
            let source = if line.ends_with("msstore") { "store" } else { "winget" };
            valid_id(source, &id).then(|| Found {
                name: chars[..starts[1]].iter().collect::<String>().trim().to_string(),
                id,
                source: source.to_string(),
            })
        })
        .collect()
}

fn log(app: &AppHandle, line: &str) {
    let _ = app.emit("log", line);
    if let Ok(path) = data_file("winsetup.log") {
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{line}");
        }
    }
}

/// Запускает программу, передаёт её вывод в окно и возвращает код завершения.
fn run(app: &AppHandle, program: &str, args: &[&str]) -> Result<i32, String> {
    let mut child = hidden(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        // В Linux причины отказа приходят в stderr, их тоже показываем.
        .stderr(if cfg!(windows) { Stdio::null() } else { Stdio::piped() })
        .spawn()
        .map_err(|e| format!("не удалось запустить {program}: {e}"))?;
    let errors = child.stderr.take().map(|err| {
        let app = app.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                log(&app, line.trim());
            }
        })
    });
    if let Some(out) = child.stdout.take() {
        for chunk in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            let text = String::from_utf8_lossy(&chunk);
            let line = text.trim_end().rsplit('\r').next().unwrap_or("").trim();
            // Индикаторы прогресса WinGet пропускаем.
            if line.chars().count() > 2 && !line.contains('█') && !line.contains('▒') {
                log(app, line);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if let Some(errors) = errors {
        let _ = errors.join();
    }
    Ok(status.code().unwrap_or(-1))
}

/// Скрипт onedrive.ps1 с заранее заданными переменными (значения в одинарных кавычках).
#[cfg(windows)]
fn onedrive_script(variables: &[(&str, &str)]) -> String {
    let set: String = variables
        .iter()
        .map(|(name, value)| format!("${name} = '{}'\n", value.replace('\'', "''")))
        .collect();
    set + include_str!("../onedrive.ps1")
}

#[cfg(windows)]
fn powershell(app: &AppHandle, script: &str) -> Result<i32, String> {
    run(app, "powershell", &["-NoProfile", "-NonInteractive", "-Command", script])
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

/// Скачивает файл из последнего релиза, сверяет SHA-256 и открывает обычный установщик.
fn install_from_github(app: &AppHandle, repo: &str, pattern: &str) -> Result<String, String> {
    if pattern.is_empty() {
        return Err("не указано имя файла релиза".into());
    }
    let release: Release = ureq::get(&format!("https://api.github.com/repos/{repo}/releases/latest"))
        .set("User-Agent", "winsetup")
        .call()
        .map_err(|e| format!("GitHub не отвечает: {e}"))?
        .into_json()
        .map_err(|e| e.to_string())?;
    let asset = pick_asset(&release.assets, pattern)
        .ok_or_else(|| format!("в релизе {} нет подходящего файла, скачайте вручную", release.tag_name))?;
    if asset.name.contains(['/', '\\']) {
        return Err("файл релиза не является установщиком".into());
    }
    let expected = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("GitHub не дал контрольную сумму, скачайте вручную")?;

    log(app, &format!("Скачиваю {} ({})", asset.name, release.tag_name));
    let path = download_path(&asset.name)?;
    let mut reader = ureq::get(&asset.browser_download_url)
        .set("User-Agent", "winsetup")
        .call()
        .map_err(|e| e.to_string())?
        .into_reader();
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let actual: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if !actual.eq_ignore_ascii_case(expected) {
        return Err("контрольная сумма не совпала, файл не сохранён".into());
    }
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    let done = open_installer(app, &path)?;
    Ok(format!("{}: {done}", release.tag_name))
}

#[cfg(windows)]
fn pick_asset<'a>(assets: &'a [Asset], pattern: &str) -> Option<&'a Asset> {
    assets.iter().find(|a| {
        let lower = a.name.to_lowercase();
        a.name.ends_with(pattern) && (lower.ends_with(".exe") || lower.ends_with(".msi"))
    })
}

#[cfg(windows)]
fn download_path(name: &str) -> Result<PathBuf, String> {
    let home = std::env::var("USERPROFILE").map_err(|e| e.to_string())?;
    Ok(PathBuf::from(home).join("Downloads").join(name))
}

/// Открываем так же, как двойной щелчок: с окном установщика и запросом UAC.
#[cfg(windows)]
fn open_installer(_app: &AppHandle, path: &std::path::Path) -> Result<&'static str, String> {
    open::that(path).map_err(|e| e.to_string())?;
    Ok("пройдите установку в открывшемся окне")
}

/// Файлы, которые эта система умеет ставить, по порядку предпочтения.
#[cfg(not(windows))]
fn package_kinds() -> Vec<&'static str> {
    let mut kinds = Vec::new();
    if std::path::Path::new("/usr/bin/apt-get").exists() {
        kinds.push(".deb");
    }
    if std::path::Path::new("/usr/bin/dnf").exists() {
        kinds.push(".rpm");
    }
    kinds.push(".appimage");
    kinds
}

/// pattern: окончания имён через запятую, например "amd64.deb,x86_64.rpm".
#[cfg(not(windows))]
fn pick_asset<'a>(assets: &'a [Asset], pattern: &str) -> Option<&'a Asset> {
    package_kinds().iter().find_map(|kind| {
        pattern
            .split(',')
            .map(str::trim)
            .filter(|end| end.to_lowercase().ends_with(kind))
            .find_map(|end| assets.iter().find(|a| a.name.ends_with(end)))
    })
}

#[cfg(not(windows))]
fn download_path(name: &str) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("не задана домашняя папка")?;
    let folder = if name.to_lowercase().ends_with(".appimage") { "Applications" } else { "Downloads" };
    let folder = PathBuf::from(home).join(folder);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(folder.join(name))
}

/// .deb и .rpm ставит системный менеджер пакетов (pkexec спросит пароль),
/// AppImage только делается запускаемым.
#[cfg(not(windows))]
fn open_installer(app: &AppHandle, path: &std::path::Path) -> Result<&'static str, String> {
    use std::os::unix::fs::PermissionsExt;
    let file = path.to_str().ok_or("неподходящее имя файла")?;
    let manager = if file.ends_with(".deb") {
        "apt-get"
    } else if file.ends_with(".rpm") {
        "dnf"
    } else {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        return Ok("AppImage лежит в папке Applications");
    };
    match run(app, "pkexec", &[manager, "install", "-y", file])? {
        0 => Ok("установлено"),
        code => Err(format!("установка не удалась, код {code}")),
    }
}

#[cfg(not(windows))]
const NO_FLATPAK: &str = "Flatpak не установлен: поставьте его командой из раздела «Команды»";

#[cfg(not(windows))]
fn perform(app: &AppHandle, item: &Item, id: &str) -> Result<String, String> {
    if !valid_id(&item.source, id) {
        return Err("неверный ID".into());
    }
    let ok = |args: &[&str], done: &str| match run(app, "flatpak", args)? {
        0 => Ok(done.to_string()),
        code => Err(format!("ошибка, код {code}")),
    };
    let installed = || hidden("flatpak").args(["info", id]).output().map(|o| o.status.success());
    match item.source.as_str() {
        "flatpak" => {
            if installed().map_err(|_| NO_FLATPAK)? {
                return Ok("уже было установлено".into());
            }
            // Всё ставится для текущего пользователя, пароль администратора не нужен.
            ok(&["remote-add", "--user", "--if-not-exists", "flathub", "https://dl.flathub.org/repo/flathub.flatpakrepo"], "")?;
            ok(&["install", "--user", "-y", "--noninteractive", "flathub", id], "установлено")
        }
        "flatpak-remove" => {
            if !installed().map_err(|_| NO_FLATPAK)? {
                return Ok("уже отсутствует".into());
            }
            ok(&["uninstall", "-y", "--noninteractive", id], "удалено")
        }
        "github" => install_from_github(app, id, &item.asset),
        _ => Err("этот тип работает только в Windows".into()),
    }
}

#[cfg(windows)]
fn perform(app: &AppHandle, item: &Item, id: &str) -> Result<String, String> {
    if !valid_id(&item.source, id) {
        return Err("неверный ID".into());
    }
    let fail = |code: i32| Err(format!("ошибка, код 0x{:08X}", code as u32));
    match item.source.as_str() {
        "winget" | "store" => {
            let source = if item.source == "store" { "msstore" } else { "winget" };
            let mut args = vec![
                "install", "--id", id, "--exact", "--source", source, "--no-upgrade",
                "--accept-source-agreements", "--accept-package-agreements", "--disable-interactivity",
            ];
            // Battle.net не ставится без папки и тихого режима не имеет: открывается его окно.
            let folder = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into())
                + r"\Battle.net";
            if id == "Blizzard.BattleNet" {
                args.extend(["--location", folder.as_str()]);
            } else {
                args.push("--silent");
            }
            // У DirectX в WinGet первым идёт пакет для приложений из Store, играм он не помогает.
            // Нужен обычный установщик Microsoft (dxwebsetup), даже если тот пакет уже стоит.
            if id == "Microsoft.DirectX" {
                args.retain(|a| *a != "--no-upgrade");
                args.extend(["--installer-type", "exe", "--force"]);
            }
            let code = run(app, "winget", &args)?;
            match code {
                0 => Ok("установлено".into()),
                -1978335135 | -1978335189 => Ok("уже было установлено".into()),
                -1978334967 | 3010 => Ok("установлено, нужна перезагрузка".into()),
                _ => fail(code),
            }
        }
        "uninstall" => {
            let code = run(app, "winget", &[
                "uninstall", "--id", id, "--exact", "--silent",
                "--accept-source-agreements", "--disable-interactivity",
            ])?;
            match code {
                0 => Ok("удалено".into()),
                -1978335212 => Ok("уже отсутствует".into()),
                _ => fail(code),
            }
        }
        // Свой скрипт: переносит файлы, чтобы после удаления не остался пустой рабочий стол.
        "onedrive" => {
            let folder = data_file("")?;
            let folder = folder.to_string_lossy();
            let set = [("appFolder", folder.trim_end_matches('\\'))];
            match powershell(app, &onedrive_script(&set))? {
                0 => Ok("удалено, файлы перенесены".into()),
                2 => Err("в OneDrive есть файлы только в облаке, ничего не изменено".into()),
                code => Err(format!("не всё получилось, код {code}, подробности выше")),
            }
        }
        // id проверен valid_id, поэтому кавычки и спецсимволы в скрипт не попадут.
        "remove" => match powershell(app, &format!(
            "$ErrorActionPreference='Stop'; try {{ Get-AppxPackage -Name '{id}' | Remove-AppxPackage }} catch {{ exit 1 }}"
        ))? {
            0 => Ok("удалено или уже отсутствовало".into()),
            code => fail(code),
        },
        "region" => match powershell(app, &format!("Set-WinHomeLocation -GeoId {id}"))? {
            0 => Ok("регион изменён".into()),
            code => fail(code),
        },
        "github" => install_from_github(app, id, &item.asset),
        _ => Err("неизвестный тип".into()),
    }
}

#[tauri::command]
fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

/// Возвращает число ошибок. Ошибка одного пакета не останавливает остальные.
#[tauri::command(async)]
fn install(app: AppHandle, items: Vec<Item>) -> Result<usize, String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Установка уже идёт".into());
    }
    STOP.store(false, Ordering::SeqCst);
    let mut errors = 0;
    'all: for (index, item) in items.iter().enumerate() {
        log(&app, &format!("[{}/{}] {}", index + 1, items.len(), item.name));
        if item.source == "manual" {
            match open_site(item.site.clone()) {
                Ok(()) => log(&app, "  открыта страница, завершите вручную"),
                Err(e) => {
                    errors += 1;
                    log(&app, &format!("  ОШИБКА: {e}"));
                }
            }
            continue;
        }
        for id in &item.ids {
            if STOP.load(Ordering::SeqCst) {
                log(&app, "Остановлено пользователем.");
                break 'all;
            }
            match perform(&app, item, id) {
                Ok(result) => log(&app, &format!("  {id}: {result}")),
                Err(e) => {
                    errors += 1;
                    log(&app, &format!("  {id}: ОШИБКА: {e}"));
                }
            }
        }
    }
    BUSY.store(false, Ordering::SeqCst);
    Ok(errors)
}

fn main() {
    // На части видеокарт и в виртуальных машинах WebKitGTK без этого показывает пустое окно.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            load_list, save_list, load_settings, save_settings, open_site, platform, search_packages, install, stop,
            reset_list, export_config, import_config
        ])
        .run(tauri::generate_context!())
        .expect("не удалось запустить приложение");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_list_is_valid() {
        let sections: Vec<Section> = serde_json::from_str(DEFAULT_LIST).unwrap();
        for item in sections.iter().flat_map(|s| &s.items) {
            if item.source != "manual" && item.source != "command" {
                assert!(!item.ids.is_empty(), "{}", item.name);
                assert!(item.ids.iter().all(|id| valid_id(&item.source, id)), "{}", item.name);
            }
        }
    }

    #[test]
    fn parses_winget_table() {
        let text = "Name   Id          Version Source\n---------------------------------\n7-Zip  7zip.7zip   26.0    winget\n";
        let found = parse_search(text);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "7zip.7zip");
    }

    /// Запускает скрипт так же, как приложение, но на поддельном профиле и без удаления OneDrive.
    #[cfg(windows)]
    #[test]
    fn onedrive_files_are_moved() {
        let profile = std::env::temp_dir().join(format!("winsetup-od-{}", std::process::id()));
        let one = profile.join("OneDrive");
        std::fs::create_dir_all(one.join("Рабочий стол")).unwrap();
        std::fs::write(one.join("Рабочий стол").join("a.txt"), "a").unwrap();
        std::fs::write(one.join("b.txt"), "b").unwrap();
        let key = "HKCU:\\Software\\winsetup-test-missing";
        let script = onedrive_script(&[
            ("targetProfile", profile.to_str().unwrap()),
            ("targetOneDrivePaths", one.to_str().unwrap()),
            ("userShellFolders", key),
            ("shellFolders", key),
            ("skipUninstall", "yes"),
        ]);
        let status = hidden("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .status()
            .unwrap();
        assert!(status.success());
        assert!(profile.join("Desktop").join("a.txt").exists());
        assert!(profile.join("Desktop").join("OneDrive files").join("b.txt").exists());
        assert!(!one.exists());
        std::fs::remove_dir_all(profile).unwrap();
    }

    #[test]
    fn linux_list_is_valid() {
        let sections: Vec<Section> = serde_json::from_str(include_str!("../programs.linux.json")).unwrap();
        for item in sections.iter().flat_map(|s| &s.items) {
            if item.source != "manual" && item.source != "command" {
                assert!(!item.ids.is_empty(), "{}", item.name);
                assert!(item.ids.iter().all(|id| valid_id(&item.source, id)), "{}", item.name);
            }
        }
        assert_eq!(parse_flatpak("VLC\torg.videolan.VLC\nNo matches found\n").len(), 1);
    }

    #[test]
    fn checks_imported_config() {
        let ok = r#"{"app":"winsetup","sections":[{"name":"A","items":[{"name":"7-Zip","source":"winget","ids":["7zip.7zip"]}]}],"settings":{"image":"https://example.com/x.png"}}"#;
        let config = parse_config(ok).unwrap();
        assert_eq!(config.sections.len(), 1);
        assert_eq!(config.settings["image"], "");
        assert!(parse_config(&ok.replace("7zip.7zip", "--all")).is_err());
        assert!(parse_config(&ok.replace("winsetup", "other")).is_err());
        assert!(parse_config("[]").is_err());
    }

    #[test]
    fn export_imports_back() {
        let text = serde_json::to_string(&build_config().unwrap()).unwrap();
        let config = parse_config(&text).unwrap();
        assert!(!config.instructions.is_empty());
        assert!(config.sections.iter().any(|s| s.name == "Программы"));
    }

    #[test]
    fn rejects_injection() {
        assert!(!valid_id("remove", "a'; calc; '"));
        assert!(!valid_id("winget", "--all"));
    }
}
