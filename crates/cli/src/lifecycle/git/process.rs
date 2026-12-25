//! Owned local Git children and pipes. One shared operation deadline; cleanup has
//! its own short, bounded grace period. No process-wide or filesystem watchdog.
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};

// An unverified child identity or incomplete cleanup cannot authorize another
// Git child in this process. A new process may establish fresh ownership.
static CLEANUP_UNCERTAIN: AtomicBool = AtomicBool::new(false);
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(super) struct Deadline(Instant);
impl Deadline {
    pub(super) fn after(duration: Duration) -> Self {
        Self(Instant::now() + duration)
    }
    fn remaining(self) -> io::Result<Duration> {
        self.0
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(timeout)
    }
}
fn timeout() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "local Git operation deadline exceeded",
    )
}
fn nonblocking(fd: RawFd) -> io::Result<()> {
    // SAFETY: fd is borrowed from a live owned child pipe.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: retain the original flags and add non-blocking mode on that pipe.
    if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn ready(fd: RawFd, events: libc::c_short, deadline: Deadline) -> io::Result<()> {
    loop {
        let millis = deadline
            .remaining()?
            .as_nanos()
            .div_ceil(1_000_000)
            .min(i32::MAX as u128) as i32;
        let mut p = libc::pollfd {
            fd,
            events,
            revents: 0,
        };
        // SAFETY: one initialized writable pollfd; kernel does not retain it.
        let n = unsafe { libc::poll(&mut p, 1, millis) };
        if n < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if n == 0 {
            return Err(timeout());
        }
        if p.revents & libc::POLLNVAL != 0 {
            return Err(io::Error::other("invalid Git pipe"));
        }
        // HUP may coexist with readable buffered bytes. The next actual read
        // must observe those bytes or EOF; a writer receives the real pipe error.
        if p.revents & (events | libc::POLLHUP | libc::POLLERR) != 0 {
            return Ok(());
        }
    }
}

pub(super) struct Pipe<T> {
    inner: T,
    deadline: Deadline,
}
impl<T: AsRawFd> Pipe<T> {
    fn new(inner: T, deadline: Deadline) -> io::Result<Self> {
        nonblocking(inner.as_raw_fd())?;
        Ok(Self { inner, deadline })
    }
    fn retry<U>(
        &mut self,
        events: libc::c_short,
        mut op: impl FnMut(&mut T) -> io::Result<U>,
    ) -> io::Result<U> {
        loop {
            self.deadline.remaining()?;
            match op(&mut self.inner) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    ready(self.inner.as_raw_fd(), events, self.deadline)?
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => return result,
            }
        }
    }
}
impl<T: Read + AsRawFd> Read for Pipe<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        self.retry(libc::POLLIN, |inner| inner.read(buf))
    }
}
impl<T: Write + AsRawFd> Write for Pipe<T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        self.retry(libc::POLLOUT, |inner| inner.write(buf))
    }
    fn flush(&mut self) -> io::Result<()> {
        self.retry(libc::POLLOUT, Write::flush)
    }
}

/// The direct child is the only process we reap. Group signals are permitted
/// only while its original PID is owned and unreaped and its PGID matches.
pub(super) struct GitChild {
    child: Child,
    deadline: Deadline,
    reaped: bool,
    cleanup_attempted: bool,
    group_uncertain: bool,
    ownership_uncertain: bool,
}
impl GitChild {
    pub(super) fn spawn(command: &mut Command, deadline: Deadline) -> io::Result<Self> {
        deadline.remaining()?;
        if CLEANUP_UNCERTAIN.load(Ordering::Acquire) {
            return Err(io::Error::other("prior Git child cleanup uncertain"));
        }
        command.process_group(0);
        Ok(Self {
            child: command.spawn()?,
            deadline,
            reaped: false,
            cleanup_attempted: false,
            group_uncertain: false,
            ownership_uncertain: false,
        })
    }
    pub(super) fn stdout(&mut self) -> io::Result<Pipe<ChildStdout>> {
        Pipe::new(
            self.child
                .stdout
                .take()
                .ok_or_else(|| io::Error::other("missing Git stdout"))?,
            self.deadline,
        )
    }
    pub(super) fn stdin(&mut self) -> io::Result<Pipe<ChildStdin>> {
        Pipe::new(
            self.child
                .stdin
                .take()
                .ok_or_else(|| io::Error::other("missing Git stdin"))?,
            self.deadline,
        )
    }
    fn poll_exit(&mut self, deadline: Deadline) -> io::Result<ExitStatus> {
        loop {
            deadline.remaining()?;
            let observed = match self.child.try_wait() {
                Ok(value) => value,
                Err(error) => {
                    // A failed wait cannot prove we still own this PID. In
                    // particular ECHILD must never lead to a guessed group kill.
                    self.ownership_uncertain = true;
                    CLEANUP_UNCERTAIN.store(true, Ordering::Release);
                    return Err(error);
                }
            };
            if let Some(status) = observed {
                self.reaped = true;
                let pid = i32::try_from(self.child.id())
                    .map_err(|_| io::Error::other("invalid owned child PID"))?;
                // A zero-signal existence check does not signal a reaped leader
                // or any group. Persistent/uncertain group identity is a hold;
                // do not send new signals after reaping.
                let absent = unsafe { libc::kill(-pid, 0) } < 0
                    && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
                if !absent || self.group_uncertain {
                    self.group_uncertain = true;
                    CLEANUP_UNCERTAIN.store(true, Ordering::Release);
                    return Err(io::Error::other("Git child group cleanup uncertain"));
                }
                return Ok(status);
            }
            std::thread::sleep(deadline.remaining()?.min(Duration::from_millis(10)));
        }
    }
    pub(super) fn wait(&mut self) -> io::Result<ExitStatus> {
        self.poll_exit(self.deadline)
    }
    fn group_hold(&mut self) -> io::Error {
        self.group_uncertain = true;
        CLEANUP_UNCERTAIN.store(true, Ordering::Release);
        io::Error::other("Git child group identity uncertain")
    }

    // Observe the exact direct child without releasing its PID while group
    // signals remain possible. A zombie may be invisible to getpgid on macOS.
    fn probe_owned_exit(&mut self, pid: i32, deadline: Deadline) -> io::Result<bool> {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let result = (|| {
            loop {
                deadline.remaining()?;
                // SAFETY: initialized signal-information storage; waitid writes
                // it for the exact direct child only, without reaping it.
                let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
                let rc = unsafe {
                    libc::waitid(
                        libc::P_PID,
                        pid as libc::id_t,
                        &mut info,
                        libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
                    )
                };
                if rc == 0 {
                    // SAFETY: waitid succeeded and info was zero-initialized.
                    let observed = unsafe { info.si_pid() };
                    return match observed {
                        0 => Ok(false),
                        p if p == pid => Ok(true),
                        _ => Err(io::Error::other("unexpected Git child wait identity")),
                    };
                }
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::Interrupted {
                    return Err(error);
                }
            }
        })();
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        let result: io::Result<bool> = (|| {
            let _ = pid;
            deadline.remaining()?;
            // On other Unix targets use Rust's exact child observation.
            // If it consumes the exit, subsequent signals are forbidden.
            let exited = self.child.try_wait()?.is_some();
            self.reaped = exited;
            Ok(exited)
        })();
        if result.is_err() {
            self.ownership_uncertain = true;
            CLEANUP_UNCERTAIN.store(true, Ordering::Release);
        }
        result
    }

    fn signal_owned(&mut self, sig: libc::c_int, deadline: Deadline) -> io::Result<()> {
        if self.ownership_uncertain {
            return Err(io::Error::other("Git child ownership uncertain"));
        }
        if self.reaped {
            return Ok(());
        }
        if self.group_uncertain {
            return Err(io::Error::other("Git child group identity uncertain"));
        }
        let pid = i32::try_from(self.child.id())
            .map_err(|_| io::Error::other("invalid owned child PID"))?;
        let exited = self.probe_owned_exit(pid, deadline)?;
        if self.reaped {
            return Ok(());
        }
        // SAFETY: exact direct child ownership was observed without reaping.
        let pgid = unsafe { libc::getpgid(pid) };
        let missing = pgid < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
        if pgid == pid {
            // SAFETY: the original, unreaped leader's group was just proved.
            if unsafe { libc::kill(-pid, sig) } == 0 {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ESRCH)
                && (exited || self.probe_owned_exit(pid, deadline)?)
            {
                // Not a general ESRCH waiver: the exact child exited and
                // poll_exit must still reap it and prove group absence.
                return Ok(());
            }
            let _ = self.group_hold();
            return Err(error);
        }
        if missing && (exited || self.probe_owned_exit(pid, deadline)?) {
            // Darwin may hide the exited leader before wait consumes it. Do
            // not guess a group signal; poll_exit must prove group absence.
            return Ok(());
        }
        // The group changed or remains unproved while the owned child lives.
        // Preserve the existing direct-child-only fallback; never guess PGID.
        let error = self.group_hold();
        if pgid >= 0 && !exited {
            let _ = self.child.kill();
        }
        Err(error)
    }
    pub(super) fn abort(&mut self) -> io::Result<()> {
        if self.ownership_uncertain {
            return Err(io::Error::other("Git child ownership uncertain"));
        }
        if self.reaped {
            return if self.group_uncertain {
                Err(io::Error::other("Git child group cleanup uncertain"))
            } else {
                Ok(())
            };
        }
        if self.cleanup_attempted {
            return Err(io::Error::other("Git child cleanup already attempted"));
        }
        self.cleanup_attempted = true;
        self.child.stdin.take();
        self.child.stdout.take();
        // Observe exact ownership without reaping between group signals on
        // Linux/macOS, retaining PID identity across the grace period.
        let cleanup = Deadline::after(Duration::from_millis(1025));
        let term = self.signal_owned(libc::SIGTERM, cleanup);
        std::thread::sleep(Duration::from_millis(25));
        let kill = self.signal_owned(libc::SIGKILL, cleanup);
        let drained = self.poll_exit(cleanup);
        if drained.is_err() || term.is_err() || kill.is_err() {
            CLEANUP_UNCERTAIN.store(true, Ordering::Release);
        }
        drained?;
        term?;
        kill?;
        Ok(())
    }
}
impl Drop for GitChild {
    fn drop(&mut self) {
        if !self.reaped && !self.cleanup_attempted && !self.ownership_uncertain {
            let _ = self.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    #[test]
    fn silent_owned_child_pipe_has_an_absolute_deadline() {
        let started = Instant::now();
        let mut child = GitChild::spawn(
            Command::new("/bin/sleep").arg("30").stdout(Stdio::piped()),
            Deadline::after(Duration::from_millis(100)),
        )
        .unwrap();
        let mut output = child.stdout().unwrap();
        let mut byte = [0];
        assert_eq!(
            output.read(&mut byte).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        drop(output);
        child.abort().unwrap();
        assert!(child.reaped);
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn child_exit_wait_uses_the_same_expiring_budget() {
        let mut child = GitChild::spawn(
            Command::new("/bin/sleep").arg("30"),
            Deadline::after(Duration::from_millis(100)),
        )
        .unwrap();
        assert_eq!(child.wait().unwrap_err().kind(), io::ErrorKind::TimedOut);
        child.abort().unwrap();
        assert!(child.reaped);
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn exited_unreaped_child_can_be_cleaned_without_poisoning_future_spawns() {
        let deadline = Deadline::after(Duration::from_secs(2));
        let mut child = GitChild::spawn(Command::new("/bin/sh").args(["-c", "exit 0"]), deadline)
            .unwrap();
        let pid = i32::try_from(child.child.id()).unwrap();
        while !child.probe_owned_exit(pid, deadline).unwrap() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!child.reaped);
        // An expired budget stays expired even for an exited, unreaped child.
        child.deadline = Deadline(Instant::now());
        assert_eq!(child.wait().unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(!child.reaped);
        child.abort().unwrap();
        assert!(child.reaped);
        let mut next = GitChild::spawn(Command::new("/bin/sh").args(["-c", "exit 0"]), deadline)
            .unwrap();
        assert!(next.wait().unwrap().success());
    }

    #[test]
    fn term_ignoring_child_is_killed_and_reaped() {
        use std::os::unix::process::ExitStatusExt;
        let deadline = Deadline::after(Duration::from_secs(2));
        let mut child = GitChild::spawn(
            Command::new("/bin/sh")
                .args(["-c", "trap '' TERM; printf x; exec sleep 30"])
                .stdout(Stdio::piped()),
            deadline,
        )
        .unwrap();
        let mut output = child.stdout().unwrap();
        let mut ready = [0];
        output.read_exact(&mut ready).unwrap();
        assert_eq!(&ready, b"x");
        drop(output);
        child.abort().unwrap();
        assert!(child.reaped);
        assert_eq!(
            child.child.try_wait().unwrap().unwrap().signal(),
            Some(libc::SIGKILL)
        );
    }

    #[test]
    fn saturated_owned_input_has_a_deadline() {
        let mut child = GitChild::spawn(
            Command::new("/bin/sleep").arg("30").stdin(Stdio::piped()),
            Deadline::after(Duration::from_millis(150)),
        )
        .unwrap();
        let mut input = child.stdin().unwrap();
        assert_eq!(
            input.write_all(&vec![0; 1024 * 1024]).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        drop(input);
        child.abort().unwrap();
        assert!(child.reaped);
    }

    #[test]
    fn sequential_commands_do_not_get_fresh_budgets() {
        // Check the absolute Instant directly; do not make a short first
        // child's successful exit depend on runner scheduling latency.
        let deadline = Deadline::after(Duration::from_secs(3));
        let mut first = GitChild::spawn(
            Command::new("/bin/sh").args(["-c", "exit 0"]),
            deadline,
        )
        .unwrap();
        assert_eq!(first.deadline.0, deadline.0);
        assert!(first.wait().unwrap().success());
        assert!(first.reaped);
        let mut second = GitChild::spawn(Command::new("/bin/sleep").arg("30"), deadline).unwrap();
        assert_eq!(second.deadline.0, deadline.0);
        assert_eq!(second.wait().unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            deadline.remaining().unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        second.abort().unwrap();
        assert!(second.reaped);
        let expired = GitChild::spawn(Command::new("/bin/sh").args(["-c", "exit 0"]), deadline)
            .err()
            .expect("an expired shared deadline must refuse another command");
        assert_eq!(expired.kind(), io::ErrorKind::TimedOut);
    }

    #[test]
    fn partial_response_does_not_reset_read_deadline() {
        use std::io::{BufRead, BufReader};
        let mut child = GitChild::spawn(
            Command::new("/bin/sh")
                .args(["-c", "printf 'partial'; exec sleep 30"])
                .stdout(Stdio::piped()),
            Deadline::after(Duration::from_millis(300)),
        )
        .unwrap();
        let mut output = BufReader::new(child.stdout().unwrap());
        let mut header = Vec::new();
        assert_eq!(
            output.read_until(b'\n', &mut header).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(header, b"partial");
        drop(output);
        child.abort().unwrap();
    }

    #[test]
    fn lost_child_ownership_refuses_signals_and_future_git_spawns() {
        const CHILD: &str = "CODEWEAVE_GIT_OWNERSHIP_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            // Isolate the intentional permanent process-local latch from the
            // other tests. The child test only reaps its own exact PID.
            let result = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "lifecycle::git::process::tests::lost_child_ownership_refuses_signals_and_future_git_spawns"])
                .env(CHILD, "1")
                .output().unwrap();
            assert!(
                result.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            );
            let stdout = String::from_utf8_lossy(&result.stdout);
            assert!(stdout.contains("running 1 test"));
            assert!(stdout.contains("test lifecycle::git::process::tests::lost_child_ownership_refuses_signals_and_future_git_spawns ... ok"));
            assert!(stdout.contains("1 passed; 0 failed"));
            return;
        }
        let child = GitChild::spawn(
            Command::new("/bin/sh").args(["-c", "exit 0"]),
            Deadline::after(Duration::from_secs(2)),
        )
        .unwrap();
        let pid = i32::try_from(child.child.id()).unwrap();
        let mut status = 0;
        // SAFETY: this test deliberately consumes only the exact owned PID to
        // model loss of the Child's wait ownership; no arbitrary process wait.
        assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
        // The test intentionally consumed the real child. Even a mutation of
        // the ownership guard must not cause Drop to signal a recycled PID.
        let mut child = std::mem::ManuallyDrop::new(child);
        // Observe the lost ownership before invoking cleanup: a mutation of
        // the probe must fail here rather than exercise a guessed signal.
        assert!(child
            .probe_owned_exit(pid, Deadline::after(Duration::from_secs(1)))
            .is_err());
        assert!(child.ownership_uncertain);
        assert!(child.abort().is_err());
        assert!(child.wait().is_err());
        assert!(GitChild::spawn(
            Command::new("/bin/sh").args(["-c", "exit 0"]),
            Deadline::after(Duration::from_secs(1))
        )
        .is_err());
    }

    #[test]
    fn closed_pipe_delivers_buffered_data_then_eof() {
        let mut child = GitChild::spawn(
            Command::new("/bin/sh")
                .args(["-c", "printf 'hello'"])
                .stdout(Stdio::piped()),
            Deadline::after(Duration::from_secs(3)),
        )
        .unwrap();
        let mut output = child.stdout().unwrap();
        let mut text = String::new();
        output.read_to_string(&mut text).unwrap();
        assert_eq!(text, "hello");
        drop(output);
        assert!(child.wait().unwrap().success());
    }
}
