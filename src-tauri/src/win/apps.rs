use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use winreg::enums::*;
use winreg::{HKEY, RegKey};

use super::error::{AppError, AppResult};
use super::i18n::{t, tr};
use super::processes;
use super::types::{CleanupReport, InstalledApp, Leftover};

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let var = &after[..end];
            if let Ok(val) = std::env::var(var) {
                out.push_str(&val);
            } else {
                out.push('%');
                out.push_str(var);
                out.push('%');
            }
            rest = &after[end + 1..];
        } else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn parse_icon_path(display_icon: &str) -> String {
    let s = display_icon.trim();
    if s.is_empty() {
        return String::new();
    }
    let first = s.split(',').next().unwrap_or("");
    let p = first.trim().trim_matches('"');
    if p.is_empty() || !p.to_lowercase().ends_with(".ico") && !Path::new(&expand_env(p)).exists() {
        return expand_env(p);
    }
    expand_env(p)
}

fn collect_from_key(
    root: &RegKey,
    flags: u32,
    hive: &str,
    hint: &str,
    out: &mut Vec<InstalledApp>,
) {
    let Ok(key) = root.open_subkey_with_flags(UNINSTALL_KEY, flags) else {
        return;
    };
    for sub_name in key.enum_keys().flatten() {
        let Ok(sub) = key.open_subkey_with_flags(&sub_name, flags) else {
            continue;
        };
        let name: String = match sub.get_value("DisplayName") {
            Ok(v) => v,
            Err(_) => continue,
        };
        let name = name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        let system_component: u32 = sub.get_value("SystemComponent").unwrap_or(0);
        if system_component == 1 {
            continue;
        }
        let parent: String = sub.get_value("ParentKeyName").unwrap_or_default();
        if !parent.trim().is_empty() {
            continue;
        }
        let release_type: String = sub.get_value("ReleaseType").unwrap_or_default();
        let rt = release_type.to_lowercase();
        if rt.contains("update") || rt.contains("hotfix") || rt.contains("security") {
            continue;
        }
        let publisher: String = sub.get_value("Publisher").unwrap_or_default();
        let version: String = sub.get_value("DisplayVersion").unwrap_or_default();
        let install_location: String = sub.get_value("InstallLocation").unwrap_or_default();
        let uninstall_string: String = sub.get_value("UninstallString").unwrap_or_default();
        let quiet_uninstall_string: String =
            sub.get_value("QuietUninstallString").unwrap_or_default();
        let windows_installer: u32 = sub.get_value("WindowsInstaller").unwrap_or(0);
        let estimated_size: u32 = sub.get_value("EstimatedSize").unwrap_or(0);
        let install_date: String = sub.get_value("InstallDate").unwrap_or_default();
        let display_icon: String = sub.get_value("DisplayIcon").unwrap_or_default();
        let icon_path = parse_icon_path(&display_icon);
        let location = expand_env(install_location.trim().trim_matches('"'));
        out.push(InstalledApp {
            hive: hive.to_string(),
            key_id: sub_name,
            name,
            publisher: publisher.trim().to_string(),
            version: version.trim().to_string(),
            install_location: location,
            uninstall_string: uninstall_string.trim().to_string(),
            quiet_uninstall_string: quiet_uninstall_string.trim().to_string(),
            windows_installer: windows_installer == 1,
            size_bytes: estimated_size as u64 * 1024,
            install_date: install_date.trim().to_string(),
            icon_path,
            location_hint: hint.to_string(),
        });
    }
}

pub fn list_apps() -> Vec<InstalledApp> {
    let mut out = Vec::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    collect_from_key(
        &hklm,
        KEY_READ | KEY_WOW64_64KEY,
        "HKLM64",
        t("Все пользователи · 64 бит", "All users · 64-bit"),
        &mut out,
    );
    collect_from_key(
        &hklm,
        KEY_READ | KEY_WOW64_32KEY,
        "HKLM32",
        t("Все пользователи · 32 бит", "All users · 32-bit"),
        &mut out,
    );
    collect_from_key(
        &hkcu,
        KEY_READ | KEY_WOW64_64KEY,
        "HKCU",
        t("Текущий пользователь", "Current user"),
        &mut out,
    );
    let mut seen: HashSet<(String, String)> = HashSet::new();
    out.retain(|a| seen.insert((a.name.to_lowercase(), a.version.to_lowercase())));
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

fn hive_params(hive: &str) -> Option<(HKEY, u32)> {
    match hive {
        "HKLM64" | "HKLM" => Some((HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY)),
        "HKLM32" => Some((HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY)),
        "HKCU" => Some((HKEY_CURRENT_USER, KEY_WOW64_64KEY)),
        _ => None,
    }
}

fn open_uninstall_subkey(hive: &str, key_id: &str) -> AppResult<RegKey> {
    if key_id.is_empty() || key_id.contains('\\') || key_id.contains('\0') {
        return Err(AppError::invalid(tr(
            "Некорректный идентификатор приложения.",
            "Invalid application identifier.",
        )));
    }
    let (root_id, view) = hive_params(hive).ok_or_else(|| {
        AppError::invalid(tr("Неизвестный раздел реестра.", "Unknown registry hive."))
    })?;
    let root = RegKey::predef(root_id);
    let key = root
        .open_subkey_with_flags(UNINSTALL_KEY, KEY_READ | view)
        .map_err(|e| {
            AppError::io(tr(
                &format!("Не удалось открыть список установленных программ: {}", e),
                &format!("Failed to open the installed programs list: {}", e),
            ))
        })?;
    key.open_subkey_with_flags(key_id, KEY_READ | view).map_err(|_| {
        AppError::not_found(tr(
            "Приложение не найдено в списке установленных (возможно, уже удалено).",
            "The application was not found in the installed list (it may have already been removed).",
        ))
    })
}

fn split_args(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in s.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args
}

fn split_command(cmd: &str) -> (String, Vec<String>) {
    let cmd = cmd.trim();
    let (exe, rest) = if let Some(stripped) = cmd.strip_prefix('"') {
        if let Some(i) = stripped.find('"') {
            (stripped[..i].to_string(), stripped[i + 1..].trim())
        } else {
            (stripped.to_string(), "")
        }
    } else {
        let lower = cmd.to_lowercase();
        if let Some(idx) = lower.find(".exe") {
            let end = idx + 4;
            (cmd[..end].to_string(), cmd[end..].trim())
        } else if let Some(sp) = cmd.find(char::is_whitespace) {
            (cmd[..sp].to_string(), cmd[sp..].trim())
        } else {
            (cmd.to_string(), "")
        }
    };
    (exe.trim().to_string(), split_args(rest))
}

fn sibling_matches(raws: &[processes::RawProc], tracked: &HashSet<u32>) -> Vec<u32> {
    raws.iter()
        .filter(|r| tracked.contains(&r.pid) && r.pid > 4)
        .map(|r| r.pid)
        .collect()
}

fn wait_for_descendants(root_pid: u32, deadline: Instant) {
    let mut tracked: HashSet<u32> = HashSet::new();
    tracked.insert(root_pid);
    loop {
        let raws = processes::raw_list();
        let mut changed = true;
        while changed {
            changed = false;
            for r in &raws {
                if tracked.contains(&r.parent_pid) && !tracked.contains(&r.pid) && r.pid > 4 {
                    tracked.insert(r.pid);
                    changed = true;
                }
            }
        }
        let alive = sibling_matches(&raws, &tracked);
        if alive.is_empty() {
            break;
        }
        if Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

pub fn launch_uninstaller(hive: &str, key_id: &str, quiet: bool) -> AppResult<String> {
    let sub = open_uninstall_subkey(hive, key_id)?;
    let uninstall: String = sub.get_value("UninstallString").unwrap_or_default();
    let quiet_str: String = sub.get_value("QuietUninstallString").unwrap_or_default();
    let windows_installer: u32 = sub.get_value("WindowsInstaller").unwrap_or(0);
    let is_msi_key = key_id.starts_with('{') && key_id.ends_with('}');

    let (exe, args): (String, Vec<String>);
    if quiet {
        if !quiet_str.trim().is_empty() {
            let (e, a) = split_command(&quiet_str);
            exe = e;
            args = a;
        } else if windows_installer == 1 || is_msi_key {
            exe = "msiexec.exe".to_string();
            args = vec![
                "/x".to_string(),
                key_id.to_string(),
                "/qn".to_string(),
                "/norestart".to_string(),
            ];
        } else {
            return Err(AppError::unsupported(tr(
                "У этого приложения нет команды тихого удаления (QuietUninstallString). Снимите галочку «Тихая деинсталляция».",
                "This application has no silent uninstall command (QuietUninstallString). Uncheck \"Silent uninstall\".",
            )));
        }
    } else {
        if uninstall.trim().is_empty() {
            return Err(AppError::unsupported(tr(
                "Приложение не указало команду удаления (UninstallString).",
                "The application did not provide an uninstall command (UninstallString).",
            )));
        }
        let (e, a) = split_command(&uninstall);
        exe = e;
        args = a;
    }
    if exe.is_empty() {
        return Err(AppError::invalid(tr(
            "Пустая команда удаления.",
            "Empty uninstall command.",
        )));
    }

    let mut cmd = std::process::Command::new(&exe);
    cmd.args(&args);
    let mut child = cmd.spawn().map_err(|e| {
        AppError::io(tr(
            &format!("Не удалось запустить деинсталлятор «{}»: {}", exe, e),
            &format!("Failed to launch the uninstaller \"{}\": {}", exe, e),
        ))
    })?;
    let child_pid = child.id();
    let deadline = Instant::now() + Duration::from_secs(20 * 60);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let code = status.code().unwrap_or(-1);
                if code == 1602 || code == 1223 {
                    return Err(AppError::io(tr(
                        "Деинсталляция отменена пользователем.",
                        "Uninstall was cancelled by the user.",
                    )));
                }
                break;
            }
            Ok(None) => {
                if Instant::now() > deadline {
                    let _ = child.kill();
                    return Err(AppError::io(tr(
                        "Превышено время ожидания деинсталлятора (20 минут).",
                        "The uninstaller timed out (20 minutes).",
                    )));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => {
                return Err(AppError::io(tr(
                    &format!("Ошибка ожидания деинсталлятора: {}", e),
                    &format!("Error waiting for the uninstaller: {}", e),
                )));
            }
        }
    }
    // Wrapper uninstallers (e.g. NSIS) spawn a temporary copy and exit early — wait for descendants.
    wait_for_descendants(child_pid, deadline);
    std::thread::sleep(Duration::from_millis(800));
    Ok(tr(
        "Деинсталлятор завершил работу.",
        "The uninstaller has finished.",
    ))
}

// ---------------------------------------------------------------------------
// Leftover scanning & cleanup
// ---------------------------------------------------------------------------

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

const GENERIC_TOKENS: &[&str] = &[
    "x64",
    "x86",
    "64",
    "32",
    "bit",
    "bits",
    "version",
    "ver",
    "win",
    "windows",
    "for",
    "the",
    "of",
    "and",
    "beta",
    "alpha",
    "rc",
    "preview",
    "insider",
    "stable",
    "release",
    "edition",
    "setup",
    "installer",
    "application",
    "desktop",
    "client",
    "suite",
    "pro",
    "free",
    "plus",
    "home",
    "personal",
    "professional",
    "ultimate",
    "enterprise",
    "standard",
    "latest",
    "new",
    "версия",
    "программа",
    "приложение",
    "русская",
    "русский",
    "язык",
    "для",
];

fn name_keys(name: &str) -> HashSet<String> {
    let mut keys = HashSet::new();
    let full = norm(name);
    if full.len() >= 3 {
        keys.insert(full);
    }
    let base = name.split('(').next().unwrap_or(name);
    let base_norm = norm(base);
    if base_norm.len() >= 3 {
        keys.insert(base_norm);
    }
    let mut tokens: Vec<String> = Vec::new();
    for t in base.split(|c: char| !c.is_alphanumeric()) {
        if t.is_empty() {
            continue;
        }
        let tl = t.to_lowercase();
        if GENERIC_TOKENS.contains(&tl.as_str()) {
            continue;
        }
        if tl.chars().all(|c| c.is_ascii_digit() || c == '.') {
            continue;
        }
        tokens.push(norm(&tl));
    }
    if tokens.len() > 1 {
        let joined: String = tokens.concat();
        if joined.len() >= 4 {
            keys.insert(joined);
        }
    }
    keys.retain(|k| k.len() >= 3);
    keys
}

fn publisher_keys(publisher: &str) -> HashSet<String> {
    let mut keys = HashSet::new();
    let suffixes = [
        "llc",
        "inc",
        "ltd",
        "corp",
        "corporation",
        "gmbh",
        "limited",
        "co",
        "sa",
        "srl",
        "ab",
        "bv",
        "plc",
        "company",
        "technologies",
        "software",
        "systems",
        "international",
    ];
    let mut tokens: Vec<String> = Vec::new();
    for t in publisher.split(|c: char| !c.is_alphanumeric()) {
        let tl = t.to_lowercase();
        if tl.is_empty()
            || suffixes.contains(&tl.as_str())
            || tl.chars().all(|c| c.is_ascii_digit())
        {
            continue;
        }
        tokens.push(norm(&tl));
    }
    if tokens.is_empty() {
        return keys;
    }
    let joined: String = tokens.concat();
    if joined.len() >= 3
        && joined != "microsoft"
        && joined != "windows"
        && joined != "google"
        && joined != "apple"
        && joined != "intel"
        && joined != "nvidia"
        && joined != "amd"
    {
        keys.insert(joined);
    }
    // "Microsoft Corporation" -> "microsoft" is useful only as a *parent* dir, not a delete target.
    keys
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var(var)
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn path_size(p: &Path) -> u64 {
    let meta = match fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    fn walk(dir: &Path, depth: u32, budget: &mut u32) -> u64 {
        if depth > 8 || *budget == 0 {
            return 0;
        }
        let mut total = 0u64;
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                if *budget == 0 {
                    break;
                }
                *budget -= 1;
                let p = e.path();
                if let Ok(m) = fs::symlink_metadata(&p) {
                    if m.file_type().is_symlink() {
                        continue;
                    }
                    if m.is_dir() {
                        total += walk(&p, depth + 1, budget);
                    } else {
                        total += m.len();
                    }
                }
            }
        }
        total
    }
    let mut budget = 50_000u32;
    walk(p, 0, &mut budget)
}

fn trim_lnk(name: &str) -> &str {
    if name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".lnk") {
        &name[..name.len() - 4]
    } else {
        name
    }
}

fn uninstall_display_path(hive: &str, key_id: &str) -> String {
    match hive {
        "HKLM32" => format!(
            "HKLM\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
            key_id
        ),
        "HKCU" => format!(
            "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
            key_id
        ),
        _ => format!(
            "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
            key_id
        ),
    }
}

struct LooseRoot {
    dir: PathBuf,
    label: &'static str,
    lnk: bool,
    temp: bool,
}

fn scan_fs(
    name_set: &HashSet<String>,
    pub_set: &HashSet<String>,
    install_location: &str,
    uninstall_string: &str,
) -> Vec<Leftover> {
    let mut out: Vec<Leftover> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut add = |out: &mut Vec<Leftover>, path: &Path, label: &str| {
        let key = path.to_string_lossy().to_lowercase();
        if !seen.insert(key) {
            return;
        }
        let is_dir = path.is_dir();
        out.push(Leftover {
            kind: if is_dir { "dir".into() } else { "file".into() },
            path: path.to_string_lossy().to_string(),
            label: label.to_string(),
            size_bytes: path_size(path),
            hive: String::new(),
            key_path: String::new(),
        });
    };

    // 1. Explicit install location from registry.
    if !install_location.is_empty() {
        let p = PathBuf::from(install_location);
        if p.exists() && is_safe_dir_candidate(&p) {
            add(&mut out, &p, t("Папка установки", "Installation folder"));
        }
    }
    // 2. Parent dir of the uninstaller exe (typically the install folder).
    if install_location.is_empty() && !uninstall_string.is_empty() {
        let (exe, _) = split_command(uninstall_string);
        let ep = PathBuf::from(&exe);
        if let Some(parent) = ep.parent()
            && parent.exists()
            && is_safe_dir_candidate(parent)
        {
            add(
                &mut out,
                parent,
                t("Папка установки", "Installation folder"),
            );
        }
    }

    let mut roots: Vec<LooseRoot> = Vec::new();
    if let Some(p) = env_path("ProgramFiles") {
        roots.push(LooseRoot {
            dir: p,
            label: t("Папка установки", "Installation folder"),
            lnk: false,
            temp: false,
        });
    }
    if let Some(p) = env_path("ProgramFiles(x86)")
        && !roots.iter().any(|r| r.dir == p)
    {
        roots.push(LooseRoot {
            dir: p,
            label: t("Папка установки", "Installation folder"),
            lnk: false,
            temp: false,
        });
    }
    if let Some(p) = env_path("ProgramData") {
        roots.push(LooseRoot {
            dir: p,
            label: t(
                "Данные приложения (ProgramData)",
                "Application data (ProgramData)",
            ),
            lnk: false,
            temp: false,
        });
    }
    if let Some(p) = env_path("LOCALAPPDATA") {
        roots.push(LooseRoot {
            dir: p.clone(),
            label: t(
                "Данные и кэш (LocalAppData)",
                "Data and cache (LocalAppData)",
            ),
            lnk: false,
            temp: false,
        });
        roots.push(LooseRoot {
            dir: p.join("Programs"),
            label: t("Папка установки", "Installation folder"),
            lnk: false,
            temp: false,
        });
        roots.push(LooseRoot {
            dir: p.join("Temp"),
            label: t("Временные файлы", "Temporary files"),
            lnk: false,
            temp: true,
        });
    }
    if let Some(p) = env_path("APPDATA") {
        roots.push(LooseRoot {
            dir: p.clone(),
            label: t("Данные приложения (Roaming)", "Application data (Roaming)"),
            lnk: false,
            temp: false,
        });
        roots.push(LooseRoot {
            dir: p.join(r"Microsoft\Windows\Start Menu\Programs"),
            label: t("Ярлык в меню «Пуск»", "Start Menu shortcut"),
            lnk: true,
            temp: false,
        });
    }
    if let Some(p) = env_path("ProgramData") {
        roots.push(LooseRoot {
            dir: p.join(r"Microsoft\Windows\Start Menu\Programs"),
            label: t("Ярлык в меню «Пуск»", "Start Menu shortcut"),
            lnk: true,
            temp: false,
        });
    }
    if let Ok(win) = std::env::var("SystemRoot").or_else(|_| std::env::var("windir")) {
        let t_dir = PathBuf::from(win).join("Temp");
        if t_dir.exists() {
            roots.push(LooseRoot {
                dir: t_dir,
                label: t("Временные файлы", "Temporary files"),
                lnk: false,
                temp: false,
            });
        }
    }
    if let Some(p) = env_path("USERPROFILE") {
        roots.push(LooseRoot {
            dir: p.join("Desktop"),
            label: t("Ярлык на рабочем столе", "Desktop shortcut"),
            lnk: true,
            temp: false,
        });
    }
    if let Some(p) = env_path("PUBLIC") {
        roots.push(LooseRoot {
            dir: p.join("Desktop"),
            label: t("Ярлык на рабочем столе", "Desktop shortcut"),
            lnk: true,
            temp: false,
        });
    }

    for root in &roots {
        let Ok(rd) = fs::read_dir(&root.dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let os_name = entry.file_name();
            let Some(entry_name) = os_name.to_str() else {
                continue;
            };
            let base = if root.lnk {
                trim_lnk(entry_name)
            } else {
                entry_name
            };
            let n = norm(base);
            if n.is_empty() {
                continue;
            }
            if root.temp {
                // Only for temp roots: name contains the app name token.
                let hit = name_set
                    .iter()
                    .any(|k| k.len() >= 5 && n.contains(k.as_str()));
                if hit {
                    add(&mut out, &path, root.label);
                }
                continue;
            }
            if root.lnk && !path.is_file() && !path.is_dir() {
                continue;
            }
            if name_set.contains(&n) {
                add(&mut out, &path, root.label);
                continue;
            }
            // Vendor\<App> nesting, e.g. %LocalAppData%\Google\Chrome.
            if path.is_dir()
                && pub_set.contains(&n)
                && let Ok(sub) = fs::read_dir(&path)
            {
                for se in sub.flatten() {
                    let Some(sub_name) = se.file_name().to_str().map(|s| s.to_string()) else {
                        continue;
                    };
                    if name_set.contains(&norm(&sub_name)) {
                        add(&mut out, &se.path(), root.label);
                    }
                }
            }
        }
    }
    out
}

fn scan_registry(
    hive: &str,
    key_id: &str,
    name_set: &HashSet<String>,
    pub_set: &HashSet<String>,
) -> Vec<Leftover> {
    let mut out: Vec<Leftover> = Vec::new();
    if !key_id.is_empty() && open_uninstall_subkey(hive, key_id).is_ok() {
        out.push(Leftover {
            kind: "registry".into(),
            path: uninstall_display_path(hive, key_id),
            label: tr(
                "Запись в списке установленных программ",
                "Installed programs list entry",
            ),
            size_bytes: 0,
            hive: hive.to_string(),
            key_path: format!(r"{}\{}", UNINSTALL_KEY, key_id),
        });
    }
    let hives: [(&str, HKEY, u32); 3] = [
        ("HKCU", HKEY_CURRENT_USER, KEY_WOW64_64KEY),
        ("HKLM", HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        ("HKLM32", HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
    ];
    let reserved = [
        "microsoft",
        "windows",
        "classes",
        "policies",
        "wow6432node",
        "registeredapplications",
        "clients",
        "syncrootmanager",
        "apppaths",
        "explorer",
        "mozillaplugins",
        "nvidia",
        "intel",
        "amd",
        "google",
        "apple",
    ];
    for (hname, root_id, view) in hives {
        let root = RegKey::predef(root_id);
        let Ok(sw) = root.open_subkey_with_flags("Software", KEY_READ | view) else {
            continue;
        };
        for sub_name in sw.enum_keys().flatten() {
            let n = norm(&sub_name);
            if n.is_empty() {
                continue;
            }
            let display_root = match hname {
                "HKCU" => "HKCU",
                "HKLM32" => "HKLM\\Software\\WOW6432Node",
                _ => "HKLM",
            };
            if name_set.contains(&n) && !reserved.contains(&n.as_str()) {
                out.push(Leftover {
                    kind: "registry".into(),
                    path: format!("{}\\Software\\{}", display_root, sub_name),
                    label: tr(
                        "Настройки приложения в реестре",
                        "Application registry settings",
                    ),
                    size_bytes: 0,
                    hive: hname.to_string(),
                    key_path: format!(r"Software\{}", sub_name),
                });
                continue;
            }
            if pub_set.contains(&n) {
                let Ok(sub) = sw.open_subkey_with_flags(&sub_name, KEY_READ | view) else {
                    continue;
                };
                for child in sub.enum_keys().flatten() {
                    let cn = norm(&child);
                    if name_set.contains(&cn) {
                        out.push(Leftover {
                            kind: "registry".into(),
                            path: format!("{}\\Software\\{}\\{}", display_root, sub_name, child),
                            label: tr(
                                "Настройки приложения в реестре",
                                "Application registry settings",
                            ),
                            size_bytes: 0,
                            hive: hname.to_string(),
                            key_path: format!(r"Software\{}\{}", sub_name, child),
                        });
                    }
                }
            }
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    out.retain(|l| seen.insert(format!("{}|{}", l.hive, l.key_path.to_lowercase())));
    out
}

pub fn scan_app_leftovers(
    hive: &str,
    key_id: &str,
    name: &str,
    publisher: &str,
    install_location: &str,
    uninstall_string: &str,
) -> Vec<Leftover> {
    let name_set = name_keys(name);
    if name_set.is_empty() {
        return Vec::new();
    }
    let pub_set = publisher_keys(publisher);
    let mut out = scan_fs(&name_set, &pub_set, install_location, uninstall_string);
    out.extend(scan_registry(hive, key_id, &name_set, &pub_set));
    out
}

// ---------------------------------------------------------------------------
// Cleanup with safety validation
// ---------------------------------------------------------------------------

fn norm_path_string(p: &str) -> String {
    p.trim()
        .trim_matches('"')
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn denied_paths() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut push = |p: PathBuf| v.push(norm_path_string(&p.to_string_lossy()));
    for var in [
        "SystemRoot",
        "windir",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "PUBLIC",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TEMP",
        "TMP",
        "ProgramW6432",
        "CommonProgramFiles",
    ] {
        if let Ok(p) = std::env::var(var)
            && !p.is_empty()
        {
            let pb = PathBuf::from(&p);
            push(pb.clone());
            push(pb.join("System32"));
            push(pb.join("SysWOW64"));
        }
    }
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        push(PathBuf::from(&la).join("Programs"));
        push(PathBuf::from(&la).join("Temp"));
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        for sub in [
            "Desktop",
            "Documents",
            "Downloads",
            "AppData",
            "AppData\\Local",
            "AppData\\Roaming",
            "AppData\\Local\\Temp",
        ] {
            push(PathBuf::from(&up).join(sub));
        }
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        for sub in [
            "Microsoft",
            "Microsoft\\Windows",
            "Microsoft\\Windows\\Start Menu",
            "Microsoft\\Windows\\Start Menu\\Programs",
        ] {
            push(PathBuf::from(&pd).join(sub));
        }
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        for sub in [
            "Microsoft",
            "Microsoft\\Windows",
            "Microsoft\\Windows\\Start Menu",
            "Microsoft\\Windows\\Start Menu\\Programs",
        ] {
            push(PathBuf::from(&ad).join(sub));
        }
    }
    if let Ok(pubd) = std::env::var("PUBLIC") {
        push(PathBuf::from(&pubd).join("Desktop"));
    }
    v
}

fn is_safe_dir_candidate(p: &Path) -> bool {
    if !p.is_absolute() {
        return false;
    }
    let comps: Vec<Component> = p.components().collect();
    // Drive/UNC prefix + root + at least two directory levels: C:\Dir\App
    if comps.len() < 4 {
        return false;
    }
    if comps.iter().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    let s = norm_path_string(&p.to_string_lossy());
    !denied_paths().contains(&s)
}

fn cleanup_dir(path: &str) -> AppResult<u64> {
    let p = PathBuf::from(path);
    if !is_safe_dir_candidate(&p) {
        return Err(AppError::invalid(tr(
            "Путь вне разрешённых папок — удаление отклонено.",
            "Path is outside the allowed folders — deletion denied.",
        )));
    }
    if fs::symlink_metadata(&p).is_err() {
        return Ok(0);
    }
    let meta = fs::symlink_metadata(&p).map_err(|e| AppError::io(e.to_string()))?;
    if meta.file_type().is_symlink() {
        return Err(AppError::invalid(tr(
            "Папка является символической ссылкой — пропущено.",
            "The folder is a symbolic link — skipped.",
        )));
    }
    let size = path_size(&p);
    fs::remove_dir_all(&p).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::access_denied(tr(
                "Отказано в доступе (возможно, файлы заняты запущенным приложением или нужны права администратора)",
                "Access denied (files may be in use by a running application or administrator rights are required)",
            ))
        } else {
            AppError::io(tr(
                &format!("{} (возможно, файлы заняты запущенным приложением)", e),
                &format!("{} (files may be in use by a running application)", e),
            ))
        }
    })?;
    Ok(size)
}

fn cleanup_file(path: &str) -> AppResult<u64> {
    let p = PathBuf::from(path);
    if !p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(AppError::invalid(tr(
            "Недопустимый путь файла.",
            "Invalid file path.",
        )));
    }
    if fs::symlink_metadata(&p).is_err() {
        return Ok(0);
    }
    let norm_p = norm_path_string(path);
    let is_lnk = norm_p.ends_with(".lnk");
    let in_temp = ["TEMP", "TMP"].iter().any(|v| {
        std::env::var(v)
            .map(|t| norm_path_string(&t))
            .ok()
            .map(|t| {
                let parent = p
                    .parent()
                    .map(|x| norm_path_string(&x.to_string_lossy()))
                    .unwrap_or_default();
                !t.is_empty() && (parent == t || parent.starts_with(&(t + "\\")))
            })
            .unwrap_or(false)
    }) || std::env::var("SystemRoot")
        .or_else(|_| std::env::var("windir"))
        .map(|w| {
            let t = norm_path_string(&PathBuf::from(w).join("Temp").to_string_lossy());
            let parent = p
                .parent()
                .map(|x| norm_path_string(&x.to_string_lossy()))
                .unwrap_or_default();
            parent == t
        })
        .unwrap_or(false);
    if !is_lnk && !in_temp {
        return Err(AppError::invalid(tr(
            "Файл не является ярлыком или временным файлом — удаление отклонено.",
            "The file is neither a shortcut nor a temporary file — deletion denied.",
        )));
    }
    let size = fs::symlink_metadata(&p).map(|m| m.len()).unwrap_or(0);
    fs::remove_file(&p).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::access_denied(tr(
                "Отказано в доступе (файл занят или нужны права администратора)",
                "Access denied (the file is in use or administrator rights are required)",
            ))
        } else {
            AppError::io(e.to_string())
        }
    })?;
    Ok(size)
}

fn cleanup_registry(hive: &str, key_path: &str) -> AppResult<u64> {
    let invalid = || AppError::invalid(tr("Недопустимый путь реестра.", "Invalid registry path."));
    if key_path.contains('\0') || key_path.contains("..") {
        return Err(invalid());
    }
    let segments: Vec<&str> = key_path.split('\\').filter(|s| !s.is_empty()).collect();
    if segments.len() < 2 {
        return Err(invalid());
    }
    let lower = key_path.to_lowercase();
    let uninstall_prefix = "software\\microsoft\\windows\\currentversion\\uninstall\\";
    let is_uninstall_entry = lower.starts_with(uninstall_prefix) && segments.len() == 6;
    let reserved = [
        "microsoft",
        "windows",
        "classes",
        "policies",
        "wow6432node",
        "registeredapplications",
        "clients",
        "syncrootmanager",
        "apppaths",
        "explorer",
    ];
    let mut is_app_key = false;
    if !is_uninstall_entry {
        if segments[0].to_lowercase() != "software" {
            return Err(AppError::invalid(tr(
                "Удалять можно только ключи в разделе Software.",
                "Only keys under Software can be deleted.",
            )));
        }
        if segments.len() == 2 || segments.len() == 3 {
            let a = segments[1].to_lowercase();
            let b = segments
                .get(2)
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            let protected = || {
                AppError::invalid(tr(
                    "Защищённый системный раздел реестра — удаление отклонено.",
                    "Protected system registry section — deletion denied.",
                ))
            };
            if reserved.contains(&a.as_str()) && a != "wow6432node" {
                return Err(protected());
            }
            if a == "wow6432node" || b == "wow6432node" || reserved.contains(&b.as_str()) {
                return Err(protected());
            }
            is_app_key = true;
        } else {
            return Err(AppError::invalid(tr(
                "Слишком глубокий путь реестра — удаление отклонено.",
                "Registry path is too deep — deletion denied.",
            )));
        }
    }
    if !is_uninstall_entry && !is_app_key {
        return Err(AppError::invalid(tr(
            "Недопустимый путь реестра — удаление отклонено.",
            "Invalid registry path — deletion denied.",
        )));
    }

    let (root_id, view) = match hive {
        "HKCU" => (HKEY_CURRENT_USER, KEY_WOW64_64KEY),
        "HKLM" | "HKLM64" => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        "HKLM32" => (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
        _ => {
            return Err(AppError::invalid(tr(
                "Неизвестный раздел реестра.",
                "Unknown registry hive.",
            )));
        }
    };
    let root = RegKey::predef(root_id);
    let (parent_path, child) = match key_path.rsplit_once('\\') {
        Some((p, c)) => (p, c),
        None => return Err(invalid()),
    };
    let map_err = |e: std::io::Error| -> Option<AppError> {
        let code = e.raw_os_error().unwrap_or(0);
        if code == 2 {
            None
        } else if code == 5 || e.kind() == std::io::ErrorKind::PermissionDenied {
            Some(AppError::access_denied(tr(
                "Отказано в доступе к реестру — нужны права администратора",
                "Registry access denied — administrator rights are required",
            )))
        } else {
            Some(AppError::io(e.to_string()))
        }
    };
    let parent = match root.open_subkey_with_flags(parent_path, KEY_READ | KEY_WRITE | view) {
        Ok(k) => k,
        Err(e) => match map_err(e) {
            None => return Ok(0), // parent missing → nothing to delete
            Some(er) => return Err(er),
        },
    };
    match parent.delete_subkey_all(child) {
        Ok(()) => Ok(0),
        Err(e) => match map_err(e) {
            None => Ok(0),
            Some(er) => Err(er),
        },
    }
}

pub fn cleanup_leftovers(items: Vec<Leftover>) -> CleanupReport {
    let mut report = CleanupReport::default();
    for it in items {
        let res = match it.kind.as_str() {
            "dir" => cleanup_dir(&it.path),
            "file" => cleanup_file(&it.path),
            "registry" => cleanup_registry(&it.hive, &it.key_path),
            _ => Err(AppError::invalid(tr(
                "Неизвестный тип остатка.",
                "Unknown leftover type.",
            ))),
        };
        match res {
            Ok(freed) => {
                report.freed_bytes += freed;
                report.removed.push(it.path.clone());
            }
            Err(e) => report.failed.push(format!("{}: {}", it.path, e.message)),
        }
    }
    report
}
