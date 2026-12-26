//! Commands with and without a terminal, in the same way on Linux and macOS.
//! `script` has other options on each of them, and macOS has no `setsid`.

use std::fs::{File, OpenOptions};
use std::io::{Error, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::{Command, Output, Stdio};

use rustix::io::FdFlags;
use rustix::pty::OpenptFlags;

/// Run it in a session of its own, which has no terminal even if the tests have one.
pub fn without(mut command: Command) -> std::io::Result<Output> {
    // SAFETY: the closure only makes a system call, which is allowed after a fork.
    unsafe {
        command.pre_exec(|| {
            rustix::process::setsid()?;
            Ok(())
        });
    }
    command.output()
}

/// Run it on a new terminal, where somebody types `input` and then ends the input.
/// All that the terminal shows is in `stdout`, with the input.
pub fn with(mut command: Command, input: &str) -> std::io::Result<Output> {
    let master = rustix::pty::openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
    // macOS has no flag for this when it opens a terminal
    rustix::io::fcntl_setfd(&master, FdFlags::CLOEXEC)?;
    rustix::pty::grantpt(&master)?;
    rustix::pty::unlockpt(&master)?;
    let name = rustix::pty::ptsname(&master, Vec::new())?;
    let terminal = OpenOptions::new()
        .read(true)
        .write(true)
        .open(std::ffi::OsStr::from_bytes(name.as_bytes()))?;
    command
        .stdin(terminal.try_clone()?)
        .stdout(terminal.try_clone()?)
        .stderr(Stdio::from(terminal));
    // SAFETY: the closure only makes system calls, which are allowed after a fork.
    unsafe {
        command.pre_exec(|| {
            rustix::process::setsid()?;
            // so that `/dev/tty` is this terminal
            rustix::process::ioctl_tiocsctty(rustix::stdio::stdin())?;
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    // It has the terminal open, too, and the output would never end.
    drop(command);

    let mut master = File::from(master);
    // The last character is Ctrl+D.
    master.write_all(format!("{input}\n\u{4}").as_bytes())?;
    let mut stdout = Vec::new();
    match master.read_to_end(&mut stdout) {
        // how Linux says that nobody has the terminal open any more
        Err(error) if !is_closed(&error) => return Err(error),
        _ => {}
    }
    Ok(Output {
        status: child.wait()?,
        stdout,
        stderr: Vec::new(),
    })
}

fn is_closed(error: &Error) -> bool {
    error.raw_os_error() == Some(rustix::io::Errno::IO.raw_os_error())
}
