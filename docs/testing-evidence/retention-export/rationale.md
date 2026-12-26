# Preserve each retention reopen separately

The [retention export](../retention-crash-reader-oracle.md#export-retention-observations)
governs evidence from the repository harness. It leaves the store format and
production API unchanged.

Use separate observations of the store before recovery, after recovery and
after retry. A complete head stage can become visible during recovery. A
single recovered observation would conceal the initial absence. Checking a
head and a root independently would also accept a valid root from another
generation. The frozen plan therefore records a complete tuple for each
pre-retry phase. The independent reviewer must obtain the reviewed plan
digest outside the candidate run.

## Encoding profile

Use `keep.retention-evidence.json/1` throughout. Objects have unique ASCII
keys sorted in ascending byte order. Arrays retain order. Strings contain
UTF-8 scalar values without normalization. Escape quotation marks and
backslashes with a backslash. Use the short JSON escapes for backspace, tab,
line feed, form feed and carriage return. Encode other control characters
below U+0020 with lowercase four-digit Unicode escapes. Leave all other
characters literal. Encode unsigned integers in shortest decimal notation,
without a sign. Only lowercase `true`, `false` and `null` are literals. Omit
all whitespace outside strings and omit the final newline.

Reject duplicates, fractions, noncanonical encodings and unexpected schema
versions. The exporter compares an externally supplied plan byte for byte
against its constructed plan. This rejects alternate spellings without
asking a parser to interpret them. The versioned plan and case objects
include their schema names. File digests identify exact bytes. The path and
record type determine the meaning of those bytes.

The [offline controls](../../../xtask/src/durability_crash_matrix/evidence/tests.rs)
check a golden reader record, a changed binary, appended whitespace, a
generation mismatch, missing reader data and separate attempt IDs.
