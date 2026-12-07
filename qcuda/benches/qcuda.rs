use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use quosep_qci::{Circuit, Control, Gate, GateOperation, Operation, Parameter};
use quosep_qcuda::{CudaBackend, CudaDeviceInfo};
use quosep_qsim::{
    run_statevector, ExecutionBackend, ExecutionMode, ExecutionOutput, ExecutionRequest,
};
use std::time::Duration;

const DEVICE_ORDINAL: usize = 0;
const REQUEST: ExecutionRequest = ExecutionRequest::new(ExecutionMode::StateVector, 0);
const QUBIT_COUNTS: [u32; 3] = [8, 12, 16];
const LAYER_COUNTS: [usize; 2] = [2, 8];
const MAX_STATE_ERROR: f64 = 1.0e-9;

#[derive(Clone, Copy)]
enum WorkloadKind {
    SingleQubit,
    Entangling,
    Controlled,
}

impl WorkloadKind {
    const ALL: [Self; 3] = [Self::SingleQubit, Self::Entangling, Self::Controlled];

    fn name(self) -> &'static str {
        match self {
            Self::SingleQubit => "single_qubit",
            Self::Entangling => "entangling",
            Self::Controlled => "controlled",
        }
    }
}

fn build_circuit(num_qubits: u32, layers: usize, kind: WorkloadKind) -> Circuit {
    let mut circuit = Circuit::new(num_qubits);

    for layer in 0..layers {
        for qubit in 0..num_qubits {
            circuit
                .operations
                .push(Operation::Gate(GateOperation::new(Gate::H, vec![qubit])));
        }

        match kind {
            WorkloadKind::SingleQubit => {
                for qubit in 0..num_qubits {
                    let angle = (layer as f64 + qubit as f64) * 0.037;
                    circuit.operations.push(Operation::Gate(GateOperation {
                        gate: Gate::Ry,
                        targets: vec![qubit],
                        params: vec![Parameter::angle_radians(angle)],
                        parameter_values: Vec::new(),
                        controls: Vec::new(),
                        op_id: None,
                    }));
                }
            }
            WorkloadKind::Entangling => {
                for qubit in (0..num_qubits.saturating_sub(1)).step_by(2) {
                    circuit.operations.push(Operation::Gate(GateOperation::new(
                        Gate::Cz,
                        vec![qubit, qubit + 1],
                    )));
                }
                for qubit in 0..num_qubits {
                    let angle = (layer as f64 + qubit as f64) * 0.021;
                    circuit.operations.push(Operation::Gate(GateOperation {
                        gate: Gate::Rz,
                        targets: vec![qubit],
                        params: vec![Parameter::angle_radians(angle)],
                        parameter_values: Vec::new(),
                        controls: Vec::new(),
                        op_id: None,
                    }));
                }
            }
            WorkloadKind::Controlled => {
                for target in 1..num_qubits {
                    let mut gate = GateOperation::new(Gate::X, vec![target]);
                    gate.controls.push(Control {
                        qubit: target - 1,
                        value: (layer + target as usize).is_multiple_of(2),
                    });
                    circuit.operations.push(Operation::Gate(gate));
                }
            }
        }
    }

    circuit
}

fn gate_count(circuit: &Circuit) -> usize {
    circuit
        .operations
        .iter()
        .filter(|operation| matches!(operation, Operation::Gate(_)))
        .count()
}

fn execute_cuda(backend: &CudaBackend, circuit: &Circuit) -> Vec<num_complex::Complex64> {
    match backend.execute(black_box(circuit), REQUEST).unwrap() {
        ExecutionOutput::StateVector(state) => state,
        other => panic!("unexpected QCUDA output: {other:?}"),
    }
}

fn assert_matches_reference(backend: &CudaBackend, circuit: &Circuit) {
    let actual = execute_cuda(backend, circuit);
    let expected = run_statevector(circuit).unwrap();
    assert_eq!(actual.len(), expected.len());

    let mut max_error = 0.0_f64;
    for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        let error = (*actual - *expected).norm();
        assert!(
            error.is_finite(),
            "non-finite amplitude error at index {index}"
        );
        max_error = max_error.max(error);
    }

    assert!(
        max_error <= MAX_STATE_ERROR,
        "maximum amplitude error {max_error:e} exceeds {MAX_STATE_ERROR:e}"
    );
}

fn configure_group(group: &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>) {
    group.sample_size(10);
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(2));
}

fn bench_cuda_backend_initialization(c: &mut Criterion) {
    let device = CudaDeviceInfo::query(DEVICE_ORDINAL)
        .expect("QCUDA benchmark requires a CUDA-capable NVIDIA device");
    eprintln!(
        "QCUDA device {}: {} (compute capability {}.{})",
        device.ordinal, device.name, device.compute_capability.0, device.compute_capability.1
    );

    let mut group = c.benchmark_group("qcuda/backend_initialization");
    configure_group(&mut group);
    group.bench_function("context_and_nvrtc_kernel", |b| {
        b.iter(|| black_box(CudaBackend::new(DEVICE_ORDINAL).unwrap()));
    });
    group.finish();
}

fn bench_cuda_statevector_workloads(c: &mut Criterion) {
    let mut group = c.benchmark_group("qcuda/statevector_end_to_end");
    configure_group(&mut group);

    for num_qubits in QUBIT_COUNTS {
        let backend = CudaBackend::new(DEVICE_ORDINAL)
            .expect("QCUDA benchmark requires a compatible CUDA driver and NVRTC runtime");

        for layers in LAYER_COUNTS {
            for kind in WorkloadKind::ALL {
                let circuit = build_circuit(num_qubits, layers, kind);
                let gates = gate_count(&circuit);

                // Validate before timing. This also initializes and warms the
                // reusable backend workspace for this workload.
                assert_matches_reference(&backend, &circuit);

                let id = format!("{num_qubits}q/{layers}layers/{}", kind.name());
                group.throughput(Throughput::Elements(gates as u64));
                group.bench_with_input(BenchmarkId::new("cuda", id), &circuit, |b, circuit| {
                    b.iter(|| black_box(execute_cuda(&backend, circuit)));
                });
            }
        }
    }

    group.finish();
}

fn bench_cpu_statevector_workloads(c: &mut Criterion) {
    let mut group = c.benchmark_group("qcuda/cpu_reference_statevector");
    configure_group(&mut group);

    for num_qubits in QUBIT_COUNTS {
        for layers in LAYER_COUNTS {
            for kind in WorkloadKind::ALL {
                let circuit = build_circuit(num_qubits, layers, kind);
                let gates = gate_count(&circuit);
                let id = format!("{num_qubits}q/{layers}layers/{}", kind.name());

                group.throughput(Throughput::Elements(gates as u64));
                group.bench_with_input(BenchmarkId::new("qsim_cpu", id), &circuit, |b, circuit| {
                    b.iter(|| black_box(run_statevector(black_box(circuit)).unwrap()));
                });
            }
        }
    }

    group.finish();
}

criterion_group!(
    qcuda_benches,
    bench_cuda_backend_initialization,
    bench_cuda_statevector_workloads,
    bench_cpu_statevector_workloads
);
criterion_main!(qcuda_benches);
