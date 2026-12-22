## Approach

Use clean language CST, a unique declared class/member, accessible factory or constructor, source-coincident caller/target rows and bounded receiver/signature lookup. Exact Swift argument labels and typed parameter evidence matter. Dart named factories contribute the declared class only; they need not allocate an instance. A local single extends chain may yield the declared instance member. C# class members default to private, while internal members can be called within the same compilation. No cross-file or runtime devirtualization guarantee. Preserve compiler precedence and retract invalidated inferred bindings.

## Alternatives and exclusions

Never assign a target by global short name, treat a named factory as proof of allocation or make C# fixtures compile by silently changing their source. Conservative abstention is preferable on unproven constructors, extensions, dynamic, overload, visibility, conditional compilation, duplicate nominal declarations, shadows or compiler-owned source.
