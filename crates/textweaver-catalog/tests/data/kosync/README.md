# KOSync fingerprint test values

`vectors.json` holds the published test values for KOReader's partial MD5, the fingerprint position sync names a book by. It comes from the kosync-conformance project (https://github.com/pid1/kosync-conformance, file `vectors/vectors.json`), copied unchanged. Its license, BSD 3-Clause, is `LICENSE` beside it, also unchanged.

The two files were fetched once, on Wednesday, December 16, 2026, with textweaver's neutral User-Agent, by the orchestrator, and copied here by hand. No test fetches anything.

The tests in `crates/textweaver-catalog/src/fingerprint.rs` read `vectors.json` at build time. They make the generated data from the file's own formula, and the 1 GiB sparse case from a made-up source in memory, so no large file is written. The two digests for KOReader's own sample books are not tested, since textweaver does not have those books.
