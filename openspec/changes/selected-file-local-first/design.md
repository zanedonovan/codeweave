# Design: explicit selected-only publication of certified file-local facts

## Frozen subject and old baseline

Planning subject: `.74` product `c027f35a0a4e3f9f2e8644e2273f95a71dba5de8`, tree
`6c8a0fe0706c05e3ea4c82a8f9bb0a9d267f96c3`, verifier
`54fe8afb8fa74299e2f1fbf08d9c637441b5d29f`; upstream
`0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Historic `.73` independent
local receipt binds suite SHA256
`1627d502549b9ceafef84310977c4a925862ac429c689eb78621542aec84eb5a`;
48 original passes, 46 native passes, two native refused full bodies:
- `__tests__/extraction.test.ts:6806`, `Full Indexing should count file-level
  tracked YAML/Twig files as indexed in indexFiles()`; four static expects,
  named `app.yaml`, `view.twig`, expected real file rows `yaml`, `twig`.
- `__tests__/extraction.test.ts:6837`, `Full Indexing should count the full
  file-level tracked class (yaml/twig/properties) in indexFiles()`; four static
  expects, same plus `application.properties`, expected `properties` row.

The existing native adapter calls the **actual CLI** as
`--db <disposable absolute archive> --repo suite sync <absolute temporary root>
--path app.yaml --path view.twig ...`; it reads `files` from the actual archive.
Reference bodies use the real upstream CodeGraph `indexFiles`, never mocks.
Current native source `crates/cli/src/lib.rs` rejects absent database before
`compat::scoped`; that function binds an existing one-view repo/revision;
`crates/indexer/src/selective.rs` checks versioned ordinary units and plain TS/JS
source policy. The old raw refusal is expected but **not yet measured for the
new exact independent `.74` artifact**. After independent `.74` acceptance and
root development GO, run current actual CLI/reference on the complete fixed
48-body selector and separately a real synthetic CLI fixture with unselected
broken/large source before any production change. Preserve measured old
results; if the expected refusal cannot be reproduced, stop and reassess.

## Authority and dispatch

Use a new private `FileLocalSelected` capability, not a shortcut in ordinary
`sync_paths`. The public operation remains `sync ROOT --path REL...`, but a
selected-only first publication is recognized only when *all* of `--db`,
`--repo`, the root positional argument and at least one `--path` originate on
that command line, and options do not request retention, exclusion overrides,
SCIP, guard bypass or automatic watcher semantics. Explicit selection authorizes
only those exact file-local source reads; it does not authorize corpus
enumeration. The prior plain JS/TS first-publication refusal remains because
incomplete module scope is not a certified file-local language profile.

Accept canonical safe absolute checkout root and canonical existing archive
parent outside that checkout; explicit absolute archive filename is either
absent or an existing validated archive. No ambient DB/repo inference, no
implicit parent-directory creation, no symlink/hardlink/unsafe archive/lease
aliases, no external body read or directory scan. For a previously absent
archive, validate complete selected source acquisition and existing archive
parent authority first; acquire the exact writer lease, recheck name absence,
exclusive-create a known new SQLite file with an already-held regular parent
descriptor, and retain the actual newly created main-file descriptor and parent
identity. If the main name was absent, all exact sibling `-wal`, `-shm`, and
`-journal` names must also be absent (even an ordinary regular stale sidecar is
not authorized by fresh creation). Check this before creating the archive and
again under the same lease immediately before initial SQLite open. Do not
remove/overwrite a stale sidecar or treat it as a new empty database. The
ordinary `WalFile::open` may otherwise capture an unrelated replacement that
appears between exclusive creation and its own initial stat, and `Store::init`
can mutate before an outer later identity comparison. Carry the retained
created main inode and parent identity into an explicitly checked SQLite open
without CREATE of any unbound replacement, with existing native NOFOLLOW / VFS
HAS_MOVED identity checks, validate the actual held-visible main and parent and
the caller-held created descriptor against the SQLite open before any writable
initialization/schema/pragma/migration/healing, and recheck at commit. A
replacement detected before initialization must leave both the old created
inode and the replacement's bytes/sidecars untouched by initialization. A
failed initial source preflight creates neither DB nor lease. A later
initialization/SQLite commit failure can leave a newly created empty archive
or cooperating lease marker; report failure, never invent a repo or erase the
file or peer, and do not claim filesystem creation was rolled back.

For an existing archive, use identity-bound `ReadOnlyArchive` and no-create
current-schema writer under the cooperating lease; reject unknown schema before
semantic reads. Carry the exact previous reader-bound main and parent identity
into the existing no-create writer open (including native VFS HAS_MOVED /
NOFOLLOW) before any initialization or mutation, not merely an outer
post-open equality that might already have allowed writing a replacement. The named repo must be an actual valid unindexed marker from
explicit `setup --create-repo ID`, or the existing exact current selected-only
profile with matching checkout binding and complete evidence. No implicit new
repo in a previously existing archive, no inferred source authority from
archive path or a caller-provided digest. Capture the precise unindexed
revision or selected revision from a pinned view, same-connection
`data_version` before acquisition and again inside IMMEDIATE; reject ABA,
foreign writer, replaced archive/lease, and changed held checkout/source sample.
Never take destructive action merely because a normal scoped update refused.
Existing certified ordinary scoped publication remains on its current branch,
including watcher-specific safe full-fallback rules. A selected-only profile is
not certified ordinary and is never an implicit watcher fallback authorization.
An explicit full index/sync (or separately explicitly authorized full watch
configuration with its existing authority) is the way to widen the scope.

Existing marker validation `repository::state_from_row` checks ordinary facts,
provenance, many qualifiers, raw cache and prior full scan; `.74` optional
`project_rank_hint` also needs an explicit no-row check. Check the exact
canonical optional table definition before querying; even a null rank-token
marker on an unindexed/selected-only target is invalid. No row or implicit
cleanup just because a marker is malformed, and no global or peer deletion.
Share the P31 canonical schema-before-semantics and scoped ownership/FTS
collision checks for this writer rather than inventing a second weaker archive
trust policy. All target-owned fact/proof tables and every certified FK path
must be accounted for before DELETE or replace, inside the writer transaction;
foreign-owned dependent rows or ambiguous/path/ID ownership fail closed.

## File-local certifier and read bounds

The capability is *file-local selected-only publication*, not a special list of
fixture filenames or hardcoded expected counts. Factor canonical slash-path
validation and held-directory primitives from `selective/policy.rs` without
changing the existing ordinary JS/TS/automatic watcher admission. Explicit
general registry chooses a native language certifier by the existing
`corpus::analysis::source_language`/actual detector without untrusted project
config overrides. Before any selected source body read require an explicit
supported suffix-to-actual-detector-language pair from this initial registry:
`.yaml`/`.yml` → `yaml`, `.twig` → `twig`, `.properties` → `properties`.
The canonical actual selected name is used; for this first profile require the
listed lowercase suffixes. The detector also maps Play `conf/routes` and
`*.routes` to `yaml`; these are NOT admitted merely because the detector says
YAML, even if a particular unsupported Play input produces zero nodes. Any
mismatch, unsupported suffix or detector needing additional unapproved source
sniff refuses before file body read. Other formats may receive their own
independently specified certifier with proof; initially not supported.

Each certifier verifies actual native GraphFile identity and file-local
admissibility: same canonical path/language, actual bounded UTF-8 bytes and
SHA, no external path lookup, no compiler IDs, no file.source; references,
edges and diagnostics must all be empty for the initial observed file-local
data contract. Node set must either be empty (actual file tracking, including
Twig) or, only for the already-native YAML/properties config-key mode, the
extractor's actual structural key-only constant rows. Require for every such
row same owned file/language, unique actual node identity within source range,
`kind=constant`, nonempty bounded qualified key, `name` equal to its actual
last dotted key segment, `signature==qualified_name`, no `docstring` or
`scip_symbol`, and exact metadata object `{"configKeyOrigin":"structural-v1"}`
with no extra keys or values. Do not admit additional generic file/root nodes,
contains or other edges, diagnostics, unrecognized metadata or future node
kinds until their actual legitimate file-local fact contract is separately
certified/versioned. Preserve the existing `config_guard`/display contract;
no copied values, source body, unsafe signature or diagnostic leakage. A
file-level tracked file can have **zero nodes** and still produce one `file`
record. Reuse actual `cg_extract::extract`; never create graph nodes or trim
unsafe facts merely to meet an assertion. Some ordinary YAML/Twig are
file-level facts, not a claim that arbitrary template or YAML program syntax
was validated. Reject route/cross-file references or nonlocal fact shape even
under a supported suffix; no broad inference of file locality from lack of an
import in a semantic programming language.

The selected read policy (initial narrow tranche): canonical explicit relative
names, bounded file count (for example 4096), aggregate path/component/name
budget with maximum depth 64 and path length 4096, total actual source bytes at
most 64 MiB with existing per-file 4 MiB limit, bounded aggregate graph/proof
payload before allocation/SQL. Preflight every requested path and all its
ancestors with descriptor-relative nofollow regular/single-link type checks;
reject traversal, hidden/managed runtime and scanner-hard exclusions including
Android resource roots, nested Git marker and unsupported policy markers in
root/ancestors (`.ignore`, `.gitignore`, `spannercg.json`, resolver/custom
extension/manifest markers including package.json/go.mod). No directory
listing or unselected source-body read; presence of unsupported policy requires
explicit full scan rather than ignoring it. Root normal Git checkout is not
permission to resolve a gitdir pointer or traverse a nested repo.

Canonical slash syntax alone, a nofollow open and single-link count are NOT
canonical directory-entry spelling evidence on a case-insensitive volume. For
each held selected leaf and every ancestor prove the actual canonical entry
spelling from the held object and its visible binding without directory
listing (an independently validated platform actual-name handle facility,
e.g. candidate Mac `F_GETPATH` / Linux held-fd actual-object path facility,
NOT caller-string lexical normalization or a blind `canonicalize` check).
Require exact byte spelling of every requested component against that actual
name in the held canonical root, and match the actual named nofollow identity
again. The implementation must establish that the facility really certifies
physical entry spelling on the accepted volume; if unavailable, ambiguous,
returned only the lookup text, or cannot establish actual names without
unselected enumeration, abstain. Conservative shared hard exclusions are
applied to proved actual names and their case-equivalent spellings before
body reads; uppercase or mixed-case `NODE_MODULES` must never be a bypass to
a true `node_modules` directory. Distinct requested selected spellings mapping
to the same `(dev,ino)` are rejected, including aliases in ancestor paths;
repeated use of the exact same ancestor is allowed only with identical
canonical spelling/binding/stamp. No doubling `a.yaml`/`A.yaml` as different
facts when they designate one object. No case-insensitive filesystem claims
from a Linux case-sensitive fixture; actual macOS insensitive positive and
alias/exclusion controls are required where available; if not, specify that
host/volume behavior as unverified, and do not enable a name-certification
path not independently established.

Apply stable held and visible root/device/inode, proved actual spelling of
each ancestor and leaf and stamp (type, dev, ino, ctime, mtime, size, link
count) plus bounded actual bytes/SHA recheck at final fence; deterministic
intervening edit/rename/replacement or alias tests demonstrate rollback. It is
not a filesystem-wide atomic snapshot or assurance that sources never change
after the last sample. Unselected scope remains wholly unknown, even when the
selected names happen to be all files now present.

Missing, unreadable, binary/NUL, overbudget, excluded, nonlocal fact shape or
unsafe pathname in any selected input causes the whole attempt to refuse
without partial graph publication. Do not catch general parser/Contract/IO
errors as harmless empty file facts; do not lower or artificially tune the
native 4 MiB budget for upstream tests. Do not retain a fake skipped entry or
count bytes not read. No full-source omission metadata/census is added here;
that is a separate potential later change.

## Revision, proof, status and warm/full transitions

Store exact sorted bounded selected catalog (`path`, `language`, actual
content hash), explicit schema/certifier/profile version and domain-framed
revision hash separate from full or ordinary JS/TS `selective::revision`.
Bind source-free certified publication facts/raw cache and same checkout
binding in one transaction. Reuse existing derivation evidence JSON privately
with a strict typed `fileLocalSelected` marker/catalog, `units:null`, and no
framework/SCIP or global-resolution proof. No SQL schema/user_version bump.
Zero reference/attempted count if the admitted facts actually have no refs;
that is local recorded scope, not global resolution completeness. Record actual
`extracted`, `reused`, `files`, sourceChanges and graph counts; on first success
`published:true`, skipped counts zero only because all requested file-local
inputs truly succeeded. Persist `origin:scopedWorktree`,
`gitState:selectedPathsOnly`, exact private `_localCliRoot` computed from held
checkout, `immutable:false`; no git object scan or clean-Git claim. Expose a
bounded explicit selected-only mode/count from the actual profile/provenance on
local report/status without paths or source/metadata values in remote status.
Existing status remains `index.state=publishedUnqualified`, `scan:null`, no
`publication_scan` or `project_rank_hint` row. Do not repurpose the
`LocalGraph.partial` diagnostic-only flag to imply full coverage; navigation is
only over recorded facts, no absence proof outside the selected catalog.

Initial warm profile intentionally permits a manual repeat/edit of the same
exact enrolled set of existing selected source paths only. Validate bounded
prior typed proof/catalog/revision and source-free published/raw cache facts,
no full scan receipt/ordinary units/rank hint/SCIP/source retention, same held
checkout and current derivation epoch. Freshly reacquire exactly the enrolled
set, with actual stable content identities and same file-local certifiers;
never read other paths. Byte-identical no-op returns same exact selected
revision without graph rewrite and `published:false`, only after validate
current persisted selected facts; changed accepted selected file rederives
actual entire selected set and publishes atomically, old reader pinned.
Unsupported changed set, missing tracked leaf, stale epoch/proof or ambiguous
scope refuses (no misleading success/no destructive partial replacement).
Broader scoped add/remove support may be specified separately; a user can
explicitly perform full index/sync to broaden and remove stale paths today.

Full index/sync MUST derive and publish its own distinct full revision domain
from actual admitted checkout scan—even if selected set was coincidentally all
files, and even if their source facts compare equal. Clear the selected-only
certificate through normal atomic full publication, attach actual full scan
and rank hints only if actually supported/observed, get same graph/revision as
independently fresh **full** index of the same logical inputs. A selected
publication does not become full through a metadata-only update, a no-op, a
watch pending counter or `status`. An older `.74` reader already ignores
unknown derivation JSON keys, sees `units:null` and refuses ordinary selective
update; old reader status remains `publishedUnqualified`/`scan:null` and scoped
provenance. New reader never infers selected profile from legacy/manual rows.
Stale/forged profile or changed epoch requires explicitly authorized full
reconciliation rather than silently using old raw facts. P31 `repair-derived`
excludes selected-only via scoped origin, missing ordinary units/current full
receipt and rank-marker rules; no new repair authority. Clear/drop cascades
must remove only that profile's exact evidence and preserve peers. Verify a
rank marker and other stale facts cannot be erased by unindexed activation.

## Verification

Use actual old immutable `.74` CLI first, exact source/blob and adapter hashes
from the prior frozen complete 48-body profile; never rewrite original tests or
change their receipt projection. Execute complete original 48 bodies again
through same exact adapter/support modules with new CLI/probes. Use separate
expectation/replay driver or parameter that preserves historical frozen
expected-red runs, no synthesized success, no replacing historical outcome;
only actual unchanged-body two gains credibly count, same existing denominator
and no general language/framework parity claim.

Authored temp-only Mac/Linux local CLI and native SQLite controls:
- Explicit selected creation in new external archive and existing explicitly
  unindexed marker; exact nonempty file rows even when nodes absent; actual
  configuration key exact structural-v1 metadata/signature-is-key only, not
  value/retained body; unexpected additional metadata/diagnostic/edge/ref/node
  shape refuses, no trim. `conf/routes`/`*.routes` and a supported-extension
  routing file with actual nonlocal refs are negative controls. Include
  malformed/unreadable/large unselected and deceptive same-name source, but
  their successful coexistence alone is NOT evidence zero unselected reads.
  Instrument actual production held-path acquisition/list/metadata operations
  via a narrowly test-only observation seam on the real I/O layer (all opens,
  file-body reads, and directory list/enumeration operations in this path,
  no mocked scanner/fake return), or a confined actual syscall/open/list trace
  against the immutable CLI. Record positive selected body reads and allowed
  fixed ancestor metadata probes, and exact absence of unselected file-body
  reads/opens or directory enumeration. A selected-only guard mutant that
  actually opens an unselected sentinel or invokes a real directory list/full
  scanner must fail the observed-I/O assertion; unrelated malformed content
  refusal/compile failure/empty observation does not count as a killed mutant.
  If using an observation seam, ensure no alternate production acquisition
  path bypasses it and accurately label that level of evidence; if using
  syscall tracing, scope paths/FDs to the disposable checkout and retain
  actual named counters. No unselected user-file access or real platform
  quotas. Unknown repo/default/env-only/implicit root
  refusal; no DB or lease on rejected preflight. Existing ordinary full/SCIP/
  retained/unbound/legacy/manual/unknown/wrong root publication refuses new
  selected-only branch and retains its exact graph and proofs. Existing
  ordinary selective tests and no-retention defaults unchanged.
- Real same selected set no-op then changed bytes: exact path/lang/hash and
  actual key/node/edge rows; pinned old reader vs fresh new revision, same
  selected input independent selected graph equality, warm/fresh selected
  revision equivalence for identical actual selected bytes. Changed subset,
  missing leaf, malformed/cross-file-ref extraction, unsupported language,
  oversized/binary, symlink, hardlink, FIFO/dir, traversal, excluded managed/
  Android path, linked/invalid config marker, nested repository or unsafe root/
  DB alias all bounded refusals without opening foreign bodies. Add actual
  distinct same-inode selected leaf/ancestor alias tests and case-equivalent
  excluded-directory checks; actual Mac case-insensitive path spelling,
  uppercase alias, and canonical positive where available, otherwise explicitly
  mark host/volume unverified (must not silently enable unsupported actual-name
  certification).
- Existing archive target marker with corrupt optional rank hint (including null
  tokens), malformed marker/unknown schema/foreign trigger, extra/ambiguous
  peer-owned FK-disabled edge/ref/qualifier/FTS rows: refuse before any target
  or peer erase and prove exact reader/peer preservation. Real busy lease,
  replaced archive/name/parent/checkout, deterministic replacement between
  exclusive-create and SQLite initialization (old/new inode and sidecar bytes
  not changed by a refused initialization), stale regular `-wal`/`-shm`/
  `-journal` while main absent (no fresh DB initialization or unauthorized
  sidecar removal), existing pinned-reader→writer replacement before init,
  source same-size edit/rename after sample before commit, actual data_version/ABA same revision external commit,
  real SQLite failure in final graph/evidence write (bounded temp trigger only
  if canonical admission allows intended fault path; prefer actual SQLITE_FULL
  or existing deterministic final fence), no partial writes and successful
  restored retry. P31 repair of selected-only refused without alteration.
- Explicit full index/sync after selected-only (include previously unselected
  legitimate source and remove missing selected leaf): actual normal full
  receipt/rank evidence if admitted, full canonical fresh graph/revision equal,
  old selected reader unchanged, no stale marker. Old epoch selected marker
  fixture refuses scoped replay, not an actual prior released selected format.
  Legacy actual `.74` reader remains useful/read-only with explicit unknown
  completeness; older ordinary `.74` archive upgrades only via explicit full
  sync, no implied selected profile. Actual archived old `.74` baseline and
  new receipt separate, no fake driver status.

Relevant last measured `.73` missed branch sides: selective/policy.rs 25/86,
compat.rs 17/62, compat/checkout.rs 4/22, CLI lib.rs 8/66, selective.rs 6/38,
core Store 5/68, repository 6/46, archive_reader 3/10. Select meaningful actual
existing failures/guards, not merely branch execution. Candidate specific
compiled mutations: admit nonlocal/unsafe extra key metadata or bypass exact
suffix/detector/spelling/path/identity certifier; accept dirty rank/unindexed
marker or stale CAS; mark selected snapshot as full or actually read/list
unselected input in production acquisition (observed I/O guard). Actual named baseline green,
real compiling mutant precise failing assertion, restored green; compile error,
timeout or non-run uncredited. Exact product/test/driver/CLI/SQL witness hashes
and independent read-only review before scoped commit. Full independent QA and
stable/token gates outside this slice.

## Implementation refinement: initial source and host-name certification

The existing native data adapters intentionally do not claim complete language
parsing: generic YAML/Twig may produce zero tracked facts, config YAML may
retain preceding complete documents after a malformed later one, and Java
properties keys may be ignored on unsupported syntax. Selected-only admission
therefore requires a separate stricter source-shape check before extraction.
For YAML use the existing pinned tree-sitter YAML grammar over the entire input,
refusing error/missing nodes and unsupported alias/anchor/tag/directive forms;
this is a bounded syntax certificate, not full application semantics. For
properties admit a conservative plain single-line key/value form with explicit
separator and simple bounded key characters (blank/comments allowed); refuse
escapes/continuations or unsupported key syntax rather than interpreting it.
For Twig admit literal tracking text and simple balanced `{{ identifier }}` /
`{{ object.member }}` expressions only, refusing unsupported tags, comments,
filters, calls, unmatched markers, imports or broader syntax rather than
inventing a Twig parser or asserting complete semantics. This is a general
strict source-shape profile, not a fixture-name bypass; allowlisted exact
native facts and actual source range checks still apply. The actual original
three file inputs meet these explicit shapes; real malformed/unsupported
selected examples remain refusal tests. No change to ordinary full parsing.

Initial held-name implementation targets Linux only, with an explicit supported
case-sensitive filesystem proof (tmpfs or ext-family directory with the actual
casefold flag proved off), exact `/proc/self/fd` held-path equality and nofollow
visible entry/ancestor stamps. Unsupported filesystems, unobservable name
facilities, casefolded directory and macOS name/case semantics without actual
certification refuse this new profile. No macOS positive coverage claim and no
ordinary/full Mac behavior change. Conservative case-equivalent hard-directory
policy applies even on a case-sensitive filesystem so uppercase excluded names
cannot become ambiguous policy aliases.

### Ordinary fallback diagnostic preservation
The dispatcher must not collapse the existing ordinary scoped lexical Result into a boolean diagnostic. Preserve the precise cause prior to any writer acquisition; a mixed profile remains rejected. No graph derivation, admission rules, source normalization or fallback authority changes.
