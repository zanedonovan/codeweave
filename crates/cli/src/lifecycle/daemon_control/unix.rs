use super::{
    files::{self, Identity, Locked, Observed, PrivateDir},
    StopArgs,
};
use anyhow::{ensure, Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
    time::{Duration, Instant},
};

const OWNER: &str = "supervisor.lock";
const GENERATION: &str = "generation.lock";
const TICKET: &str = "ready.json";
const MAGIC: &[u8] = b"codeweave-daemon-control-v1\n";

fn canonical<T: Serialize>(v: &T) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(v)?;
    bytes.push(b'\n');
    Ok(bytes)
}
fn parse<T: DeserializeOwned + Serialize>(o: &Observed) -> Result<T> {
    let v: T = serde_json::from_slice(&o.bytes).context("invalid owner control record")?;
    ensure!(
        canonical(&v)? == o.bytes,
        "noncanonical owner control record"
    );
    Ok(v)
}
fn hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}
fn nonce() -> Result<String> {
    // Fixed OS entropy source on supported Unix hosts; no executable or PID
    // identity is used for generation authorization.
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Generation {
    schema: u8,
    directory: Identity,
    supervisor: Identity,
    run_id: String,
}
impl Generation {
    fn check(&self, dir: &PrivateDir, owner: Identity) -> Result<()> {
        ensure!(
            self.schema == 1
                && self.directory == dir.identity
                && self.supervisor == owner
                && hex(&self.run_id, 32),
            "owner control generation is not bound to this directory and supervisor"
        );
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    Ready,
    Draining,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Ticket {
    schema: u8,
    directory: Identity,
    supervisor: Identity,
    generation: Identity,
    run_id: String,
    repo: String,
    archive_binding: String,
    phase: Phase,
}
impl Ticket {
    fn check(&self, d: &PrivateDir, owner: Identity) -> Result<()> {
        ensure!(
            self.schema == 1
                && self.directory == d.identity
                && self.supervisor == owner
                && hex(&self.run_id, 32)
                && hex(&self.archive_binding, 64)
                && !self.repo.trim().is_empty()
                && self.repo.len() <= 256
                && !self.repo.chars().any(char::is_control),
            "owner control ticket is not a valid local publication"
        );
        Ok(())
    }
    fn matches(&self, r: &Generation, observed: &Observed) -> bool {
        self.run_id == r.run_id && self.generation == observed.identity()
    }
    fn intent(&self) -> Intent {
        Intent {
            schema: 1,
            directory: self.directory,
            supervisor: self.supervisor,
            generation: self.generation,
            run_id: self.run_id.clone(),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Intent {
    schema: u8,
    directory: Identity,
    supervisor: Identity,
    generation: Identity,
    run_id: String,
}
impl Intent {
    fn name(&self) -> String {
        // Only a previously validated random hex generation, never a request path.
        format!("stop.{}.json", self.run_id)
    }
    fn check(&self, o: &Observed) -> Result<()> {
        ensure!(
            parse::<Intent>(o)? == *self,
            "owner stop intent does not match the exact generation"
        );
        Ok(())
    }
}
pub(in crate::lifecycle) struct Directory(PrivateDir);
impl Directory {
    pub(in crate::lifecycle) fn open(path: &Path) -> Result<Self> {
        Ok(Self(PrivateDir::open(path)?))
    }
    /// Owner-control paths must be disjoint; no implicit recursive directory
    /// preparation or checked leaf may overlap archive/token names.
    pub(in crate::lifecycle) fn check_scope(
        &self,
        root: &Path,
        db: &Path,
        token: &Path,
    ) -> Result<()> {
        let control = &self.0.path;
        ensure!(
            !control.starts_with(root) && !root.starts_with(control),
            "owner control directory must be outside and disjoint from the checkout"
        );
        for p in [db, token] {
            let path = std::path::absolute(p)?;
            let parent = path.parent().context("missing archive/token directory")?;
            ensure!(
                parent.canonicalize()? == parent && !path.starts_with(control),
                "owner control requires a canonical existing archive/token parent outside its private directory"
            );
            match path.symlink_metadata() {
                Ok(m) => ensure!(
                    m.is_file() && m.nlink() == 1,
                    "archive/token must be an ordinary singly linked file"
                ),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        }
        self.0.verify()
    }
}
fn generation(
    o: Option<&Observed>,
    dir: &PrivateDir,
    owner: Identity,
) -> Result<Option<Generation>> {
    o.map(|x| {
        let g: Generation = parse(x)?;
        g.check(dir, owner)?;
        Ok(g)
    })
    .transpose()
}
fn ticket(o: Option<&Observed>, dir: &PrivateDir, owner: Identity) -> Result<Option<Ticket>> {
    o.map(|x| {
        let t: Ticket = parse(x)?;
        t.check(dir, owner)?;
        Ok(t)
    })
    .transpose()
}
fn old_intents(g: Option<(&Generation, &Observed)>, t: Option<&Ticket>) -> Result<Vec<Intent>> {
    let a = g.map(|(g, o)| Intent {
        schema: 1,
        directory: g.directory,
        supervisor: g.supervisor,
        generation: o.identity(),
        run_id: g.run_id.clone(),
    });
    let b = t.map(Ticket::intent);
    match (a, b) {
        (Some(a), Some(b)) if a.run_id == b.run_id => {
            ensure!(a == b, "inconsistent previous control generation");
            Ok(vec![a])
        }
        (a, b) => Ok(a.into_iter().chain(b).collect()),
    }
}
fn archive_binding(db: &Path) -> Result<String> {
    ensure!(
        db.canonicalize()? == db,
        "archive path changed before owner readiness"
    );
    let file = db.symlink_metadata()?;
    let parent = db
        .parent()
        .context("missing archive parent")?
        .symlink_metadata()?;
    ensure!(
        file.is_file() && file.nlink() == 1 && parent.is_dir(),
        "archive identity cannot be bound"
    );
    let mut h = Sha256::new();
    h.update(b"codeweave/owner-daemon/archive/v1\0");
    for id in [file.dev(), file.ino(), parent.dev(), parent.ino()] {
        h.update(id.to_be_bytes());
    }
    h.update(db.as_os_str().as_bytes());
    Ok(format!("{:x}", h.finalize()))
}
/// Field order is intentional: release the generation before the supervisor.
/// The outer synchronous supervisor keeps the entire Run until runtime drain.
pub(in crate::lifecycle) struct Run {
    generation: Locked,
    owner: Locked,
    dir: PrivateDir,
    record: Generation,
    previous_ticket: Option<Observed>,
    ready: Option<(Ticket, Observed)>,
}
impl Run {
    /// Called only after actual listener bind. No ready ticket is written here.
    pub(in crate::lifecycle) fn acquire(directory: Directory) -> Result<Self> {
        let dir = directory.0;
        let old_owner = dir.observe(OWNER)?;
        // Do not create ownership records in a directory with unrecognized
        // fixed leaves just because its supervisor lock is absent.
        if old_owner.is_none() {
            ensure!(
                dir.observe(GENERATION)?.is_none() && dir.observe(TICKET)?.is_none(),
                "owner control directory contains generation state without its supervisor"
            );
        }
        let owner = match old_owner {
            Some(o) => {
                ensure!(o.bytes == MAGIC, "unknown owner supervisor lock record");
                dir.hold(OWNER, o)?
            }
            None => dir
                .change(OWNER, None, MAGIC, true, || dir.verify())?
                .held
                .context("supervisor lock unavailable")?,
        };
        let verify_owner = || dir.verify_locked(OWNER, &owner);
        verify_owner()?;
        let previous = dir.observe(GENERATION)?;
        let prior_ticket = dir.observe(TICKET)?;
        let g = generation(previous.as_ref(), &dir, owner.identity)?;
        let t = ticket(prior_ticket.as_ref(), &dir, owner.identity)?;
        if let Some(old) = previous.as_ref() {
            // Hold the old unlocked inode while replacing its exact named leaf.
            old.file
                .try_lock()
                .context("previous owner generation is still held")?;
            dir.check(GENERATION, Some(old))?;
        }
        let intents = old_intents(g.as_ref().zip(previous.as_ref()), t.as_ref())?;
        let mut stale = Vec::new();
        // Preflight every recognized previous request before editing any.
        for i in &intents {
            let name = i.name();
            if let Some(old) = dir.observe(&name)? {
                i.check(&old)?;
                stale.push((name, old));
            }
        }
        let stable = || -> Result<()> {
            verify_owner()?;
            dir.check(GENERATION, previous.as_ref())?;
            dir.check(TICKET, prior_ticket.as_ref())
        };
        stable()?;
        for (name, old) in &stale {
            dir.remove_known(name, old, &stable)?;
        }
        let run_id = nonce()?;
        ensure!(
            intents.iter().all(|i| i.run_id != run_id),
            "owner control nonce collision; retry"
        );
        let record = Generation {
            schema: 1,
            directory: dir.identity,
            supervisor: owner.identity,
            run_id,
        };
        let published = dir.change(
            GENERATION,
            previous.as_ref(),
            &canonical(&record)?,
            true,
            &stable,
        )?;
        let generation = published
            .held
            .context("new owner generation lock unavailable")?;
        let run = Self {
            generation,
            owner,
            dir,
            record,
            previous_ticket: prior_ticket,
            ready: None,
        };
        run.verify_locks()?;
        Ok(run)
    }
    fn verify_locks(&self) -> Result<()> {
        self.dir.verify_locked(OWNER, &self.owner)?;
        self.dir.verify_locked(GENERATION, &self.generation)?;
        self.dir.verify()
    }
    pub(in crate::lifecycle) fn publish_ready(&mut self, db: &Path, repo: &str) -> Result<()> {
        ensure!(self.ready.is_none(), "owner readiness already published");
        let t = Ticket {
            schema: 1,
            directory: self.dir.identity,
            supervisor: self.owner.identity,
            generation: self.generation.identity,
            run_id: self.record.run_id.clone(),
            repo: repo.into(),
            archive_binding: archive_binding(db)?,
            phase: Phase::Ready,
        };
        t.check(&self.dir, self.owner.identity)?;
        let p = self.dir.change(
            TICKET,
            self.previous_ticket.as_ref(),
            &canonical(&t)?,
            false,
            || self.verify_locks(),
        )?;
        self.ready = Some((t, p.observed));
        self.previous_ticket = None;
        self.verify_ready()?;
        Ok(())
    }
    fn verify_ready(&self) -> Result<&Ticket> {
        self.verify_locks()?;
        let (ticket, observed) = self
            .ready
            .as_ref()
            .context("owner readiness not published")?;
        self.dir.check(TICKET, Some(observed))?;
        self.verify_locks()?;
        Ok(ticket)
    }
    pub(in crate::lifecycle) fn stop_requested(&self) -> Result<bool> {
        let ticket = self.verify_ready()?;
        let i = ticket.intent();
        let name = i.name();
        let Some(o) = self.dir.observe(&name)? else {
            return Ok(false);
        };
        i.check(&o)?;
        self.verify_ready()?;
        self.dir.check(&name, Some(&o))?;
        Ok(true)
    }
    pub(in crate::lifecycle) fn mark_draining(&mut self) -> Result<()> {
        self.verify_ready()?;
        let (old, observed) = self
            .ready
            .as_ref()
            .context("owner readiness not published")?;
        if old.phase == Phase::Draining {
            return Ok(());
        }
        let mut next = old.clone();
        next.phase = Phase::Draining;
        let p = self
            .dir
            .change(TICKET, Some(observed), &canonical(&next)?, false, || {
                self.verify_locks()
            })?;
        self.ready = Some((next, p.observed));
        self.verify_ready()?;
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum State {
    Inactive,
    Transitioning,
    Ready,
    Requested,
    Draining,
}
struct Status {
    state: State,
    active: Option<Ticket>,
    last: Option<String>,
}
impl Status {
    fn value(&self) -> Value {
        match (&self.active, self.state) {
            (Some(t), state) => {
                json!({"state":match state{State::Ready=>"ready",State::Requested=>"stopRequested",State::Draining=>"draining",_=>"transitioning"},
                "runId":t.run_id,"repo":t.repo,"archiveBinding":t.archive_binding,"verifiedGeneration":true})
            }
            (None, state) => {
                json!({"state":if state==State::Inactive{"inactive"}else{"transitioning"},"lastRunId":self.last,"verifiedGeneration":false})
            }
        }
    }
}
fn inspect_once(dir: &PrivateDir) -> Result<Status> {
    let owner = dir.observe(OWNER)?;
    let gen = dir.observe(GENERATION)?;
    let ready = dir.observe(TICKET)?;
    let Some(o) = owner.as_ref() else {
        ensure!(
            gen.is_none() && ready.is_none(),
            "owner control state has no supervisor"
        );
        dir.check(OWNER, None)?;
        dir.check(GENERATION, None)?;
        dir.check(TICKET, None)?;
        return Ok(Status {
            state: State::Inactive,
            active: None,
            last: None,
        });
    };
    ensure!(o.bytes == MAGIC, "unknown owner supervisor lock record");
    let g = generation(gen.as_ref(), dir, o.identity())?;
    let t = ticket(ready.as_ref(), dir, o.identity())?;
    let ob = o.busy()?;
    let gb = gen
        .as_ref()
        .map(Observed::busy)
        .transpose()?
        .unwrap_or(false);
    if !ob && gb {
        return Err(files::Changed.into());
    }
    let mut requested = None;
    let active = if ob && gb {
        match (g.as_ref(), gen.as_ref(), t.as_ref()) {
            (Some(g), Some(n), Some(t)) if t.matches(g, n) => {
                let i = t.intent();
                let name = i.name();
                let request = dir.observe(&name)?;
                if let Some(x) = &request {
                    i.check(x)?;
                }
                requested = Some((name, request));
                Some(t.clone())
            }
            _ => None,
        }
    } else {
        None
    };
    // Both names and both actual lock observations must remain consistent.
    // A racing startup/stop is a bounded retry, never a ready/stopped guess.
    dir.check(OWNER, owner.as_ref())?;
    dir.check(GENERATION, gen.as_ref())?;
    dir.check(TICKET, ready.as_ref())?;
    if let Some((name, x)) = &requested {
        dir.check(name, x.as_ref())?;
    }
    if ob != o.busy()?
        || gb
            != gen
                .as_ref()
                .map(Observed::busy)
                .transpose()?
                .unwrap_or(false)
    {
        return Err(files::Changed.into());
    }
    dir.check(OWNER, owner.as_ref())?;
    dir.check(GENERATION, gen.as_ref())?;
    dir.check(TICKET, ready.as_ref())?;
    if let Some((name, x)) = &requested {
        dir.check(name, x.as_ref())?;
    }
    dir.verify()?;
    let state = match active.as_ref() {
        Some(t) if t.phase == Phase::Draining => State::Draining,
        Some(_) if requested.as_ref().is_some_and(|(_, o)| o.is_some()) => State::Requested,
        Some(_) => State::Ready,
        None if ob => State::Transitioning,
        None => State::Inactive,
    };
    Ok(Status {
        state,
        active,
        last: t.map(|t| t.run_id),
    })
}
fn inspect(dir: &PrivateDir) -> Result<Status> {
    for attempt in 0..3 {
        match inspect_once(dir) {
            Err(e) if e.is::<files::Changed>() && attempt < 2 => {
                std::thread::sleep(Duration::from_millis(5))
            }
            r => return r,
        }
    }
    unreachable!()
}
pub(in crate::lifecycle) fn status(path: &Path) -> Result<Value> {
    Ok(inspect(&PrivateDir::open(path)?)?.value())
}
pub(in crate::lifecycle) fn stop(a: StopArgs) -> Result<Value> {
    ensure!(a.yes, "daemon stop requires --yes");
    ensure!(
        hex(&a.run_id, 32),
        "select the exact daemon --run-id from status"
    );
    let dir = PrivateDir::open(&a.control_dir)?;
    let current = inspect(&dir)?;
    let ticket = current
        .active
        .as_ref()
        .context("no verified active daemon generation")?;
    ensure!(
        ticket.run_id == a.run_id,
        "selected daemon generation is no longer active"
    );
    let intent = ticket.intent();
    let name = intent.name();
    if current.state == State::Ready {
        let body = canonical(&intent)?;
        let publish = dir.change(&name, None, &body, false, || {
            let now = inspect(&dir)?;
            ensure!(
                now.active.as_ref().is_some_and(|t| t.intent() == intent)
                    && now.state == State::Ready,
                "daemon generation changed while requesting stop"
            );
            Ok(())
        });
        if let Err(e) = publish {
            // A simultaneous identical request is harmless. Do not mask an
            // uncertain publication error or a request for the next run.
            let now = inspect(&dir).context("stop publication not confirmed; inspect status")?;
            if !now.active.as_ref().is_some_and(|t| t.intent() == intent)
                || !matches!(now.state, State::Requested | State::Draining)
            {
                return Err(e).context("stop request not confirmed; inspect status");
            }
        }
    }
    let deadline = Instant::now() + Duration::from_secs(a.wait_secs);
    let mut observed = if current.state == State::Draining {
        "draining"
    } else {
        "requested"
    };
    loop {
        let now = inspect(&dir).context("stop requested; confirmation unavailable")?;
        if now.state == State::Inactive || now.active.as_ref().is_some_and(|t| t.run_id != a.run_id)
        {
            return Ok(json!({"runId":a.run_id,"state":"stopped","confirmed":true}));
        }
        if now.state == State::Draining {
            observed = "draining";
        }
        if Instant::now() >= deadline {
            return Ok(json!({"runId":a.run_id,"state":observed,"confirmed":false}));
        }
        std::thread::sleep(
            Duration::from_millis(50).min(deadline.saturating_duration_since(Instant::now())),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};
    fn recipe() -> Result<(tempfile::TempDir, PathBuf, PathBuf)> {
        let t = tempfile::tempdir()?;
        let root = t.path().canonicalize()?;
        let dir = root.join("owner");
        fs::create_dir(&dir)?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        let archive = root.join("archive");
        fs::write(&archive, b"identity-only native protocol fixture")?;
        Ok((t, dir, archive))
    }
    fn args(p: &Path, id: &str) -> StopArgs {
        StopArgs {
            control_dir: p.into(),
            run_id: id.into(),
            yes: true,
            wait_secs: 0,
        }
    }
    #[test]
    fn actual_kernel_locks_and_closed_generations_never_guess_readiness() -> Result<()> {
        let (_temp, dir, archive) = recipe()?;
        assert_eq!(status(&dir)?["state"], "inactive");
        assert!(fs::read_dir(&dir)?.next().is_none());
        let mut a = Run::acquire(Directory::open(&dir)?)?;
        assert_eq!(status(&dir)?["state"], "transitioning");
        assert!(Run::acquire(Directory::open(&dir)?).is_err());
        assert!(!dir.join(TICKET).exists());
        a.publish_ready(&archive, "r")?;
        let old = a.record.run_id.clone();
        let initial = status(&dir)?;
        assert_eq!(initial["state"], "ready");
        assert_eq!(initial["runId"], old);
        assert!(stop(args(&dir, "00000000000000000000000000000000")).is_err());
        assert!(!a.stop_requested()?);
        let requested = stop(args(&dir, &old))?;
        assert_eq!(requested["state"], "requested");
        assert_eq!(requested["confirmed"], false);
        assert!(a.stop_requested()?);
        assert_eq!(status(&dir)?["state"], "stopRequested");
        a.mark_draining()?;
        assert_eq!(status(&dir)?["state"], "draining");
        let request_path = dir.join(format!("stop.{old}.json"));
        let remembered = fs::read(&request_path)?;
        drop(a);
        assert_eq!(status(&dir)?["state"], "inactive");
        let mut b = Run::acquire(Directory::open(&dir)?)?;
        assert!(!request_path.exists());
        assert_ne!(b.record.run_id, old);
        // Old ready ticket is still on disk, but its generation cannot make
        // the new held supervisor ready before actual publication.
        assert_eq!(status(&dir)?["state"], "transitioning");
        b.publish_ready(&archive, "r")?;
        fs::write(&request_path, remembered)?;
        fs::set_permissions(&request_path, fs::Permissions::from_mode(0o600))?;
        assert!(stop(args(&dir, &old)).is_err());
        assert!(!b.stop_requested()?);
        assert_eq!(status(&dir)?["state"], "ready");
        Ok(())
    }
    #[test]
    fn current_nonce_alone_cannot_replace_the_generation_inode_proof() -> Result<()> {
        let (_temp, dir, archive) = recipe()?;
        let mut run = Run::acquire(Directory::open(&dir)?)?;
        run.publish_ready(&archive, "r")?;
        let (original, observation) = run.ready.as_ref().unwrap();
        let mut invalid = original.clone();
        // Keep the correct current nonce but give it the supervisor inode,
        // which is a different actual file from the generation lock.
        assert_ne!(run.owner.identity, run.generation.identity);
        invalid.generation = run.owner.identity;
        run.dir.change(
            TICKET,
            Some(observation),
            &canonical(&invalid)?,
            false,
            || Ok(()),
        )?;
        assert_eq!(status(&dir)?["state"], "transitioning");
        assert!(stop(args(&dir, &invalid.run_id)).is_err());
        assert!(run.stop_requested().is_err());
        Ok(())
    }
    #[test]
    fn replaced_control_lock_and_directory_revoke_without_mutating_replacement() -> Result<()> {
        let (_temp, dir, archive) = recipe()?;
        let mut run = Run::acquire(Directory::open(&dir)?)?;
        run.publish_ready(&archive, "r")?;
        let gen = dir.join(GENERATION);
        let old = dir.join("old-generation");
        let contents = fs::read(&gen)?;
        fs::rename(&gen, &old)?;
        fs::write(&gen, &contents)?;
        fs::set_permissions(&gen, fs::Permissions::from_mode(0o600))?;
        assert!(run.stop_requested().is_err());
        assert_eq!(status(&dir)?["state"], "transitioning");
        assert_eq!(fs::read(&gen)?, contents);
        let moved = dir.with_extension("former");
        fs::rename(&dir, &moved)?;
        fs::create_dir(&dir)?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        fs::write(dir.join("sentinel"), b"foreign directory")?;
        assert!(run.mark_draining().is_err());
        assert_eq!(status(&dir)?["state"], "inactive");
        assert_eq!(fs::read(dir.join("sentinel"))?, b"foreign directory");
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        Ok(())
    }
    #[test]
    fn unknown_fixed_state_refused_and_malformed_current_intent_never_admitted() -> Result<()> {
        let (_temp, dir, archive) = recipe()?;
        let ticket_path = dir.join(TICKET);
        fs::write(&ticket_path, b"foreign ticket")?;
        fs::set_permissions(&ticket_path, fs::Permissions::from_mode(0o600))?;
        assert!(Run::acquire(Directory::open(&dir)?).is_err());
        assert!(status(&dir).is_err());
        assert!(!dir.join(OWNER).exists());
        assert_eq!(fs::read(&ticket_path)?, b"foreign ticket");
        fs::remove_file(ticket_path)?;
        let mut run = Run::acquire(Directory::open(&dir)?)?;
        run.publish_ready(&archive, "r")?;
        let path = dir.join(run.ready.as_ref().unwrap().0.intent().name());
        fs::write(&path, b"not the generation intent")?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        assert!(run.stop_requested().is_err());
        assert!(status(&dir).is_err());
        assert_eq!(fs::read(&path)?, b"not the generation intent");
        Ok(())
    }
}
