# Razor typed declarations and physical checkout scope

At reference 0be8aa4, this is **22 separate original Vitest bodies**, six complete groups (62 static assertions): five Razor/C# source graphs and seventeen real filesystem fixtures. Seven of the last seventeen explicitly exercise Git submodules/gitlinks and two more contain embedded repositories. The transport uses real local CLI index/files and scope, and never projects a source-only matcher as Git itself or scans symlinked Git pointers. The source selector rejects changed titles/line sets and requires assertions in each body.

The .65 reader achieved 17/22 (reference 22/22). The new narrow positive is line 6060: an explicitly imported namespace selects the DTO, not the unrelated namesake. The source bridge admits ordinary literal namespace directives and a field-type occurrence inside a simple component body. It checks the raw UTF-16 position, public/non-generic class declaration, project boundary and compiler-owned page, directive and target files. Unmodeled syntax, unsupported directory names, code-behind, ambiguous imports or possible generated-namespace shadows are withheld. Published edges are source navigation, not constructor calls, tag rendering, a full MSBuild classpath or runtime proof.

Three reference assertions for missing type scope or unsupported semantics remain differences: 6005 (unimported view model), 6088 (unimported CatalogService in a different namespace), and 6155 (object.Services). An ordinary class is not a Blazor component. The separate compiler probe uses the genuine Razor SDK, compiles an inert project, and reads field TypeDef handles directly from the resulting PE **without loading the application**. It checks six namespace/import cases, an ordinary vs derived component tag and the invalid vs corrected extension receiver. Line 7279 also remains a deliberate difference: the public reader refuses an invalid UTF-8 ignore policy rather than making excluded files visible.

Commands (paths to immutable binaries and installations explicitly provided):

    python verification/razor_tree23/run.py ../upstream /path/to/codeweave /tmp/cases.json
    python verification/razor_tree23/compiler.py /path/to/dotnet-sdk-8.0.428 /tmp/razor-compiler.json
    python verification/razor_tree23/upgrade.py /path/to/old-cli /path/to/new-cli /tmp/razor-upgrade.json
    cargo test --locked -p cg-indexer --test mediatr razor_
    python verification/razor_tree23/mutate.py . target /tmp/razor-mutants.json

The compiler verifier needs Microsoft .NET SDK 8.0.428 for Linux x64; official release SHA-512 is 33212bb99a2bf003973d41106c7e8fe94208a12958ff601d4a476be379403c85a7dc9183a6ec64dfb44ded7102965be09f35add1758e68e9251bae7891d7b7bf. Restore is offline (empty package source set). All MSBuild files are fixed literals owned by this verifier, not repository-supplied scripts. .NET is not a dependency of shipping Codeweave.
