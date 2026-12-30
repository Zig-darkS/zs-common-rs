//! "Show the console": a console window that prints the log file from its start
//! and then follows it.
//!
//! The window belongs to a second process of the same program, so closing it
//! leaves the application running. The application calls
//! [`run_follower_if_asked`] first thing in `main`.

use std::{
    env,
    ffi::OsStr,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

const FOLLOW: &str = "--follow-log";
const PERIOD: Duration = Duration::from_millis(200);
/// How long a closed window has to stay closed before it counts as the user's
/// wish: at sign-out the console goes away just before the application does.
const CLOSED_AFTER: Duration = Duration::from_secs(2);
/// How often to ask whether the window is still there.
const CHECK_PERIOD: Duration = Duration::from_millis(500);

/// If this process was started to be the console, shows the log until the
/// window is closed and never returns.
pub fn run_follower_if_asked() {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new(FOLLOW)) {
        return;
    }
    let (Some(path), title) = (args.next(), args.next()) else {
        return;
    };
    let title = title.map(|t| t.to_string_lossy().into_owned());
    // A GUI subsystem binary gets no console from the flag it was started with.
    crate::console::open();
    let result =
        open_screen(title.as_deref()).and_then(|mut screen| follow(path.as_ref(), &mut screen));
    std::process::exit(i32::from(result.is_err()));
}

/// The console itself. The inherited standard output may point nowhere.
#[cfg(windows)]
#[allow(unsafe_code)]
fn open_screen(title: Option<&str>) -> io::Result<File> {
    use windows_sys::Win32::System::Console::{SetConsoleOutputCP, SetConsoleTitleW};

    let screen = std::fs::OpenOptions::new().write(true).open("CONOUT$")?;
    let title: Vec<u16> = title
        .unwrap_or("Log")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: the title is null-terminated and outlives the call; neither call
    // has other requirements, and a failure only costs the looks.
    unsafe {
        SetConsoleOutputCP(65001);
        SetConsoleTitleW(title.as_ptr());
    }
    Ok(screen)
}

#[cfg(not(windows))]
fn open_screen(_title: Option<&str>) -> io::Result<io::Stdout> {
    Ok(io::stdout())
}

fn follow(path: &Path, screen: &mut impl Write) -> io::Result<()> {
    let mut position = 0;
    loop {
        position = copy_new(path, position, screen)?;
        thread::sleep(PERIOD);
    }
}

/// Writes what was added to the file since `position` and returns the new end.
/// A shorter file is a new one and is read from its start.
fn copy_new(path: &Path, position: u64, screen: &mut impl Write) -> io::Result<u64> {
    // The file may not exist yet, or be between two runs.
    let Ok(mut file) = File::open(path) else {
        return Ok(0);
    };
    let length = file.metadata()?.len();
    let position = if length < position { 0 } else { position };
    file.seek(SeekFrom::Start(position))?;
    let mut new = Vec::new();
    file.read_to_end(&mut new)?;
    screen.write_all(&new)?;
    screen.flush()?;
    Ok(position + new.len() as u64)
}

/// The console window as a switch.
#[derive(Default)]
pub struct Console {
    child: Option<Child>,
    closed_at: Option<Instant>,
}

impl Console {
    /// Opens or closes the window. Opening an open one does nothing.
    pub fn set(&mut self, shown: bool, log: &Path, title: &str) -> io::Result<()> {
        if !shown {
            self.close();
            return Ok(());
        }
        if self.child.is_some() {
            return Ok(());
        }
        self.closed_at = None;
        let mut command = Command::new(env::current_exe()?);
        command.arg(FOLLOW).arg(log).arg(title);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            command.creation_flags(CREATE_NEW_CONSOLE);
        }
        self.child = Some(command.spawn()?);
        Ok(())
    }

    /// When to call [`Console::closed_by_user`] again; `None` with no window.
    /// Closing the console sends the application no event, so an application
    /// that sleeps between events has to ask for this wake-up.
    pub fn next_check(&self) -> Option<Duration> {
        (self.child.is_some() || self.closed_at.is_some()).then_some(CHECK_PERIOD)
    }

    /// Returns `true` once when the user has closed the window.
    pub fn closed_by_user(&mut self) -> bool {
        if let Some(child) = &mut self.child
            && !matches!(child.try_wait(), Ok(None))
        {
            self.child = None;
            self.closed_at = Some(Instant::now());
        }
        if self
            .closed_at
            .is_some_and(|at| at.elapsed() >= CLOSED_AFTER)
        {
            self.closed_at = None;
            return true;
        }
        false
    }

    fn close(&mut self) {
        self.closed_at = None;
        if let Some(mut child) = self.child.take() {
            // It may have gone on its own already.
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earlier_and_new_lines_are_shown_once() {
        let path = env::temp_dir().join(format!("zs-common-log-{}", std::process::id()));
        let mut screen = Vec::new();
        assert_eq!(copy_new(&path, 0, &mut screen).expect("missing"), 0);
        std::fs::write(&path, "one\n").expect("write");
        let position = copy_new(&path, 0, &mut screen).expect("read");
        std::fs::write(&path, "one\ntwo\n").expect("write");
        let position = copy_new(&path, position, &mut screen).expect("read");
        std::fs::write(&path, "new\n").expect("write");
        copy_new(&path, position, &mut screen).expect("read");
        assert_eq!(screen, b"one\ntwo\nnew\n");
        let _ = std::fs::remove_file(path);
    }
}
