//! Windows WebView2 隐藏态内存策略：先降目标内存，超时后 TrySuspend；显示前 Resume。
//!
//! 不与 MemoryUsageTargetLevel 同时挂起：挂起前先恢复 NORMAL。
//! 见 Microsoft WebView2 性能最佳实践。

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{Manager, WebviewWindow};

/// 弹窗隐藏后多久尝试挂起 renderer（与实测 Working Set 悬崖大致对齐）。
pub const POPUP_SUSPEND_DELAY: Duration = Duration::from_secs(30);

/// 代次计数：隐藏调度与显示恢复互相取消，避免竞态挂起仍可见的窗口。
static POPUP_MEMORY_GENERATION: AtomicU64 = AtomicU64::new(0);

/// 是否已发出挂起请求或挂起成功（显示路径总是尝试 Resume，幂等）。
static POPUP_SUSPEND_ARMED: AtomicBool = AtomicBool::new(false);

/// 递增代次并返回新值；显示路径调用以取消尚未执行的挂起任务。
pub fn bump_popup_memory_generation() -> u64 {
    POPUP_MEMORY_GENERATION.fetch_add(1, Ordering::SeqCst) + 1
}

fn current_popup_memory_generation() -> u64 {
    POPUP_MEMORY_GENERATION.load(Ordering::SeqCst)
}

/// 隐藏弹窗后：控制器不可见 + LOW 内存目标，并调度延迟挂起。
pub fn on_popup_hidden(window: &WebviewWindow) {
    let generation = bump_popup_memory_generation();
    apply_hidden_soft(window);
    schedule_popup_suspend(window.clone(), generation);
}

/// 显示弹窗前：取消挂起调度，Resume，恢复 NORMAL，再由调用方 `show`。
pub fn on_popup_about_to_show(window: &WebviewWindow) {
    let _ = bump_popup_memory_generation();
    apply_visible_resume(window);
}

fn apply_hidden_soft(window: &WebviewWindow) {
    let _ = window.with_webview(|platform| {
        set_controller_visible(&platform, false);
        set_memory_usage_level(&platform, true);
    });
}

fn apply_visible_resume(window: &WebviewWindow) {
    let _ = window.with_webview(|platform| {
        if POPUP_SUSPEND_ARMED.swap(false, Ordering::SeqCst) {
            resume_webview(&platform);
        }
        set_memory_usage_level(&platform, false);
        set_controller_visible(&platform, true);
    });
}

fn schedule_popup_suspend(window: WebviewWindow, generation: u64) {
    let app = window.app_handle().clone();
    std::thread::Builder::new()
        .name("popup-webview2-suspend".into())
        .spawn(move || {
            std::thread::sleep(POPUP_SUSPEND_DELAY);
            if current_popup_memory_generation() != generation {
                return;
            }
            let Some(window) = app.get_webview_window("calendar") else {
                return;
            };
            if window.is_visible().unwrap_or(true) {
                return;
            }
            if current_popup_memory_generation() != generation {
                return;
            }
            // with_webview 必须在主线程执行；勿在主线程阻塞等待 COM 回调。
            // run_on_main_thread 接收 &self，先 clone 再移入闭包，避免同时借用 receiver。
            let window_on_main = window.clone();
            let _ = window.run_on_main_thread(move || {
                if current_popup_memory_generation() != generation {
                    return;
                }
                if window_on_main.is_visible().unwrap_or(true) {
                    return;
                }
                let _ = window_on_main.with_webview(|platform| {
                    set_memory_usage_level(&platform, false);
                    set_controller_visible(&platform, false);
                    request_suspend_webview(&platform);
                });
            });
        })
        .ok();
}

fn set_controller_visible(platform: &tauri::webview::PlatformWebview, visible: bool) {
    unsafe {
        let _ = platform.controller().SetIsVisible(visible);
    }
}

fn set_memory_usage_level(platform: &tauri::webview::PlatformWebview, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;

    unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else {
            return;
        };
        let Ok(core19) = core.cast::<ICoreWebView2_19>() else {
            return;
        };
        let level = if low {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        let _ = core19.SetMemoryUsageTargetLevel(level);
    }
}

fn request_suspend_webview(platform: &tauri::webview::PlatformWebview) {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler,
    };
    use windows_core::Interface;

    unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else {
            return;
        };
        let Ok(core3) = core.cast::<ICoreWebView2_3>() else {
            return;
        };
        // 先标记，显示路径总会 Resume；回调失败也不阻塞 UI。
        POPUP_SUSPEND_ARMED.store(true, Ordering::SeqCst);
        let handler = TrySuspendCompletedHandler::create(Box::new(move |error_code, is_successful| {
            if !(error_code.is_ok() && is_successful) {
                POPUP_SUSPEND_ARMED.store(false, Ordering::SeqCst);
            }
            Ok(())
        }));
        if core3.TrySuspend(&handler).is_err() {
            POPUP_SUSPEND_ARMED.store(false, Ordering::SeqCst);
        }
    }
}

fn resume_webview(platform: &tauri::webview::PlatformWebview) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use windows_core::Interface;

    unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else {
            return;
        };
        let Ok(core3) = core.cast::<ICoreWebView2_3>() else {
            return;
        };
        let _ = core3.Resume();
    }
}
