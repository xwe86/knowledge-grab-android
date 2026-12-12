use std::path::Path;

// 版本号取自 Cargo.toml（CI 会校验其与发布 tag 一致），避免再出现硬编码漂移
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_NAME: &str = "教科书下载器";
const COPYRIGHT: &str = "© 2025 版权所有";
const APP_DESCRIPTION: &str = "一个用于下载教科书的应用。";

// ---------------------------------------------------------------------------
// 下载目录解析（全平台共用）
// ---------------------------------------------------------------------------

/// 解析实际下载目录：优先用前端传下来的路径，为空则回退到系统下载目录下的
/// `KnowledgeGrab` 子目录并自动创建。
///
/// Android 上 `download_dir()` 解析为应用专属外部目录
/// （`Android/data/<包名>/files/Download`），无需任何存储权限即可读写，
/// 这也是移动端能「开箱即用」的关键——桌面端用户手动选的绝对路径在
/// Android 10+ 的分区存储下会被系统直接拒绝。
pub fn resolve_download_dir(
    app: &tauri::AppHandle,
    raw: Option<String>,
) -> Result<String, String> {
    use tauri::Manager;

    if let Some(path) = raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        return Ok(path);
    }

    let base = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| format!("无法确定下载目录: {e}"))?;
    let dir = base.join("KnowledgeGrab");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建下载目录失败: {e}"))?;
    Ok(dir.to_string_lossy().into_owned())
}

/// 前端启动时调用，拿到默认下载目录填进设置页（桌面端返回同样的兜底值）
#[tauri::command]
pub fn get_default_download_dir(app: tauri::AppHandle) -> Result<String, String> {
    resolve_download_dir(&app, None)
}

// ---------------------------------------------------------------------------
// 桌面端：调用系统程序
// ---------------------------------------------------------------------------

#[cfg(desktop)]
fn spawn_command(program: &str, args: &[&str]) -> Result<(), String> {
    std::process::Command::new(program)
        .args(args)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("无法执行 {program}: {e}"))
}

#[cfg(desktop)]
fn open_folder(path: &str) -> Result<(), String> {
    if !Path::new(path).exists() {
        return Err(format!("路径不存在: {path}"));
    }

    #[cfg(target_os = "windows")]
    spawn_command("explorer", &[path])?;

    #[cfg(target_os = "macos")]
    spawn_command("open", &[path])?;

    #[cfg(target_os = "linux")]
    {
        let opened = ["xdg-open", "nautilus", "dolphin", "thunar"]
            .iter()
            .any(|program| spawn_command(program, &[path]).is_ok());
        if !opened {
            return Err("未找到可用的文件管理器".to_string());
        }
    }

    Ok(())
}

#[cfg(desktop)]
#[tauri::command]
pub async fn open_download_folder_prompt(download_path: String) -> Result<(), String> {
    open_folder(&download_path)
}

// 用系统默认程序打开文件（下载完成的视频/课件点击播放/查看）
#[cfg(desktop)]
#[tauri::command]
pub async fn open_file(path: String) -> Result<(), String> {
    if !Path::new(&path).exists() {
        return Err(format!("文件不存在: {path}"));
    }

    #[cfg(target_os = "windows")]
    spawn_command("cmd", &["/C", "start", "", &path])?;

    #[cfg(target_os = "macos")]
    spawn_command("open", &[&path])?;

    #[cfg(target_os = "linux")]
    spawn_command("xdg-open", &[&path])?;

    Ok(())
}

// 在系统文件管理器中定位并选中文件（找不到文件时退回打开其所在目录）
#[cfg(desktop)]
#[tauri::command]
pub async fn reveal_file(path: String) -> Result<(), String> {
    let file = Path::new(&path);
    if !file.exists() {
        // 文件已被删/移走时，退回打开父目录
        if let Some(parent) = file.parent().map(|p| p.to_string_lossy().into_owned()) {
            return open_folder(&parent);
        }
        return Err(format!("文件不存在: {path}"));
    }

    #[cfg(target_os = "windows")]
    spawn_command("explorer", &["/select,", &path])?;

    #[cfg(target_os = "macos")]
    spawn_command("open", &["-R", &path])?;

    #[cfg(target_os = "linux")]
    {
        // 多数 Linux 文件管理器不支持"选中"，直接打开父目录
        let parent = file
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .ok_or("无法确定父目录")?;
        open_folder(&parent)?;
    }

    Ok(())
}

#[cfg(desktop)]
#[tauri::command]
pub async fn open_url(url: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    spawn_command("cmd", &["/C", "start", &url])?;

    #[cfg(target_os = "macos")]
    spawn_command("open", &[&url])?;

    #[cfg(target_os = "linux")]
    spawn_command("xdg-open", &[&url])?;

    Ok(())
}

// ---------------------------------------------------------------------------
// 移动端（Android / iOS）：没有 explorer / open / xdg-open，改用 Intent
// ---------------------------------------------------------------------------

#[cfg(mobile)]
#[tauri::command]
pub async fn open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("无法打开链接: {e}"))
}

/// 移动端没有「文件夹」概念，也没有可调起的文件管理器：
/// 直接告诉前端去应用内的下载管理里查看，而不是抛一个看不懂的系统错误。
#[cfg(mobile)]
#[tauri::command]
pub async fn open_download_folder_prompt(download_path: String) -> Result<(), String> {
    let _ = download_path;
    Err("移动端不支持打开文件夹，请到「下载管理」中查看已下载的文件".to_string())
}

/// 用系统应用打开下载好的文件（视频交给播放器、PDF 交给阅读器）。
/// opener 插件会通过 FileProvider 授予临时读权限，因此应用私有目录里的文件
/// 也能被外部应用正常打开。
#[cfg(mobile)]
#[tauri::command]
pub async fn open_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !Path::new(&path).exists() {
        return Err(format!("文件不存在: {path}"));
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("无法打开文件: {e}"))
}

/// 移动端没有「在文件夹中选中」，退化为直接打开文件
#[cfg(mobile)]
#[tauri::command]
pub async fn reveal_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    open_file(app, path).await
}

// ---------------------------------------------------------------------------
// 关于对话框
// ---------------------------------------------------------------------------

#[cfg(desktop)]
#[allow(unused_variables)]
pub fn show_about_dialog() -> Result<(), String> {
    let message = format!("{APP_NAME} v{APP_VERSION}\n\n{COPYRIGHT}\n\n{APP_DESCRIPTION}");

    #[cfg(target_os = "macos")]
    {
        let script = format!(
            r#"display dialog "{}" with title "关于{APP_NAME}" buttons {{"确定"}} default button "确定""#,
            message.replace('\n', "\\n"),
        );
        spawn_command("osascript", &["-e", &script])?;
    }

    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "javascript:alert('{}');close()",
            message.replace('\n', "\\n")
        );
        spawn_command("cmd", &["/C", "start", "mshta", &script])?;
    }

    #[cfg(target_os = "linux")]
    {
        spawn_command(
            "zenity",
            &[
                "--info",
                &format!("--title=关于{APP_NAME}"),
                &format!("--text={message}"),
            ],
        )?;
    }

    Ok(())
}

// 移动端没有系统菜单，关于信息由设置页展示，这里保持空实现以复用同一套入口
#[cfg(mobile)]
pub fn show_about_dialog() -> Result<(), String> {
    Ok(())
}
