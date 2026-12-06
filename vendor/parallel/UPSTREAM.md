# Vendored Parallel Snapshot

This directory contains the source snapshot of
[quosep/parallel](https://github.com/quosep/parallel) at commit
`b33cf5039f8cf43fc01bb0b31f89da37302a2dda`.

The upstream repository is public. This immutable source snapshot is retained
intentionally so benchmark runs use the exact recorded implementation rather
than following a moving branch or fetching a Git dependency during CI. The
snapshot is therefore a reproducible benchmark input, not a workaround for
repository access restrictions.

When updating the benchmarked Parallel implementation:

1. Select and record the exact upstream commit.
2. Copy its `Cargo.toml` and `src/lib.rs` into this directory.
3. Update the commit and source-file SHA values in this document.
4. Run the full benchmark repository CI before comparing measurements.

Upstream source blob SHA at the recorded commit:
`dfee838b9ad53d1ca6557365342714237adf5cd4`.

This is a benchmark-only vendored snapshot, not a second maintained Parallel
implementation. Feature or behavior changes must originate in the upstream
repository first.
