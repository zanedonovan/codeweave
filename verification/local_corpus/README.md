# Local checkout and archive behavior

Run on Linux from the repository root:

```sh
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p cg-extract --example portable_body_probe
python3 verification/local_corpus/run.py --upstream ../upstream --cli target/debug/codeweave --probe target/debug/examples/portable_body_probe --out /tmp/local-corpus.json
python3 verification/local_corpus/control.py --cli target/debug/codeweave --out /tmp/local-corpus-controls.json
```

[Original-body results](observed.json) bind three unchanged TypeScript files, 21 declarations, the native CLI, and the extraction SDK probe. Nineteen cases assert on Linux. The original Windows-only case is not included in that denominator. Another case returns before its assertions on Linux; a separate mandatory-assertion probe verifies this on both lanes. Neither is counted as a pass.

The native lane uses metadata-only `check-root`, real publication and archive `files`/`node`, the native extension detector, and `affected` on changed paths. The original calls `isTestFile` for ranking; matched path classifications are not proof of identical ranking. Demo/fixture paths alone are not affected-test candidates. The original scanner test titled “should follow valid symlinks to directories” merely asserts that a file reachable by its real path is found. Codeweave does not follow discovered directory symlinks.

[Separate authored controls](controls.json) index actual small fixture trees beneath a temporary HOME. They distinguish retained source from unretained data, unpublished checkout edits, explicit retention revocation, absent IDs, and a real affected test from an importing demo. Rejections exercise disposable paths only; the two real system paths receive metadata-only checks, never a scan. These Linux observations do not constitute Windows qualification or a general security audit.
