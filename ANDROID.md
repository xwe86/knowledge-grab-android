# Android 版构建说明

本仓库在原 `knowledge-grab`（Tauri 2 + Vue 3 桌面应用）基础上增加了 Android 移植层，
通过 **GitHub Actions 云端编译**产出 APK，不需要本地安装 Android SDK / NDK。

> 上游项目没有发布过任何 Android 包，Release 里只有 Windows / macOS / Linux。
> 这里的 APK 由本仓库的 Actions 自行编译。

## 一、出包（全自动，无需本地环境）

1. 把本仓库推到你的 GitHub 账号下。
2. 打开仓库的 **Actions** 页 → 左侧选 **Build Android APK** → 右侧 **Run workflow**。
3. 参数说明：
   - `abi`：`aarch64`（默认，覆盖绝大多数手机）/ `armv7`（老设备）/ `universal`（全兼容但包体最大）
   - `build_type`：`release`（默认）/ `debug`
4. 跑完（约 15–25 分钟）在该次运行页面底部 **Artifacts** 下载
   `KnowledgeGrab-aarch64-release.zip`，解压得到 `KnowledgeGrab-aarch64.apk`。
5. 传到手机安装，首次需允许「安装未知来源应用」。

打 tag（`v*`）也会自动触发构建。

### 关于签名（重要）

Gradle 产出的 release APK 默认是 **unsigned**，直接安装会报「解析包时出现问题」。
工作流最后一步用 `zipalign` + `apksigner` 自动完成签名，因此下载到的 APK 可直接安装。

签名密钥有两种来源：

- **推荐**：在仓库 Secrets 里配置 `ANDROID_KEYSTORE_BASE64`（keystore 文件的 base64）
  和 `ANDROID_KEYSTORE_PASSWORD`。这样每次构建用同一密钥，新版本能**覆盖安装**、不丢数据。
- 不配置：CI 每次临时生成密钥，**构建日志里会打 warning**，新版本必须卸载重装。

> 早期版本会把临时密钥作为 `release-keystore` artifact 上传，**这个行为已移除**：
> 仓库是公开的，Actions 产物同样可被任意 GitHub 用户下载，等于公开签名私钥。

生成 Secret 值（PowerShell，直接进剪贴板）：

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("C:\path\to\release.keystore")) | Set-Clipboard
```

> 本机已保留一份当时签名的密钥：`keystore/release.keystore`（PKCS12 格式，
> 口令 `knowledgegrab`）。它是 **JDK 17 生成的 PBES2 格式**，用 Java 8 的 keytool
> 打开会报 `Invalid keystore format`，属正常现象，用 JDK 17 或 Android Studio 可正常读取。

## 二、和桌面版的差异（移动端降级点）

| 功能 | 桌面版 | Android 版 | 原因 |
|---|---|---|---|
| 登录抓 Token | 内嵌子窗口 + 注入脚本自动抓取 | 拉起系统浏览器登录，回应用后**手动粘贴** Token | Tauri 移动端不支持新建 WebView 窗口 |
| 视频合成 MP4 | 配置 ffmpeg 后 remux 成 `.mp4` | 保存为 `.ts`，需播放器支持（VLC 等） | Android 无法执行外部 ffmpeg 可执行文件 |
| 下载目录 | 用户自选任意目录 | 固定 `Android/data/com.alterem.textbookdownloader/files/Download/KnowledgeGrab` | Android 10+ 分区存储禁止应用随意写公共目录 |
| 打开文件夹 / 所在目录 | `explorer` / `open -R` | 按钮隐藏，改为直接「打开」文件 | 移动端没有文件夹概念 |
| 应用内更新 | 支持 | 不支持，需重新下载 APK | `tauri-plugin-updater` 无移动端实现 |
| 导航 | 固定侧边栏 | 汉堡键 + 抽屉 | 窄屏放不下 200px 侧栏 |

除上述之外，教材/课件的**搜索、解析、解密、断点续传、批量下载、下载管理**逻辑与桌面版完全一致，
Rust 后端代码是同一份。

## 三、代码改动清单（相对上游 v2.3.2）

**Rust**

- `src-tauri/Cargo.toml`：`tauri-plugin-updater` / `tauri-plugin-process` 移入
  `[target.'cfg(desktop)'.dependencies]`；新增跨平台 `tauri-plugin-opener`。
- `src-tauri/src/lib.rs`：注册 opener 插件；新增 `get_default_download_dir` 命令。
- `src-tauri/src/system.rs`：按 `cfg(desktop)` / `cfg(mobile)` 拆成两套实现；
  新增 `resolve_download_dir`（空路径回退到系统下载目录）。
- `src-tauri/src/login.rs`：桌面实现加 `cfg(desktop)`；移动端改为打开系统浏览器 + 事件提示。
- `src-tauri/src/updater.rs`：桌面实现加 `cfg(desktop)`；移动端提供同名空实现，
  避免前端调用报「命令不存在」。
- `src-tauri/src/downloader/mod.rs`：`download_path` 改为 `Option<String>`，
  为空时由 Rust 解析默认目录（移动端没有目录选择器）。

**能力配置**

- `capabilities/default.json` 拆为 `desktop.json`（含 `updater` / `process`）与
  `mobile.json`（不含，否则移动端编译期就会因未知权限失败）。

**前端**

- 新增 `src/utils/platform.ts`（UA 判断平台）。
- `src/App.vue`：窄屏/移动端侧栏改抽屉，隐藏副标题与 GitHub 按钮。
- `src/pages/SettingsPage.vue`：移动端隐藏 ffmpeg、目录选择、更新检查项；
  自动填入默认下载目录；登录按钮改为「在浏览器登录」。
- `src/composables/useDownloadManager.ts`、`TextbookItem.vue`、`DownloadManagerPage.vue`、
  `CourseDownloadPage.vue`：移动端隐藏「所在目录」入口，下载完成不再弹「打开文件夹」。

## 四、本地构建（可选）

需要 JDK 17、Android SDK + NDK 27、Rust 及四个 Android target：

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
pnpm install
pnpm tauri android init
pnpm tauri android build --apk --target aarch64
```

产物在 `src-tauri/gen/android/app/build/outputs/apk/`，仍需自行 `apksigner` 签名。

## 五、已知问题

- 视频只有 `.ts`：Android 系统播放器多不支持，建议装 VLC。后续可打包 arm64 静态 ffmpeg
  到 assets 并在私有目录 `chmod +x` 后调用，能恢复 MP4 合成。
- 文件在 `Android/data/...` 下，Android 11+ 的文件管理器看不到。如需导出到公共「下载」目录，
  需要接 MediaStore（下一步可做）。
- 登录 Token 约一周过期，过期后重新走「在浏览器登录 → 粘贴」流程。
