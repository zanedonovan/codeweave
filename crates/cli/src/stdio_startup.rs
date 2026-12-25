//! Initial inherited pipe or local stream readiness only; no byte consumption, SDK parsing, or process supervision.
use anyhow::Result;

pub(crate) fn admit() -> Result<bool> {
    #[cfg(unix)]
    {
        unix::admit()
    }
    #[cfg(not(unix))]
    {
        Ok(true)
    }
}

#[cfg(unix)]
mod unix {
    use anyhow::{bail, ensure, Context, Result};
    use rustix::fs::{fstat, FileType};
    use std::{
        ffi::OsStr,
        io,
        os::fd::{AsFd, AsRawFd, BorrowedFd},
        time::{Duration, Instant},
    };

    const TIMEOUT_ENV: &str = "SPANNERCG_STARTUP_HANDSHAKE_TIMEOUT_MS";
    const DEFAULT_MS: u64 = 900_000;
    const MAX_MS: u64 = 86_400_000;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Admission {
        Ready,
        Bypass,
        TimedOut,
    }

    fn timeout(raw: Option<&OsStr>) -> Result<Duration> {
        let Some(raw) = raw else {
            return Ok(Duration::from_millis(DEFAULT_MS));
        };
        let s = raw
            .to_str()
            .context("stdio startup timeout must be ASCII decimal milliseconds")?;
        ensure!(
            !s.is_empty() && s.len() <= 8 && s.bytes().all(|b| b.is_ascii_digit()),
            "stdio startup timeout must be 1–8 ASCII decimal digits"
        );
        let ms = s.parse::<u64>().context("invalid stdio startup timeout")?;
        ensure!(ms <= MAX_MS, "stdio startup timeout exceeds 86400000 ms");
        Ok(Duration::from_millis(ms))
    }

    fn unix_address(fd: BorrowedFd<'_>, peer: bool) -> bool {
        // SAFETY: sockaddr_storage is a C numeric/address buffer; zero is a valid
        // initialized representation. Only its returned family is inspected.
        let mut addr: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
        let mut len = std::mem::size_of_val(&addr) as libc::socklen_t;
        let p = (&mut addr as *mut libc::sockaddr_storage).cast::<libc::sockaddr>();
        // SAFETY: fd is borrowed and the initialized writable buffer has length len.
        // Both calls only observe existing metadata; no connection or data transfer.
        let rc = unsafe {
            if peer {
                libc::getpeername(fd.as_raw_fd(), p, &mut len)
            } else {
                libc::getsockname(fd.as_raw_fd(), p, &mut len)
            }
        };
        let needed = std::mem::offset_of!(libc::sockaddr_storage, ss_family)
            + std::mem::size_of::<libc::sa_family_t>();
        rc == 0
            && (len as usize) >= needed
            && (len as usize) <= std::mem::size_of_val(&addr)
            && libc::c_int::from(addr.ss_family) == libc::AF_UNIX
    }

    fn local_stream_socket(fd: BorrowedFd<'_>) -> bool {
        let mut kind: libc::c_int = 0;
        let mut len = std::mem::size_of_val(&kind) as libc::socklen_t;
        // SAFETY: fd is borrowed; kind/len are initialized writable buffers.
        let rc = unsafe {
            libc::getsockopt(
                fd.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_TYPE,
                (&mut kind as *mut libc::c_int).cast(),
                &mut len,
            )
        };
        if rc != 0 || len as usize != std::mem::size_of_val(&kind) || kind != libc::SOCK_STREAM {
            return false;
        }
        unix_address(fd, false) && unix_address(fd, true)
    }

    fn admitted_stream(fd: BorrowedFd<'_>) -> Result<bool> {
        let st = fstat(fd).context("could not inspect inherited stdin")?;
        Ok(match FileType::from_raw_mode(st.st_mode) {
            FileType::Fifo => true,
            FileType::Socket => local_stream_socket(fd),
            _ => false,
        })
    }

    fn wait(fd: BorrowedFd<'_>, duration: Duration) -> Result<Admission> {
        if duration.is_zero() {
            return Ok(Admission::Bypass);
        }
        let deadline = Instant::now()
            .checked_add(duration)
            .context("invalid startup deadline")?;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(Admission::TimedOut);
            }
            // Ceil a submillisecond remainder; do not time out before the deadline.
            let ms = remaining
                .as_nanos()
                .div_ceil(1_000_000)
                .min(i32::MAX as u128) as i32;
            let mut p = libc::pollfd {
                fd: fd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: fd remains borrowed/live; p addresses one initialized descriptor.
            // poll consumes no data and leaves fd flags unchanged.
            let n = unsafe { libc::poll(&mut p, 1, ms) };
            if n < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error).context("stdio startup readiness failed");
            }
            if n == 0 {
                continue;
            }
            ensure!(
                p.revents & (libc::POLLNVAL | libc::POLLERR) == 0,
                "stdio startup readiness failed"
            );
            if p.revents & (libc::POLLIN | libc::POLLHUP) != 0 {
                return Ok(Admission::Ready);
            }
            bail!("unexpected stdio readiness event");
        }
    }

    fn gate(fd: BorrowedFd<'_>, raw: Option<&OsStr>) -> Result<Admission> {
        if !admitted_stream(fd)? {
            return Ok(Admission::Bypass);
        }
        wait(fd, timeout(raw)?)
    }

    pub(super) fn admit() -> Result<bool> {
        let stdin = io::stdin();
        let raw = std::env::var_os(TIMEOUT_ENV);
        if gate(stdin.as_fd(), raw.as_deref())? == Admission::TimedOut {
            eprintln!("No MCP traffic since startup; exiting standalone stdio.");
            return Ok(false);
        }
        Ok(true)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::{
            io::{Read, Write},
            os::unix::ffi::OsStrExt,
        };

        #[test]
        fn strict_timeout_grammar_and_disable() {
            let parse = |s: &str| timeout(Some(OsStr::new(s)));
            assert_eq!(timeout(None).unwrap(), Duration::from_millis(DEFAULT_MS));
            assert_eq!(parse("0").unwrap(), Duration::ZERO);
            for (s, ms) in [("1", 1), ("001000", 1000), ("86400000", MAX_MS)] {
                assert_eq!(parse(s).unwrap(), Duration::from_millis(ms));
            }
            for s in [
                "",
                "-1",
                "+1",
                "1.5",
                "1e3",
                " 100 ",
                "９",
                "86400001",
                "100000000",
                "garbage",
            ] {
                assert!(parse(s).is_err(), "{s}");
            }
            assert!(timeout(Some(OsStr::from_bytes(b"\xff"))).is_err());
        }

        #[test]
        fn untouched_pipe_byte_and_eof() {
            let (mut r, mut w) = io::pipe().unwrap();
            let raw = Some(OsStr::new("100"));
            w.write_all(b"xy").unwrap();
            let flags = rustix::fs::fcntl_getfl(r.as_fd()).unwrap();
            assert_eq!(gate(r.as_fd(), raw).unwrap(), Admission::Ready);
            assert_eq!(rustix::fs::fcntl_getfl(r.as_fd()).unwrap(), flags);
            let mut b = [0];
            r.read_exact(&mut b).unwrap();
            assert_eq!(&b, b"x");
            r.read_exact(&mut b).unwrap();
            assert_eq!(&b, b"y");
            drop(w);
            assert_eq!(gate(r.as_fd(), raw).unwrap(), Admission::Ready);
            assert_eq!(r.read(&mut b).unwrap(), 0);
        }

        #[test]
        fn connected_unix_stream_matches_pipe_without_consuming_data() {
            use std::os::unix::net::UnixStream;
            let (mut r, mut w) = UnixStream::pair().unwrap();
            let start = Instant::now();
            assert_eq!(
                gate(r.as_fd(), Some(OsStr::new("25"))).unwrap(),
                Admission::TimedOut
            );
            assert!(start.elapsed() >= Duration::from_millis(25));
            w.write_all(b"xy").unwrap();
            let flags = rustix::fs::fcntl_getfl(r.as_fd()).unwrap();
            assert_eq!(
                gate(r.as_fd(), Some(OsStr::new("100"))).unwrap(),
                Admission::Ready
            );
            assert_eq!(rustix::fs::fcntl_getfl(r.as_fd()).unwrap(), flags);
            let mut first = [0];
            r.read_exact(&mut first).unwrap();
            assert_eq!(&first, b"x");
            r.read_exact(&mut first).unwrap();
            assert_eq!(&first, b"y");
            drop(w);
            let admission = gate(r.as_fd(), Some(OsStr::new("100"))).unwrap();
            // Darwin may no longer report an AF_UNIX peer after disconnection.
            // An already disconnected stream can bypass, but must never time out.
            #[cfg(target_os = "macos")]
            assert!(matches!(admission, Admission::Ready | Admission::Bypass));
            #[cfg(not(target_os = "macos"))]
            assert_eq!(admission, Admission::Ready);
            assert_eq!(rustix::fs::fcntl_getfl(r.as_fd()).unwrap(), flags);
            assert_eq!(r.read(&mut first).unwrap(), 0);
        }

        #[test]
        fn datagram_and_tcp_bypass_without_timeout_parse() {
            use std::net::{TcpListener, TcpStream};
            use std::os::unix::net::UnixDatagram;
            let (d, _peer) = UnixDatagram::pair().unwrap();
            let raw = Some(OsStr::new("bad"));
            assert_eq!(gate(d.as_fd(), raw).unwrap(), Admission::Bypass);
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (r, _) = listener.accept().unwrap();
            assert_eq!(gate(r.as_fd(), raw).unwrap(), Admission::Bypass);
            assert_eq!(gate(peer.as_fd(), raw).unwrap(), Admission::Bypass);
        }

        #[test]
        fn interrupted_poll_keeps_absolute_deadline() {
            // Install a signal handler only in our own isolated test child, not
            // in the parallel test process or any application/other process.
            const CHILD: &str = "CODEWEAVE_TEST_INTERRUPT_STARTUP_POLL";
            if std::env::var_os(CHILD).is_none() {
                let module = module_path!().split_once("::").unwrap().1;
                let case = format!("{module}::interrupted_poll_keeps_absolute_deadline");
                let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", &case])
                    .env(CHILD, "1")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .spawn()
                    .unwrap();
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    if child.try_wait().unwrap().is_some() {
                        break;
                    }
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        panic!("isolated poll interruption test did not exit");
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                let out = child.wait_with_output().unwrap();
                let log = String::from_utf8_lossy(&out.stdout);
                assert!(
                    out.status.success() && log.contains("1 passed; 0 failed"),
                    "isolated poll test failed: {log}"
                );
                return;
            }
            use std::sync::{
                atomic::{AtomicBool, AtomicUsize, Ordering},
                Arc,
            };
            static SIGNALS: AtomicUsize = AtomicUsize::new(0);
            extern "C" fn received(_: libc::c_int) {
                SIGNALS.fetch_add(1, Ordering::Relaxed);
            }
            // SAFETY: this isolated test child owns the temporary signal handler.
            // The action buffers are initialized and the handler is signal-safe.
            let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
            let mut old: libc::sigaction = unsafe { std::mem::zeroed() };
            action.sa_sigaction = received as *const () as libc::sighandler_t;
            action.sa_flags = 0;
            assert_eq!(unsafe { libc::sigemptyset(&mut action.sa_mask) }, 0);
            assert_eq!(
                unsafe { libc::sigaction(libc::SIGUSR1, &action, &mut old) },
                0
            );
            let current = unsafe { libc::pthread_self() } as usize;
            let (r, _held_writer) = io::pipe().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let sender_stop = stop.clone();
            let sender = std::thread::spawn(move || {
                for _ in 0..100 {
                    if sender_stop.load(Ordering::Relaxed) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                    if sender_stop.load(Ordering::Relaxed) {
                        break;
                    }
                    // SAFETY: current is the live test thread's pthread identity;
                    // only this child and its own test thread are signalled.
                    assert_eq!(
                        unsafe { libc::pthread_kill(current as libc::pthread_t, libc::SIGUSR1) },
                        0
                    );
                }
            });
            let started = Instant::now();
            assert_eq!(
                gate(r.as_fd(), Some(OsStr::new("250"))).unwrap(),
                Admission::TimedOut
            );
            let elapsed = started.elapsed();
            stop.store(true, Ordering::Relaxed);
            sender.join().unwrap();
            assert!(elapsed >= Duration::from_millis(250) && elapsed < Duration::from_millis(1500));
            assert!(SIGNALS.load(Ordering::Relaxed) > 0);
            assert_eq!(
                unsafe { libc::sigaction(libc::SIGUSR1, &old, std::ptr::null_mut()) },
                0
            );
        }

        #[test]
        fn open_empty_pipe_times_out_and_zero_bypasses_non_pipe() {
            let (r, _held_writer) = io::pipe().unwrap();
            assert_eq!(
                gate(r.as_fd(), Some(OsStr::new("0"))).unwrap(),
                Admission::Bypass
            );
            let start = Instant::now();
            assert_eq!(
                gate(r.as_fd(), Some(OsStr::new("25"))).unwrap(),
                Admission::TimedOut
            );
            assert!(start.elapsed() >= Duration::from_millis(25));
            let f = tempfile::tempfile().unwrap();
            assert_eq!(
                gate(f.as_fd(), Some(OsStr::new("bad"))).unwrap(),
                Admission::Bypass
            );
            assert!(gate(r.as_fd(), Some(OsStr::new("bad"))).is_err());
        }
    }
}
