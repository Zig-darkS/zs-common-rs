//! How the main window behaves: starting out of sight, closing to the tray,
//! coming back from it, and staying the only copy.

use std::{
    io,
    path::{Path, PathBuf},
};

use egui::ViewportCommand;

use crate::instance::{self, Acquired, Instance};

/// Brings a hidden or minimized window back to the front.
pub fn show(ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
}

fn waker(ctx: &egui::Context) -> impl Fn() + Send + Sync + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

/// Lives as long as the window. Call [`MainWindow::update`] from
/// `eframe::App::logic`, which also runs while the window is hidden.
pub struct MainWindow {
    directory: Option<PathBuf>,
    instance: Option<Instance>,
    hidden: bool,
    quitting: bool,
    updates: u32,
}

impl MainWindow {
    /// `instance` is the claim taken before the window was opened, if any.
    pub fn new(ctx: &egui::Context, directory: Option<&Path>, instance: Option<Instance>) -> Self {
        if let Some(instance) = &instance {
            instance.on_show_request(waker(ctx));
        }
        Self {
            directory: directory.map(Path::to_path_buf),
            instance,
            hidden: false,
            quitting: false,
            updates: 0,
        }
    }

    /// Whether the window is hidden or minimized.
    pub fn is_away(&self, ctx: &egui::Context) -> bool {
        self.hidden || ctx.input(|i| i.viewport().minimized == Some(true))
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        self.hidden = false;
        show(ctx);
    }

    fn hide(&mut self, ctx: &egui::Context) {
        self.hidden = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    /// Closes the application, also when closing the window only hides it.
    pub fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
        ctx.request_repaint();
    }

    /// Turns "only one running copy" on or off.
    pub fn set_single_instance(&mut self, ctx: &egui::Context, wanted: bool) -> io::Result<()> {
        if !wanted {
            self.instance = None;
            return Ok(());
        }
        let (None, Some(directory)) = (&self.instance, &self.directory) else {
            return Ok(());
        };
        // Another copy opened before the setting was on stays.
        if let Acquired::First(instance) = instance::acquire(directory)? {
            instance.on_show_request(waker(ctx));
            self.instance = Some(instance);
        }
        Ok(())
    }

    /// `has_tray` says whether there is an icon to come back from.
    pub fn update(&mut self, ctx: &egui::Context, start_minimized: bool, has_tray: bool) {
        // `eframe` shows the window after painting the first frame and carries
        // out the commands of that frame right after, so asking now keeps the
        // window from staying on screen for another frame.
        if start_minimized && self.updates == 0 {
            if has_tray {
                self.hide(ctx);
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            ctx.request_repaint();
        }
        self.updates = self.updates.saturating_add(1);
        if self
            .instance
            .as_ref()
            .is_some_and(Instance::take_show_request)
        {
            self.show(ctx);
        }
        if ctx.input(|i| i.viewport().close_requested()) && has_tray && !self.quitting {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide(ctx);
        }
    }
}
