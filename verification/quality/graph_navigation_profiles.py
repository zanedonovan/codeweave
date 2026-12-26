"""Original graph declarations, an optional mixed archive/SDK measurement."""
NAME="graph-navigation-mixed"
SOURCE="a6525d9b789ce10419d5ad1c1e6b256b24203037ba494f1fca1e401ddb86be79"
INDEXED=[147,165,179,197,216,222,239,253,262,356,380,389,403,425,433,439,445,454,463,476]
INLINE=[557,571,580,589,597,609,618]
LINES=INDEXED+INLINE
SCOPE="mixed archive-cli + candidate graph-query-probe; 20 indexed-source and 7 inline-original; not archive-only"
COUNT_NAME="graph-navigation-counts.jsonl"
ROLE="mixed-archive-graph-probe"
COPIES={"adapter.mjs":"quality/graph_navigation_adapter.mjs","cli-base.mjs":"portable_bodies/adapter.mjs"}
def profiles():
    if LINES!=sorted(set(LINES)) or len(INDEXED)!=20 or len(INLINE)!=7:
        raise ValueError("changed mixed graph census")
    return {NAME:dict(subject=ROLE,family=NAME,runner="quality/graph_navigation_runner.py",
        selector="quality/phase16_sites.cjs",sources={"graph":SOURCE},sites={"graph":LINES},
        manifest="45557db0b1f7091e80e9a0b07c367bc8cb711a614a98cd100835890a0b82fe1b",
        count=27,declarations=27,aliases=("../src/index","../src/graph/traversal"),
        drivers=["quality/graph_navigation_profiles.py","quality/graph_navigation_probe.py",
                 "quality/graph_navigation_lane.py","quality/graph_navigation_audit.cjs",
                 "quality/graph_navigation_assertions.mjs","quality/context_archive_lane.py",
                 *COPIES.values()],copies=COPIES)}
