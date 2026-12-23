//! A generated-looking basename is a ranking hint, never a proof or admission filter.
pub fn looks_generated(path: &str) -> bool {
    let basename = path.rsplit('/').next().unwrap_or(path);
    const SUFFIXES: &[&str] = &[
        ".pb.go",
        ".generated.go",
        ".pulsar.go",
        "_mock.go",
        "_mocks.go",
        "_pb2.py",
        "_pb2_grpc.py",
        "_pb2.pyi",
        ".pb.cc",
        ".pb.h",
        "Grpc.cs",
        ".g.cs",
        "OuterClass.java",
        "Grpc.java",
        ".pb.swift",
        ".g.dart",
        ".freezed.dart",
        ".pb.dart",
        ".pbgrpc.dart",
        ".chopper.dart",
        ".generated.rs",
        ".min.js",
        ".min.mjs",
        ".generated.js",
        ".generated.ts",
        ".generated.jsx",
        ".generated.tsx",
        ".gen.js",
        ".gen.ts",
        ".gen.jsx",
        ".gen.tsx",
        ".pb.js",
        ".pb.ts",
        "_pb.js",
        "_pb.ts",
    ];
    SUFFIXES.iter().any(|s| basename.ends_with(s))
        || basename.starts_with("mock_") && basename.ends_with(".go")
}

#[cfg(test)]
mod tests {
    use super::looks_generated;

    #[test]
    fn exact_go_marker_is_a_basename_hint_not_a_directory_or_substring_rule() {
        assert!(looks_generated("api/x.generated.go"));
        for path in [
            "x.generated.go/ordinary.go",
            "x.generated.notes.go",
            "foo.generated.notes.py",
            "x.generated.go.bak",
        ] {
            assert!(!looks_generated(path), "{path}");
        }
    }
}
