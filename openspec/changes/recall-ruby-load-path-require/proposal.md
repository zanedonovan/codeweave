# Recall a local Ruby load-path dependency

Port the literal file-path matching behavior of the pinned SpannerCG `emitRubyRequireRefs` and `matchByFilePath` into the existing native language-dependency pass. Keep exact path preference, then a unique same-language path-component suffix; avoid Ruby loader execution or guessing among competing load-path roots.
