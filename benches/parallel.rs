use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use quosep_parallel::{ExecutionJob, JobId, JobOutcome, ParallelExecutor};
use quosep_qci::{Circuit, Gate, GateOperation, Operation};
use quosep_qsim::{
    ExecutionBackend, ExecutionMode, ExecutionOutput, ExecutionRequest, StabilizerBackend,
};

const SEED: u64 = 0x5158_5041_5241_4C4C;
const WORKER_COUNTS: [usize; 3] = [1, 2, 4];
const QUBIT_COUNTS: [u32; 2] = [16, 64];
const JOB_COUNTS: [usize; 3] = [1, 8, 32];

fn workload_circuit(num_qubits: u32) -> Circuit {
    let mut circuit = Circuit::new(num_qubits);

    // A fixed four-layer Clifford workload keeps each job independent while
    // making the per-job simulation cost large enough to study batch scaling.
    for _ in 0..4 {
        for qubit in 0..num_qubits {
            circuit
                .operations
                .push(Operation::Gate(GateOperation::new(Gate::H, vec![qubit])));
        }
        for qubit in 0..num_qubits.saturating_sub(1) {
            circuit.operations.push(Operation::Gate(GateOperation::new(
                Gate::Cz,
                vec![qubit, qubit + 1],
            )));
        }
    }

    circuit
}

fn workload_jobs<'a>(circuit: &'a Circuit, job_count: usize) -> Vec<ExecutionJob<'a>> {
    (0..job_count)
        .map(|index| {
            ExecutionJob::new(
                JobId::new(index as u64),
                circuit,
                ExecutionRequest::new(ExecutionMode::Trajectory, SEED.wrapping_add(index as u64)),
            )
        })
        .collect()
}

fn run_sequential(backend: &StabilizerBackend, jobs: &[ExecutionJob<'_>]) -> Vec<ExecutionOutput> {
    jobs.iter()
        .map(|job| backend.execute(job.circuit, job.request).unwrap())
        .collect()
}

fn assert_parallel_matches_sequential(
    expected: &[ExecutionOutput],
    actual: &[quosep_parallel::JobResult<
        ExecutionOutput,
        quosep_qsim::SimulationError,
    >],
    jobs: &[ExecutionJob<'_>],
) {
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual.len(), jobs.len());

    for ((result, expected), job) in actual.iter().zip(expected).zip(jobs) {
        assert_eq!(result.id, job.id);
        match &result.outcome {
            JobOutcome::Completed(Ok(output)) => assert_eq!(output, expected),
            other => panic!(
                "job {} did not complete successfully: {other:?}",
                job.id.get()
            ),
        }
    }
}

fn bench_parallel_batch_execution(c: &mut Criterion) {
    let backend = StabilizerBackend;
    let mut group = c.benchmark_group("parallel/batch_execution");

    for num_qubits in QUBIT_COUNTS {
        let circuit = workload_circuit(num_qubits);

        for job_count in JOB_COUNTS {
            let jobs = workload_jobs(&circuit, job_count);
            let expected = run_sequential(&backend, &jobs);
            group.throughput(Throughput::Elements(job_count as u64));

            group.bench_with_input(
                BenchmarkId::new("sequential", format!("{num_qubits}q/{job_count}_jobs")),
                &jobs,
                |b, jobs| {
                    b.iter(|| black_box(run_sequential(&backend, black_box(jobs))));
                },
            );

            for worker_count in WORKER_COUNTS {
                let executor = ParallelExecutor::new(worker_count).unwrap();
                let checked = executor.execute_qsim(&jobs, &backend, None).unwrap();
                assert_parallel_matches_sequential(&expected, &checked, &jobs);

                group.bench_with_input(
                    BenchmarkId::new(
                        format!("parallel/{worker_count}_workers"),
                        format!("{num_qubits}q/{job_count}_jobs"),
                    ),
                    &jobs,
                    |b, jobs| {
                        b.iter(|| {
                            black_box(
                                executor
                                    .execute_qsim(black_box(jobs), &backend, None)
                                    .unwrap(),
                            );
                        });
                    },
                );
            }
        }
    }

    group.finish();
}

criterion_group!(parallel_benches, bench_parallel_batch_execution);
criterion_main!(parallel_benches);
