// 运行平台判断。
//
// 移动端（Android / iOS）与桌面端在交互上有三处硬性差异，页面需要据此降级：
//   1. 没有目录选择器（dialog 插件的 directory 模式在移动端不可用）
//   2. 没有应用内更新（更新只能重新装 APK）
//   3. 没有「在文件夹中显示」这类系统文件管理能力
//
// 用 UA 判断而不是引入 @tauri-apps/plugin-os，是为了少一个原生依赖与一份
// 权限配置；Android WebView 的 UA 一定包含 "Android"，iOS 一定包含 iPhone/iPad。
const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;

export const isAndroid = /Android/i.test(ua);
export const isIOS = /iPhone|iPad|iPod/i.test(ua);
export const isMobile = isAndroid || isIOS;
