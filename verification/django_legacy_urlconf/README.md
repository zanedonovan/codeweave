# Legacy Django URLconf include: bounded static parity

**Origin:** [unmodified SpannerCG case, extraction.test.ts L5935–5960](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/extraction.test.ts#L5935-L5960). The required predicate is that the incoming depth-2 impact of the **file** `app/urls.py` contains the root `urls.py`. The two modules having identical basenames is intentional.

**Runtime boundary:** [Django 3.2.25 source](https://github.com/django/django/blob/3.2.25/django/conf/urls/__init__.py) exported both named members. [Django 4.0 removed `url()`](https://docs.djangoproject.com/en/4.0/releases/4.0/#features-removed-in-4-0), even though this upstream static fixture declares 4.0. No Django application, version detection, import or request dispatch is run by this slice.

A separate invocation of the pinned, unchanged Vitest case passed (one selected, 605 skipped). The negative controls intentionally do **not** copy the upstream regex's false positives. A compiled mutation disabling only the authenticated legacy `url` name failed the original fixture's route assertion; restoring it passed the eight-test `python_frameworks` suite. The suite also checks legacy named aliases, non-include view withholding, false factories, package/file ambiguity, removal, and the unchanged modern URLconf.

## Replay
Use a built, clean pinned upstream checkout (Node 24), a native CLI built at `a6626d480fb3ac3fef3685513c5dd9823adc7cce`, and the candidate CLI. From the repository root:

```sh
python3 verification/django_legacy_urlconf/replay.py /path/to/upstream /path/to/baseline/codeweave /path/to/candidate/codeweave
cargo test --locked -p cg-indexer --test python_frameworks
```

The replay uses fresh temporary checkouts with identical input files for all engines. It checks both `node --file app/urls.py --symbols-only` and `impact file:app/urls.py -f app/urls.py -d 2` against actual upstream local graph queries. Each baseline archive is explicitly reindexed with the candidate, compared to a fresh candidate graph, then reindexed to check the no-op. See `observed.json` for the measured baseline and candidate binary hashes, source identity and all responses (original, baseline, candidate). Both mixed legacy/modern forms are outside this slice. Unlike the original regex, unresolved and shadowed bindings are not accepted as Django imports. No full parity, global coverage or supported-version claim.
