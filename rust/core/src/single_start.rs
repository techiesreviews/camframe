//! One CamFrame at a time (ADR 0050). The first copy holds a lock in its Preferences folder and listens on this
//! computer only. A second copy asks it to show the camera, and ends before it reads or saves Preferences.

use std::fs::{self, File, TryLockError};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const LOCK_FILE: &str = "running.lock";
/// The port of the running copy. A file of its own: Windows lets no other copy read a locked file.
const PORT_FILE: &str = "running.port";
const ASK: &str = "camframe show\n";
const ANSWER: &str = "camframe shown\n";
const LONGEST_LINE: u64 = 64;
const TRY_AGAIN: Duration = Duration::from_millis(50);
const TALK: Duration = Duration::from_millis(500);

/// How long a second copy tries to reach the first one, which may still be starting or just be ending.
pub const REACH: Duration = Duration::from_secs(3);

#[derive(Debug)]
pub enum Start {
    /// No other copy runs. Keep this for as long as the app runs.
    First(Running),
    /// Another copy runs. `shown` says whether it answered. This copy must end without saving.
    Second { shown: bool },
}

#[derive(Debug)]
pub struct Running {
    _lock: File,
    listener: Option<TcpListener>,
}

/// Finds out which copy this is, for the Preferences in `folder`. An error means the folder cannot hold a lock.
pub fn start(folder: &Path, reach: Duration) -> io::Result<Start> {
    fs::create_dir_all(folder)?;
    let port_file = folder.join(PORT_FILE);
    let lock = File::options().create(true).truncate(false).write(true).open(folder.join(LOCK_FILE))?;
    let until = Instant::now() + reach;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(Start::First(Running { _lock: lock, listener: listen(port_file) })),
            Err(TryLockError::Error(error)) => return Err(error),
            Err(TryLockError::WouldBlock) => {}
        }
        if ask_to_show(&port_file).is_ok() {
            return Ok(Start::Second { shown: true });
        }
        if Instant::now() >= until {
            return Ok(Start::Second { shown: false });
        }
        std::thread::sleep(TRY_AGAIN);
    }
}

/// Without a port the lock still keeps a second copy out; it only cannot ask for the camera.
fn listen(port_file: PathBuf) -> Option<TcpListener> {
    let open = || -> io::Result<TcpListener> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        fs::write(&port_file, listener.local_addr()?.port().to_string())?;
        Ok(listener)
    };
    open().inspect_err(|error| eprintln!("CamFrame: a second start cannot show this one: {error}")).ok()
}

fn ask_to_show(port_file: &Path) -> io::Result<()> {
    let port: u16 = fs::read_to_string(port_file)?.trim().parse().map_err(io::Error::other)?;
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), TALK)?;
    stream.set_write_timeout(Some(TALK))?;
    stream.write_all(ASK.as_bytes())?;
    // The number can be an old one that another program has by now, so only CamFrame's own answer counts.
    if line_from(&stream)? == ANSWER { Ok(()) } else { Err(io::Error::other("not CamFrame")) }
}

fn line_from(stream: &TcpStream) -> io::Result<String> {
    stream.set_read_timeout(Some(TALK))?;
    let mut line = String::new();
    BufReader::new(stream.take(LONGEST_LINE)).read_line(&mut line)?;
    Ok(line)
}

impl Running {
    /// Calls `show` each time CamFrame is started again, also for a start that came before this call.
    pub fn on_start_again(&mut self, show: impl Fn() + Send + 'static) {
        let Some(listener) = self.listener.take() else { return };
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                if line_from(&stream).is_ok_and(|line| line == ASK) {
                    show();
                    let _ = stream.write_all(ANSWER.as_bytes()); // the second copy may have given up by now
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const SHORT: Duration = Duration::from_millis(200);
    const LONG: Duration = Duration::from_secs(10);

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Folder {
            let folder = std::env::temp_dir().join(format!("camframe-single-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            Folder(folder)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn first(folder: &Folder) -> Running {
        match start(&folder.0, SHORT).unwrap() {
            Start::First(running) => running,
            other => panic!("expected the first copy, got {other:?}"),
        }
    }

    #[test]
    fn every_second_start_shows_the_first_copy_and_ends() {
        let folder = Folder::new("again");
        let mut running = first(&folder);
        let (tx, rx) = mpsc::channel();
        running.on_start_again(move || tx.send(()).unwrap());
        for _ in 0..3 {
            assert!(matches!(start(&folder.0, LONG).unwrap(), Start::Second { shown: true }));
            rx.recv_timeout(LONG).unwrap();
        }
        assert!(rx.try_recv().is_err(), "once for each start");
    }

    #[test]
    fn a_start_before_the_window_is_ready_is_kept() {
        let folder = Folder::new("early");
        let mut running = first(&folder);
        let path = folder.0.clone();
        let second = std::thread::spawn(move || start(&path, LONG).unwrap());
        std::thread::sleep(SHORT);
        let (tx, rx) = mpsc::channel();
        running.on_start_again(move || tx.send(()).unwrap());
        assert!(matches!(second.join().unwrap(), Start::Second { shown: true }));
        rx.recv_timeout(LONG).unwrap();
    }

    #[test]
    fn a_start_while_the_first_copy_ends_becomes_the_first() {
        let folder = Folder::new("ending");
        let running = first(&folder);
        let path = folder.0.clone();
        let second = std::thread::spawn(move || start(&path, LONG).unwrap());
        std::thread::sleep(SHORT);
        drop(running);
        assert!(matches!(second.join().unwrap(), Start::First(_)));
    }

    #[test]
    fn a_first_copy_that_does_not_answer_still_keeps_the_second_one_out() {
        let folder = Folder::new("silent");
        let _running = first(&folder);
        assert!(matches!(start(&folder.0, SHORT).unwrap(), Start::Second { shown: false }));
    }

    #[test]
    fn another_program_on_the_old_port_is_not_camframe() {
        let folder = Folder::new("stranger");
        let _running = first(&folder);
        let stranger = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        fs::write(folder.0.join(PORT_FILE), stranger.local_addr().unwrap().port().to_string()).unwrap();
        std::thread::spawn(move || {
            for mut stream in stranger.incoming().flatten() {
                let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
            }
        });
        assert!(matches!(start(&folder.0, SHORT).unwrap(), Start::Second { shown: false }));
    }

    #[test]
    fn copies_with_their_own_folder_run_side_by_side() {
        let (one, two) = (Folder::new("one"), Folder::new("two"));
        let _one = first(&one);
        let _two = first(&two);
    }

    #[test]
    fn a_folder_that_cannot_hold_a_lock_is_an_error() {
        let folder = Folder::new("file");
        fs::write(&folder.0, "not a folder").unwrap();
        assert!(start(&folder.0, SHORT).is_err());
        fs::remove_file(&folder.0).unwrap();
    }
}
