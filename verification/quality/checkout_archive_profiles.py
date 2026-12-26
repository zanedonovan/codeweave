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
    return results
