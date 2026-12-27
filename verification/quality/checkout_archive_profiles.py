"""Exact original directory scope and sync declarations; independent archive roles."""
SCOPE_NAME="directory-scope"
SYNC_NAME="checkout-sync"
WORKTREE_NAME="worktree-original"
WORKTREE_LINES=[74,81,86,92,96,102,108,157,167,173,181,254,334,343,349,358]
WORKTREE_SOURCE="5ac760c815f5ee55d4bdacf62729e65e25353142db070c4d363dfaff2a729330"
WORKTREE_MANIFEST="25daf7b42b3895ff9a19dc2e6fda9cba6536046a93112e887420c5051440820f"
WORKTREE_SCOPE="archive-cli; local topology and same-session native rmcp stdio; no cache or live-rebind equivalence"
SCOPE_LINES=[6882,6898,6914,6932,6946,6970,7038,7064,7094,7113,7142,7166,7197,7234,7258,7279,7296]
SYNC_LINES=[481,489,501,513,524,588,603,619,800,816,825,832]
HOOK_ASSERTION_LINES=[588,603,619]
SCOPE_SOURCE="1627d502549b9ceafef84310977c4a925862ac429c689eb78621542aec84eb5a"
SYNC_SOURCE="70887940df90f96ed3266c901cf7964fc7d7bade3e269c4a0dfcc93b82ab6745"
SCOPE_MANIFEST="9231f676e18914dd8c90a4e404cfa83312fd869dfe321428cce44b451efa2fbe"
SYNC_MANIFEST="fdb82a9cfe31de5bd20bcf068b894deb3501c12cf2eb9644a89754f1887ce944"
SCOPE_RECEIPT="archive-cli; published file selection and actual local scope; native grammar warm-up no-op only"
SYNC_RECEIPT="archive-cli; actual incremental index/sync/query; original initSync config semantics"
PUBLICATION_PROFILES=(
    ("full-index","extraction",SCOPE_SOURCE,[6668,6704,6732,6757,6791,6806,6823,6837],
     "990b559e8115437ab8ae803ef6c18807708da3874dbe13a0e6e9bf908280e7d6","69e01408664a2d264bf10399ec8c1da1059da4d646f7e41a3f1fc8d334e6c7dd",
     ("../src/extraction/languages/c-cpp","../src/extraction/grammars","../src/extraction","../src/utils","../src"),
     "actual full or selected-path index, sync, file ownership and publication"),
    ("pipeline","integration/full-pipeline","e19c5316846fddf119d0d48d0634ff9e4cc170c31a8017ba1d68eac76b1e8cb3",[93,187,227,253],
     "55afd023e09cda2897753ebb58c518b26f212180dd2ba88d8daf7f9db41b7299","b3657ccf45cd5afa1cf6feb81cfeeae1348e30c360e5b45160d968bcc9f3f666",
     ("../../src/index",),"actual integrated publication resolution, query and sync; parse refusal remains unqualified"),
    ("status","status-json","185e1cb31c12f34be9575ee7b79fac2c582eadcccfd5c23191ff73d61980eb4c",[64,81,90,121],
     "2f0e0803d9f080b83eb45f36598ddddca968f3cb023e5442afa1792df5a07188","132d020ab4429d56a37c60d02cbdc260eccadffd5a5861883a148ae0cb8b23ac",
     ("../src",),"actual direct status CLI, built original launcher and actual version"),
)
COUNT_NAME="checkout-assertions.jsonl"
def profiles():
    results={}
    for name,file,source,lines,manifest,scope,aliases,adapter in (
        (SCOPE_NAME,"extraction",SCOPE_SOURCE,SCOPE_LINES,SCOPE_MANIFEST,SCOPE_RECEIPT,
         ("../src/extraction/languages/c-cpp","../src/extraction/grammars","../src/extraction","../src/utils","../src"),"quality/checkout_directory_adapter.mjs"),
        (SYNC_NAME,"sync",SYNC_SOURCE,SYNC_LINES,SYNC_MANIFEST,SYNC_RECEIPT,("../src/index",),"quality/checkout_sync_adapter.mjs")):
        if lines!=sorted(set(lines)):raise ValueError("duplicate checkout declaration")
        copies={"adapter.mjs":adapter,"checkout-cli.mjs":"quality/checkout_cli.mjs"}
        results[name]=dict(subject="archive-cli",family=name,runner="quality/checkout_archive_runner.py",
            selector="quality/phase16_sites.cjs",sources={file:source},sites={file:lines},
            manifest=manifest,count=len(lines),declarations=len(lines),scope=scope,aliases=aliases,
            drivers=["quality/checkout_archive_profiles.py","quality/checkout_archive_lane.py",
                     "quality/checkout_archive_audit.cjs","quality/checkout_archive_assertions.mjs",
                     "quality/context_archive_lane.py",*copies.values()],copies=copies)
    if WORKTREE_LINES!=sorted(set(WORKTREE_LINES)):raise ValueError("duplicate worktree declaration")
    copies={"adapter.mjs":"quality/worktree_archive_adapter.mjs","checkout-cli.mjs":"quality/checkout_cli.mjs"}
    results[WORKTREE_NAME]=dict(subject="archive-cli",family=WORKTREE_NAME,runner="quality/checkout_archive_runner.py",
        selector="quality/phase16_sites.cjs",sources={"worktree-detection":WORKTREE_SOURCE},sites={"worktree-detection":WORKTREE_LINES},
        manifest=WORKTREE_MANIFEST,count=16,declarations=16,scope=WORKTREE_SCOPE,
        aliases=("../src/sync/worktree","../src/mcp/tools","../src/index"),
        drivers=["quality/checkout_archive_profiles.py","quality/checkout_archive_lane.py","quality/worktree_archive_assertions.mjs",
                 "quality/worktree_archive_audit.cjs","quality/worktree_session_receipt.py","quality/context_archive_lane.py",*copies.values()],
        copies=copies,unsupported_contracts={("worktree-detection.test.ts",254):"same live native stdio index rebind unavailable; no restarted session credit"})
    for role,file,source,lines,manifest,audit,aliases,scope in PUBLICATION_PROFILES:
        if lines!=sorted(set(lines)):raise ValueError("duplicate publication declaration")
        copies={"adapter.mjs":"quality/checkout_publication_adapter.mjs","checkout-cli.mjs":"quality/checkout_cli.mjs"}
        spec=dict(subject="archive-cli",family=SYNC_NAME,runner="quality/checkout_archive_runner.py",
            selector="quality/phase16_sites.cjs",sources={file:source},sites={file:lines},
            manifest=manifest,count=len(lines),declarations=len(lines),scope="archive-cli; "+scope,aliases=aliases,
            publication_role=role,publication_audit=audit,exact_nested_paths=role=="pipeline",
            drivers=["quality/checkout_archive_profiles.py","quality/checkout_archive_lane.py",
                     "quality/checkout_publication_audit.cjs","quality/checkout_archive_assertions.mjs",
                     "quality/context_archive_lane.py",*copies.values()],copies=copies)
        if role=="status":
            spec.update(requires_reference_build=True,launcher="batch_reads/status.cjs")
            spec["drivers"]+=["batch_reads/status.cjs","quality/reference_build.py"]
        results["publication-"+role]=spec
    return results
