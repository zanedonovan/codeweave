#!/usr/bin/env python3
"""Compare the pinned upstream inventory to a real binary. 'Recognized' is not semantic parity."""
import argparse, json, re, subprocess, tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
CLI={
 "connect":"Different command: stdio bridge to authenticated MCP, not onboarding to an upstream instance.",
 "setup":"Sets up the selected SQLite DB. No GCP provisioning, registry database or emulator.",
 "uninit":"If present: detach the exact repoId mapping, dry-run by default; deliberately preserve hooks and graph files. drop-repo explicitly removes a named graph.",
 "census":"Read-only corpus report by default. Local compatibility mode --write/--yes merges recommended excludes, not cloud setup.",
 "drop-repo":"Local exact repo ID + affirmative deletion, not a remote deletion command.",
 "index":"Full repository publication with raw extraction cache + optional SCIP. No cloud push modes.",
 "sync":"Same local snapshot semantics; reuses extraction, rebuilds links, not Spanner row-level changes.",
 "status":"Graph status plus authenticated dashboard. Counts/schema/output differ; not upstream HTML export.",
 "query":"Symbol lookup. Rust emits JSON, ranking/filters and paths differ.",
 "explore":"Indexed static context; no runtime proof or equivalent ranking/token budgets.",
 "repos":"Lists repos in this local/shared file, not the upstream registry.",
 "prompt-hook":"Optional explicit local stdin UserPromptSubmit adapter: bounded name/path hints; no discovery, source injection, or automatic hook installation.",
 "node":"Snapshot symbol/file lookup, with opt-in stored code; not live checkout fallback.",
 "files":"Snapshot file listing; literal CLI option names may differ.",
 "daemon":"Explicit foreground supervised writer/HTTP; no transparent per-project upstream daemon/proxy registry.",
 "serve":"Read-only stdio, official rmcp; no indexing as a side effect of discovery.",
 "unlock":"No manual stale-PID unlink needed; cooperative file locks released by OS. writer-status inspects.",
 "callers":"Typed incoming graph edges; references are labeled, not all calls; non-identical graph.",
 "callees":"Typed outgoing graph edges; non-identical graph.",
 "impact":"Bounded static reverse graph reachability.",
 "affected":"Finds statically reachable test-shaped files, not proof which tests suffice.",
 "install":"Explicit client/profile install with preview/compare; no mutation of discovered profiles or permissions.",
 "uninstall":"Only removes matching managed entry; independent from uninstalling the binary.",
 "upgrade":"No in-process npm upgrade; follows installation method.",
 "version":"Normally --version (not the same upstream subcommand)."
}
FW={
 "astroResolver":"Partial: native frontmatter and evidenced imports/components only.",
 "svelteResolver":"Partial: visible component bindings; not complete SvelteKit routes and layouts.",
 "vueResolver":"Partial: documented SFC binding rules and aliases; not plugin or runtime registration.",
 "playResolver":"Partial: static Play conf/routes declaration/reference facts; not full method binding.",
 "springResolver":"Partial: static Spring config key facts; not Java DI/application wiring.",
 "drupalResolver":"Partial: routing YAML declarations; not a full Drupal container/router.",
 "terraformResolver":"Six-file .tf/.tfvars/OpenTofu/Nix corpus: matched 26/26 edge sites. No remote resource evaluation; not all resolver behaviors.",
 "goResolver":"Some package-local/static/import cases and real SCIP Go call sites; not exhaustive framework semantics.",
 "rustResolver":"Rust native extraction + real rust-analyzer SCIP, not a like-for-like framework-resolver test.",
}
SYNTH={"vueEdges":"Partial explicit SFC component-import binding, not equivalence to upstream global Vue synthesis.",
"mybatisEdges":"Namespace-qualified references to local SQL fragments at extraction time; not complete cross-file mapper proxy synthesis.",
"cppEdges":"Some uniquely evidenced same-translation-unit scopes; not all dispatch cases.",
"nixOptionEdges":"Static imports checked; no evidence of full upstream Nix option-synthesis parity.",
"goCrossFileMethodContainsEdges":"Partial explicit Go receiver ownership; not a complete pass-equivalence measurement."}
FW.update({
 "goframeResolver":"Bounded original fixture: direct GoFrame request metadata + exact request-pointer handler; no proof of actual router registration.",
 "fastapiResolver":"Static imported FastAPI/APIRouter instance decorators and literal HTTP verbs/paths only; mounted router prefixes/deployment are not inferred.",
 "djangoResolver":"Static URL patterns with an imported path function and uniquely bound views in this repository. A paired Django fixture exercises route-to-class and file imports; arbitrary URLConf evaluation is unsupported.",
 "flaskResolver":"Directly bound Flask/Blueprint decorators with known literal methods and paths. Both stacked route edges recovered on the original fixture; dynamic app registration is not verified.",
 "reactResolver":"Native JSX spans do not imply route-to-component edges: original /home-to-Home relationship missing in the pinned React Router example.",
})
SYNTH.update({
 "goframeEdges":"Scoped declared request type to unique canonical method; original small fixture checked with exact spans.",
 "celeryEdges":"Genuine decorator/source binding, .delay/.apply_async and qualified aliases; skips unproven third-party decorator instances.",
 "sidekiqEdges":"Unique scoped job class + instance perform; Ruby sources and deleted/ambiguous reindex controls.",
 "nixOptionEdges":"Static visible option definitions and module config writes in returned attrsets. No Nix evaluation or module merge semantics.",
 "cFnPtrEdges":"Partial same-TU typed C struct slots. First sample is not representative; wider original macros, typedefs and cross-file cases can fail.",
 "erlangBehaviourEdges":"Static declared OTP behavior, exported callback, unique module identities and matching arity; heuristic candidates only.",
 "thunkEdges":"Verified local/imported Redux Toolkit createAsyncThunk payload creator and its callback-dispatch parameter; alias/scope controls; not all Redux actions, middleware or RTK Query.",
 "registryEdges":"Partial literal named constructor registries, referenced from dynamic class lookup in the same class; not generic JS data flow.",
 "closureCollEdges":"Static typed Swift/Kotlin callback fields and dispatch; not arbitrary higher-order control flow.",
 "piniaEdges":"Authenticated options/setup stores and returned actions with static scoped receiver; no general Vue runtime state.",
 "springEdges":"Bounded Spring event publication to annotated listener methods using uniquely declared types and static publisher bindings. Four original pairs reproduced; not general DI or runtime registration.",
 "rtkEdges":"Scoped genuine RTK Query createApi builder endpoints and destructured normal/lazy/mutation hooks. Five reference relationships reproduced; ambiguous hook spellings abstain.",
 "vuexEdges":"Bounded module actions/commits and known Vuex createStore registration. One of two pairs on original; refusing absent ./store is intentional. Both agree on a separately labelled corrected fixture.",
})
# Phase-5 validated shapes. Registry names are not claims of pass equivalence.
FW.update({
 "springResolver":"Scoped literal configuration-key and declared Java type/method relationships. No runtime bean discovery, qualifiers, profile resolution or classpath construction.",
 "laravelResolver":"Source-grounded PHP event dispatch/listener slice; not Laravel's complete route/model/container resolver.",
 "reactNativeBridgeResolver":"Scoped JS NativeModules and native source registrations on a small original+controls corpus. No app build, device or autolinking.",
 "expoModulesResolver":"Source-marked Expo JS/native bindings per nearest package and platform. Logical alternatives, not cross-platform calls.",
 "fabricViewResolver":"Static imported codegen spec and explicit provider registration only; no inferred native UIView from a name alone.",
})
SYNTH.update({
 "cFnPtrEdges":"All 23 tagged pairs on fourteen literal reference C projects in phase 4; constrained header/typedef/macro and table shapes, not a C evaluator.",
 "laravelEdges":"Six exact pairs on the literal reference case plus source, package-identity and stale-config controls; compiler/registration behavior not executed.",
 "mediatrEdges":"Source-correct bounded static dispatch. Raw original 3/4; its ISender.Publish does not exist in scope. Correct IMediator receiver 4/4.",
 "mybatisEdges":"Direct mapper method to unique namespace-qualified SQL statement, and visible fragment includes. Overloads, databaseId variants and duplicate candidates abstain.",
 "cppEdges":"Bounded visible C++ declarations, typed receiver, matching overrides. Virtual dispatch a candidate, not an unconditional direct call.",
 "ginEdges":"Static Gin registration candidates and terminal route relation; not proof of actual middleware execution.",
 "expoXPlatEdges":"Authenticated platform definitions recorded as alternatives; not direct native-to-native calls.",
 "rnXPlatEdges":"Source-backed NativeModules targets and platform alternatives; no indiscriminate same-name join.",
 "fabricNativeEdges":"Requires explicit component provider mapping, manifest scope and unique native view. Plain UIView does not prove a spec implementation.",
 "rnEventEdgesList":"No source-backed emitter/listener synthesis on the three measured event inputs; events remain unestablished there.",
})
def main():
 ap=argparse.ArgumentParser(description=__doc__);ap.add_argument("binary",type=Path);ap.add_argument("--output",type=Path,required=True);a=ap.parse_args();b=a.binary.resolve()
 surface=json.loads((HERE/"upstream-surface.json").read_text())
 assert set(CLI)==set(surface["cli"])
 v=subprocess.check_output([b,"--help"],text=True)
 names=set(re.findall(r"^  ([a-z][a-z-]+) +",v,re.M))
 def flagset(lines):
  return set(re.findall(r"(?<![\w-])--[a-z][\w-]*",lines))
 commands={}
 for name,u in surface["cli"].items():
  help_probe=subprocess.run([b,name,"--help"],text=True,capture_output=True,timeout=10)
  match=help_probe.returncode==0 and f" {name}" in help_probe.stdout
  flags=flagset(help_probe.stdout) if match else set()
  orig=flagset("\n".join(u["declared_options"]))
  commands[name]={"notes":CLI[name],"same_spelling":match,"visible_in_root_help":name in names,"upstream_long_options_not_listed":sorted(orig-flags),
                  "upstream_long_options_listed":sorted(orig&flags)}
 # Per-extension synthetic census tests recognition only, with distinct filenames. No execution of fixture source.
 with tempfile.TemporaryDirectory() as tmp:
  d=Path(tmp); results={}
  for ext,label in surface["extension_defaults"].items():
   (d/("single"+ext)).write_text("\n")
   r=json.loads(subprocess.check_output([b,"census",d],text=True))
   results[ext]={"upstream_default":label,"observed_rust":next(iter(r["byLanguage"]),None) if "byLanguage" in r else next(iter(r.get("languages",{})),None)}
   (d/("single"+ext)).unlink()
 data={"upstream_commit":surface["upstream"],"notes":"Snapshot of observed/hand-reviewed public contracts, NOT a total parity percentage. CLI spelling is verified by requesting command --help (including hidden commands); visibility on root help is separate; identical option names and syntax IDs do not imply identical semantics.",
 "cli":commands,"additional_rust_commands":sorted(names-set(surface["cli"])-{"help"}),"extensions_on_empty_file":results,
 "registered_framework_resolvers":{k:FW.get(k,"No independent pass-level equivalence evidence; native declaration facts or SCIP are not a substitute.") for k in surface["registered_framework_resolvers"]},
 "synthesis_and_go_prepasses":{k:SYNTH.get(k,"Not independently demonstrated equivalent. A matching raw parser fixture cannot certify this project-wide pass.") for k in surface["callback_synthesis_passes"]+surface["pre_synthesis_go_steps"]},
 "config":{"extensions":"Explicit language override on recognized parser. Not full fuzzy inference.","exclude":"gitignore-style filtering; tested.","include":"explicit inclusion; tested","includeIgnored":"explicit ignored-file override; tested","storeSource":"CLI choice every publication; do not assume project JSON auto-enables sensitive source storage."},
 "mcp":"See paired-mcp.json: nine actual calls per implementation; successful content is textual in upstream vs JSON text in Rust. Real negotiated protocols can differ.",
 "api":"The Rust crates are not drop-in npm/TypeScript imports. No original cloud schema/IAM/migrations; no GCP or Spanner expected under this project's scope.",
 "further_scopes":"No matched-agent token-saving or tool-call benchmark, vulnerability study, or production workload test."}
 a.output.write_text(json.dumps(data,indent=2)+"\n")
if __name__=="__main__":main()
