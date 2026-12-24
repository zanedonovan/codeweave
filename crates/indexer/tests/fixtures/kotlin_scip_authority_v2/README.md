# Kotlin SCIP source-authority unit fixtures (v2)

These five inert, newly authored Kotlin sources are inputs to the existing
`overlay::kotlin_names` native unit tests. The historical P31 compiler fixture
directory was absent from the recovered source checkout, and its exact bytes
were unavailable. These inputs are **not a restoration or a reconstruction**
of that directory, its authentic compiler artifacts, or historical comparison
receipts.

The tests identify unique literal source anchors independently of the extractor
and calculate occurrence coordinates directly from these bytes. They retain
the previous five semantic test cases: declaration versus recursive use,
ordinary invocation versus property/function-value/constructor/local uses,
same-row overload identity and ambiguity, role precedence, unknown versus
explicit UTF-16 ranges, and duplicate mixed-language compiler-key retraction.
The Documents in these unit tests are synthetic, not outputs of a current
SCIP producer. No new upstream comparison or historical compiler credit is
claimed. The CRLF file is intentionally tracked without newline conversion;
the Unicode body includes a non-BMP scalar before the call.
