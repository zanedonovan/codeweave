# Laravel events

Codeweave joins an inline `event(new Type(...))` in a PHP method to a public listener `handle`. It understands two original SpannerCG mechanisms:

- a parameter with the same class type (including a union), in Laravel's conventional `app/Listeners` directory and namespace;
- an actual `$listen = [Event::class => [Listener::class]]` property in a suitable provider. This also covers a method with no typed parameter. If the handler does declare a type it must agree.

Class identities use PHP namespaces and imports/aliases, scoped to one application root. The optional nearest `composer.json` must declare a runtime dependency on `laravel/framework`. Manifests are bounded and never executed or followed through symlinks. When no manifest is observable, the fallback is a conventional provider map that binds a real compatible handler. `frameworkEvidence` records this weaker basis.

Both endpoints are source methods. `eventType` is the referenced FQN; `definitionInScope` distinguishes a local declaration from an imported-only type. Known duplicate types, non-instantiable local event classes, abstract listeners, shadowed event functions, method calls on unrelated receivers and queued-job dispatch are not linked. The result is a static candidate, not an observed event delivery. Runtime service providers, arbitrary callbacks, custom discovery directories, multi-namespace/grouped-import syntax and the separate subscriber API are not evaluated. A project with only typed conventions and no manifest or verifiable provider map deliberately produces no candidates.

**Reproduce.** `cargo test --locked -p cg-indexer --test laravel_events`. [The paired run](laravel-probe.json) uses the pinned original CLI and this Rust CLI on two inputs: all 13 files of its test, and the eight-file subset with no generated event class definitions. Both cases compare exact natural endpoints, kind, event and dispatch site; they are two versions of the same example, not twelve independent cases. Run `laravel_probe.py --binary /path/to/codeweave --upstream /path/to/built/reference --output /tmp/laravel.json`. [Selected mutations](laravel-mutation.json) test framework-manifest and event-type guards: `laravel_mutation.py . /tmp/mutants.json`.
