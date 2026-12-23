# Page companions, platform source links and stable IDs

The raw lane runs 23 unchanged Vitest declarations at the upstream pin (85 static assertion sites, not 85 independent tests). It uses the actual Rust graph, the versioned SQLite file, and the native bounded-ID/route SDK. Its adapter does not invent a missing caller, transpile a controller, or replace a stored ID prefix. This is the first whole-body comparison of these 23; 18 already had weaker observations. It is not 23 new capability claims.

```sh
python3 verification/framework22/run.py "$UPSTREAM" "$INSPECT_ROUTES" "$CLI" raw.json
python3 verification/framework22/public.py "$OLD_CLI" "$CLI" public.json
python3 verification/framework22/sdk.py "$OFFLINE_DEPS" sdk.json
cargo test --locked -p cg-indexer --test react_routes --test rn_events --test native_mobile
python3 verification/framework22/mutate.py "$PWD" "$PWD/target" mutants.json
```

**What the dedicated controls establish.** In an explicitly declared `@sveltejs/kit:2.20.8` package the stored page-to-server reference targets its own directory’s exported `load` (not any function called `load`). The separately run official manifest scanner independently identifies both sibling pairs. The native source profile requires a static default routes directory and direct data prop. Competing page variants, ambiguous loaders, compiler-owned documents and opaque configuration abstain. A raw snippet without its owning package stays unqualified. An Android `possible_event_callback` remains possible only: React Native's legacy emitter is a global bus. The native helper is source-registered; `javac`/bytecode against the real library verifies only the receiver/argument/SDK signatures. No Android app, JavaScript listener, server, Vite build or workspace script runs. An Expo target whose original ID exceeds 384 UTF-8 bytes receives a bounded ID; shorter node identities are byte-for-byte unchanged. These are navigation and persistence checks, not cryptographic security claims.

**Offline evidence preparation.** `$OFFLINE_DEPS` is a private temporary directory. Copy `sdk/package.json` and `sdk/package-lock.json` there and run `npm ci --ignore-scripts --no-audit --no-fund`. Fetch three published artifacts from Maven Central:

- `https://repo.maven.apache.org/maven2/com/facebook/react/react-android/0.74.0/react-android-0.74.0.module` → `react.module`
- `https://repo.maven.apache.org/maven2/com/facebook/react/react-android/0.74.0/react-android-0.74.0-release.aar` → `react-release.aar`. Extract its `classes.jar` entry as `react-classes.jar`.
- `https://repo.maven.apache.org/maven2/com/google/android/android/4.1.1.4/android-4.1.1.4.jar` → `android.jar`.

The verifier pins the exact artifact bytes, checks the AAR against its published Gradle variant, and records the SDK source/lockfile/compiler. Only temporary in-memory/disk fixtures from this repository are inspected. The previous binary writes no LLVM profiles; current instrumentation remains active. Run mixed-version checks using binaries, not a mock store. A stage-only pre-epoch result is not the final upgrade result.

**Interpreting the raw rows.** On the owner-stage product 11/23 unchanged Rust bodies pass, against 23/23 reference. The two Vue store extraction and two Pinia/Redux pairs, negative RTK query case, two ID helper predicates, original Flutter and React route bodies pass. The three RN event, two Expo, Fabric, RN method pairing, Vuex, positive RTK, two Svelte/Nuxt project snippets and the Express ID-prefix filter remain natural raw differences. Some consume projected framework-specific IDs/metadata or unqualified project fixtures; the typed controls above must not overwrite those failures.
