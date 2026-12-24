//! One running window per user.
//!
//! The first process holds a lock on a file in its data directory and listens
//! on a loopback port written next to it. A second process finds the lock
//! taken, asks the first one to show its window and exits.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

const LOCK_FILE: &str = "instance.lock";
const PORT_FILE: &str = "instance.port";
const SHOW: &[u8; 4] = b"show";
const TIMEOUT: Duration = Duration::from_millis(500);

type Waker = Arc<Mutex<Option<Box<dyn Fn() + Send>>>>;

/// The claim of being the only instance. Dropping it releases the claim.
pub struct Instance {
    /// Locked for as long as this value lives.
    _lock: File,
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    asked: Arc<AtomicBool>,
    waker: Waker,
    thread: Option<thread::JoinHandle<()>>,
}

/// What [`acquire`] found.
pub enum Acquired {
    /// This process is the only one.
    First(Instance),
    /// Another process holds the claim and has been asked to show itself.
    Other,
}

/// Claims `directory`, or wakes the process that already has it.
pub fn acquire(directory: &Path) -> io::Result<Acquired> {
    std::fs::create_dir_all(directory)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join(LOCK_FILE))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            // The window may still be unreachable; exiting is right anyway.
            if let Err(err) = show_other(directory) {
                tracing::warn!("cannot reach the running instance: {err}");
            }
            return Ok(Acquired::Other);
        }
        Err(TryLockError::Error(err)) => return Err(err),
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let address = listener.local_addr()?;
    std::fs::write(directory.join(PORT_FILE), address.port().to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::new(AtomicBool::new(false));
    let waker = Waker::default();
    let thread = {
        let (stop, asked, waker) = (Arc::clone(&stop), Arc::clone(&asked), Arc::clone(&waker));
        thread::Builder::new()
            .name("single-instance".to_owned())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(mut stream) = stream else {
                        continue;
                    };
                    let mut request = [0; 4];
                    if stream.set_read_timeout(Some(TIMEOUT)).is_ok()
                        && stream.read_exact(&mut request).is_ok()
                        && &request == SHOW
                    {
                        asked.store(true, Ordering::SeqCst);
                        let waker = waker.lock().unwrap_or_else(PoisonError::into_inner);
                        if let Some(wake) = waker.as_ref() {
                            wake();
                        }
                    }
                }
            })?
    };
    Ok(Acquired::First(Instance {
        _lock: lock,
        address,
        stop,
        asked,
        waker,
        thread: Some(thread),
    }))
}

fn show_other(directory: &Path) -> io::Result<()> {
    let text = std::fs::read_to_string(directory.join(PORT_FILE))?;
    let port: u16 = text
        .trim()
        .parse()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad port file"))?;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&address, TIMEOUT)?.write_all(SHOW)
}

impl Instance {
    /// Called from another thread whenever a second process asks for the window.
    pub fn on_show_request(&self, wake: impl Fn() + Send + 'static) {
        let mut waker = self.waker.lock().unwrap_or_else(PoisonError::into_inner);
        *waker = Some(Box::new(wake));
    }

    /// Whether the window was asked for since the last call.
    pub fn take_show_request(&self) -> bool {
        self.asked.swap(false, Ordering::SeqCst)
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Unblocks `accept`; without it the thread is left waiting.
        if TcpStream::connect_timeout(&self.address, TIMEOUT).is_ok()
            && let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!("the single-instance thread panicked");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_second_claim_wakes_the_first_and_release_frees_it() {
        let directory =
            std::env::temp_dir().join(format!("zs-common-instance-{}", std::process::id()));
        let Acquired::First(first) = acquire(&directory).expect("claim") else {
            panic!("the directory was free");
        };
        assert!(!first.take_show_request());
        assert!(matches!(acquire(&directory), Ok(Acquired::Other)));

        let start = Instant::now();
        while !first.take_show_request() {
            assert!(start.elapsed() < Duration::from_secs(5), "no show request");
            thread::sleep(Duration::from_millis(5));
        }

        drop(first);
        assert!(matches!(acquire(&directory), Ok(Acquired::First(_))));
        let _ = std::fs::remove_dir_all(directory);
    }
}
