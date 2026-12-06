# Quosep Benchmarks

A dedicated repository for reproducible performance measurements across the
Quosep toolchain. Benchmark harnesses live here rather than inside the
individual implementation repositories.

## Current targets

- **QSim CPU stabilizer backend** — tableau construction, Clifford width/depth
  scaling, repeated Z measurement, multi-shot aggregation, and detailed versus
  aggregated result APIs.
- **QCI representation boundary** — direct in-process validation versus rkyv
  archive encoding, validated zero-copy access, decoding, and round-trip costs.
- **Parallel batch execution** — sequential QSim execution versus the bounded
  Rayon-backed `quosep-parallel` executor, with fixed circuits and
  configurable job/worker counts.

QCI, QSim, and Parallel dependencies are pinned to immutable Git commits.
The Parallel benchmark uses the public
[quosep/parallel](https://github.com/quosep/parallel) repository directly,
pinned to a specific revision for reproducible measurements. Update the
revision deliberately when changing the implementation being benchmarked.

## Run locally

Requirements: a stable Rust toolchain.

```sh
cargo bench --bench qsim
cargo bench --bench qci
cargo bench --bench parallel
```

The parallel suite compares the same QCI circuits, QSim stabilizer backend,
execution mode, and per-job seeds in both paths. It validates every parallel
result against the sequential result before Criterion starts timing. Executor
construction and workload creation are outside the timed closure; the measured
parallel path includes batch dispatch, scheduling, execution, and result
collection. The sequential baseline includes the same per-job QSim execution
and result collection, but no Rayon scheduling.

The suite varies circuit width (16 and 64 qubits), batch size (1, 8, and 32
jobs), and worker limit (1, 2, and 4 workers). A one-worker parallel run is
included to expose executor/scheduling overhead separately from additional
parallelism. This is a local CPU benchmark; it does not claim that parallel
execution is always faster.

On a CUDA-capable NVIDIA machine with a compatible driver and NVRTC runtime,
run the optional QCUDA suite:

```sh
cargo bench --manifest-path qcuda/Cargo.toml --bench qcuda
```

The GPU-only suite is isolated in `qcuda/Cargo.toml` so the main benchmark
package does not acquire a mandatory QCUDA dependency. It is
intentionally local-only; the standard GitHub-hosted CI runner does not
provide a CUDA device. It checks GPU output against the QSim CPU reference
before timing, and separates backend initialization from steady-state
end-to-end execution.

The QCUDA workload matrix varies 8, 12, and 16 qubits; 2 and 8 layers; and
three circuit shapes: single-qubit rotations, CZ entangling layers, and
singly controlled X gates with alternating positive and negative controls.
Criterion reports throughput by gate count. Each CUDA workload is checked
against the CPU state vector with a maximum amplitude-error tolerance of
`1e-9` before its timed iterations. The same backend is reused across
workloads of a given qubit count to exercise its workspace reuse path.

Criterion stores local measurements under `target/criterion/`. Compare runs
on the same machine, with the same toolchain, power profile, and background
load. Do not compare absolute timings from different machines as if they were
directly equivalent.

## Benchmark suites

| Suite | Workload | What it measures |
| --- | --- | --- |
| `qci/in_process_vs_archive_boundary` | 16, 256, and 2,048 one-qubit gates | Direct typed validation; rkyv archive encode, validated zero-copy access, decode-plus-validation, and round-trip |
| `qsim/tableau_construction` | 16 through 4,096 qubits | Tableau and measurement-workspace allocation/initialization |
| `qsim/empty_circuit_baseline` | 16 through 512 qubits | End-to-end validation, initialization, and result construction baseline |
| `qsim/clifford_execution` | 16 through 2,048 qubits | Width scaling of tableau initialization and Clifford gate execution |
| `qsim/clifford_depth` | 64 qubits; 1, 4, 16, or 64 repeated Clifford layers | Runtime growth with circuit depth at fixed width |
| `qsim/repeated_measurement` | 8, 64, or 256 Z measurements of one qubit | Stochastic then deterministic measurements and workspace reuse |
| `qsim/deterministic_measurement_width` | GHZ preparation and measurement at 16 through 1,024 qubits | Width scaling across stochastic and deterministic measurements |
| `qsim/shot_aggregation` | 256 shots at 4, 16, and 64 qubits | Multi-shot execution and aggregated classical outcomes |
| `qsim/shot_result_mode` | 16-qubit GHZ workload; 256 shots | Detailed per-shot results versus aggregated counts |
| `parallel/batch_execution` | 16- and 64-qubit Clifford circuits; 1, 8, or 32 independent jobs; 1, 2, or 4 workers | Sequential QSim batch execution versus bounded parallel dispatch, scheduling, execution, and ordered result collection |
| `qcuda/backend_initialization` | CUDA device 0 | CUDA context creation and NVRTC kernel compilation |
| `qcuda/statevector_end_to_end` | 8, 12, and 16 qubits; 2 or 8 layers; single-qubit, entangling, and controlled workloads | QCUDA end-to-end execution, workspace reuse, and transfer costs across circuit structures |
| `qcuda/cpu_reference_statevector` | Same workload matrix as QCUDA | QSim CPU reference runtime for correctness and performance comparison |

These are workload-specific measurements, not universal performance claims.
The constructor benchmark includes allocation and destruction. The empty-circuit
benchmark includes QCI validation and result construction; it is an end-to-end
baseline, not a direct measurement of an internal function. The Clifford
workload does not characterize non-Clifford simulation, and the GHZ workload
has a particularly small number of distinct measurement outcomes. The parallel
suite measures independent batch jobs, not parallel gate execution inside a
single circuit. It does not currently measure peak memory usage.

## CI

Pushes and pull requests run formatting, linting, tests, and compilation of the
public CPU benchmark harnesses. The isolated QCUDA package receives formatting
and CUDA-feature benchmark-harness compilation checks without requiring a GPU.
GPU execution and timing remain local/manual because standard shared CI runners
do not provide CUDA devices and are not a stable basis for performance
comparisons.

Use the **Run benchmarks** workflow when a timing sample is needed:
- `cache-comparison` runs the focused measurement-cache comparison.
- `qci` runs the QCI archive-boundary suite.
- `qsim` runs the QSim suite.
- `parallel` runs the sequential-versus-parallel batch suite.
- `all` runs the QSim, QCI, and parallel suites.

Record the QSim, Parallel, and benchmark repository revisions, Rust toolchain,
runner information, and workflow URL when publishing or comparing results.

## Result interpretation

- Treat Criterion estimates and confidence intervals as measurements, not
  guarantees.
- Keep workload definitions and seeds fixed when comparing QSim or Parallel
  revisions.
- Use repeated runs to identify noise and regressions.
- Parallel execution has dispatch and scheduling overhead; small jobs or
  batches may not amortize it.
- Memory usage is not currently measured by these Criterion suites; add a
  separate memory profiler track rather than inferring memory from elapsed time.
