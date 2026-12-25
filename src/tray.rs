//! The icon in the notification area, with a menu the application describes.

/// Whether [`Tray::new`] can work here.
pub const SUPPORTED: bool = cfg!(windows);

/// One line of the menu.
#[derive(Clone, Debug)]
pub enum Entry {
    Item {
        id: &'static str,
        label: String,
    },
    Check {
        id: &'static str,
        label: String,
        checked: bool,
    },
    Separator,
}

/// What the user did with the icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// A left click: bring the window back.
    Clicked,
    /// A menu entry, by its id.
    Menu(String),
}

#[cfg(any(windows, tray_check))]
mod imp {
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex, Once, PoisonError};

    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    use super::{Entry, TrayEvent};
    use crate::PlatformError;

    type Listener = (Sender<TrayEvent>, Arc<dyn Fn() + Send + Sync>);

    /// The icon on screen. The system takes one event handler per process, so
    /// a rebuilt icon (a new language) only swaps what that handler talks to.
    static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

    fn deliver(event: TrayEvent) {
        let listener = LISTENER.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((sender, wake)) = listener.as_ref() {
            // The receiver is gone only while the icon is being removed.
            let _ = sender.send(event);
            wake();
        }
    }

    fn listen() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
                deliver(TrayEvent::Menu(event.id.0));
            })));
            TrayIconEvent::set_event_handler(Some(|event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    deliver(TrayEvent::Clicked);
                }
            }));
        });
    }

    /// A visible tray icon. Dropping it removes the icon.
    pub struct Tray {
        _icon: TrayIcon,
        items: Vec<(&'static str, MenuItem)>,
        checks: Vec<(&'static str, CheckMenuItem)>,
        events: Receiver<TrayEvent>,
    }

    fn fail(reason: impl std::fmt::Display) -> PlatformError {
        PlatformError::System {
            what: "cannot create the tray icon",
            reason: reason.to_string(),
        }
    }

    impl Tray {
        /// Shows the icon. Call it on the thread that runs the window, which
        /// also delivers the icon's messages. `wake` runs after every event.
        pub fn new(
            tooltip: &str,
            rgba: Vec<u8>,
            size: u32,
            entries: &[Entry],
            wake: impl Fn() + Send + Sync + 'static,
        ) -> Result<Self, PlatformError> {
            let menu = Menu::new();
            let (mut items, mut checks) = (Vec::new(), Vec::new());
            for entry in entries {
                match entry {
                    Entry::Item { id, label } => {
                        let item = MenuItem::with_id(*id, label, true, None);
                        menu.append(&item).map_err(fail)?;
                        items.push((*id, item));
                    }
                    Entry::Check { id, label, checked } => {
                        let item = CheckMenuItem::with_id(*id, label, true, *checked, None);
                        menu.append(&item).map_err(fail)?;
                        checks.push((*id, item));
                    }
                    Entry::Separator => menu
                        .append(&PredefinedMenuItem::separator())
                        .map_err(fail)?,
                }
            }
            let icon = Icon::from_rgba(rgba, size, size).map_err(fail)?;
            let icon = TrayIconBuilder::new()
                .with_icon(icon)
                .with_tooltip(tooltip)
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .map_err(fail)?;
            let (sender, events) = channel();
            *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) =
                Some((sender, Arc::new(wake)));
            listen();
            Ok(Self {
                _icon: icon,
                items,
                checks,
                events,
            })
        }

        pub fn set_label(&self, id: &str, label: &str) {
            if let Some((_, item)) = self.items.iter().find(|(i, _)| *i == id) {
                item.set_text(label);
            }
        }

        pub fn set_checked(&self, id: &str, checked: bool) {
            if let Some((_, item)) = self.checks.iter().find(|(i, _)| *i == id)
                && item.is_checked() != checked
            {
                item.set_checked(checked);
            }
        }

        /// The next event, if any.
        pub fn poll(&self) -> Option<TrayEvent> {
            self.events.try_recv().ok()
        }
    }
}

#[cfg(not(any(windows, tray_check)))]
mod imp {
    use super::{Entry, TrayEvent};
    use crate::PlatformError;

    /// Never exists on this system.
    pub enum Tray {}

    impl Tray {
        /// Always fails here.
        pub fn new(
            _tooltip: &str,
            _rgba: Vec<u8>,
            _size: u32,
            _entries: &[Entry],
            _wake: impl Fn() + Send + Sync + 'static,
        ) -> Result<Self, PlatformError> {
            Err(PlatformError::Unsupported("the tray icon"))
        }

        pub fn set_label(&self, _id: &str, _label: &str) {
            match *self {}
        }

        pub fn set_checked(&self, _id: &str, _checked: bool) {
            match *self {}
        }

        pub fn poll(&self) -> Option<TrayEvent> {
            match *self {}
        }
    }
}

pub use imp::Tray;
