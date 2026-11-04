//! Software updates, background check at startup, and startup prompt modal.

use serde_json::Value;

use crate::LightcraftApp;

#[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
use craft_update::dialog::{CheckResultDialog, CheckResultResponse};
#[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
use craft_update::updater::{Action, Status, Updater};

pub(crate) struct Runtime {
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    updater: Updater,
    /// The desktop app turns the check at start on; tests and the web build leave it off.
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    startup_check: bool,
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    check_requested: bool,
    /// The context of the last frame, to wake the UI when a check is queued from a menu callback.
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    repaint: Option<egui::Context>,
    /// A requested check's result dialog is showing.
    pub(crate) manual_window_open: bool,
    #[cfg(any(target_arch = "wasm32", target_env = "ohos"))]
    pub(crate) status_message: Option<String>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
            updater: Updater::new(&crate::UPDATE_APP, env!("CARGO_PKG_VERSION")),
            #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
            startup_check: false,
            #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
            check_requested: false,
            #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
            repaint: None,
            manual_window_open: false,
            #[cfg(any(target_arch = "wasm32", target_env = "ohos"))]
            status_message: None,
        }
    }
}

impl LightcraftApp {
    /// Whether the app asks for a newer release when it starts (off until the desktop app turns it on).
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    pub fn set_startup_update_check(&mut self, on: bool) {
        self.updates_rt.startup_check = on;
    }
}

/// The update prompt owns the keyboard while it is open: shortcuts must not reach the library behind it.
pub(crate) fn blocks_input(app: &LightcraftApp) -> bool {
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    {
        app.updates_rt.updater.prompt_open()
    }
    #[cfg(any(target_arch = "wasm32", target_env = "ohos"))]
    {
        let _ = app;
        false
    }
}

pub(crate) fn check(app: &mut LightcraftApp) -> Result<Value, String> {
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    {
        app.updates_rt.check_requested = true;
        if let Some(ctx) = &app.updates_rt.repaint {
            ctx.request_repaint();
        }
        Ok(Value::Null)
    }
    #[cfg(any(target_arch = "wasm32", target_env = "ohos"))]
    {
        app.updates_rt.manual_window_open = true;
        #[cfg(target_arch = "wasm32")]
        let message = "Update check is not supported in the web browser.".to_string();
        #[cfg(target_env = "ohos")]
        let message = format!("Install {} updates through your OpenHarmony application distributor.", app.display_name());
        app.updates_rt.status_message = Some(message);
        Ok(Value::Null)
    }
}

pub(crate) fn tick(app: &mut LightcraftApp, ctx: &egui::Context) {
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    {
        let rt = &mut app.updates_rt;
        rt.repaint = Some(ctx.clone());
        if std::mem::take(&mut rt.check_requested) {
            rt.updater.check_now(ctx);
            rt.manual_window_open = true;
        } else if rt.startup_check {
            rt.updater.check_at_start(ctx);
        }
        rt.updater.tick(ctx);
    }
    #[cfg(any(target_arch = "wasm32", target_env = "ohos"))]
    let _ = (app, ctx);
}

pub(crate) fn show(app: &mut LightcraftApp, ctx: &egui::Context) {
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    {
        // The restart helper is scheduled before the app closes, so no update starts over unsaved work.
        let clean = app.session.unsaved().is_none();
        match app.updates_rt.updater.show_if(ctx, clean) {
            Action::OpenUrl(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Action::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::None => {}
        }
        // A found update opens the startup prompt and leaves the status idle, which ends the result dialog.
        let rt = &mut app.updates_rt;
        if rt.manual_window_open {
            let dialog = CheckResultDialog::new(&crate::UPDATE_APP, env!("CARGO_PKG_VERSION"));
            match dialog.show(ctx, rt.updater.status()) {
                CheckResultResponse::None => {}
                CheckResultResponse::Close => rt.manual_window_open = false,
                CheckResultResponse::CheckAgain => rt.check_requested = true,
            }
            if matches!(rt.updater.status(), Status::Idle) {
                rt.manual_window_open = false;
            }
        }
        // Closing the dialog dismisses the outcome it showed.
        if !rt.manual_window_open {
            rt.updater.dismiss_status();
        }
    }

    #[cfg(any(target_arch = "wasm32", target_env = "ohos"))]
    if app.updates_rt.manual_window_open {
        let mut open = true;
        let shown = egui::Window::new(crate::i18n::tr("LightCraft Updates").replace("LightCraft", app.display_name()))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                if let Some(msg) = &app.updates_rt.status_message {
                    ui.label(msg);
                }
                ui.add_space(8.0);
                if ui.button(crate::i18n::tr("OK")).clicked() {
                    app.updates_rt.manual_window_open = false;
                }
            });
        if let Some(w) = &shown {
            crate::widgets::announce_dialog(ctx, &w.response, crate::widgets::Modal::Window);
        }
        if !open {
            app.updates_rt.manual_window_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightcraft_engine::Session;

    #[test]
    fn default_runtime_is_idle() {
        let rt = Runtime::default();
        assert!(!rt.manual_window_open);
        #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
        {
            assert!(!rt.startup_check);
            assert!(!rt.updater.prompt_open());
            assert_eq!(rt.updater.status(), &Status::Idle);
        }
    }

    #[test]
    #[cfg(all(not(target_arch = "wasm32"), not(target_env = "ohos")))]
    fn startup_prompt_shows_and_closes() {
        let mut app = LightcraftApp::new(Session::new(), Default::default());
        let ctx = egui::Context::default();
        let release = craft_update::Release {
            tag: "v99.0.0".into(),
            version: craft_update::parse_version("99.0.0"),
            name: "LightCraft 99.0.0".into(),
            html_url: "https://github.com/storytold/lightcraft/releases/tag/v99.0.0".into(),
            ..Default::default()
        };
        app.updates_rt.updater.offer(release);

        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            show(&mut app, ui.ctx());
        });
        output.textures_delta.clear();
        assert!(app.updates_rt.updater.prompt_open());
    }
}
