use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use quosep_qci::{Circuit, Gate, GateOperation, Operation, Parameter};
use quosep_qcuda::CudaBackend;
use quosep_qsim::{
    run_statevector, ExecutionBackend, ExecutionMode, ExecutionOutput, ExecutionRequest,
};
use std::time::Duration;

const DEVICE_ORDINAL: usize = 0;
const REQUEST: ExecutionRequest = ExecutionRequest::new(ExecutionMode::StateVector, 0);

fn statevector_circuit(num_qubits: u32) -> Circuit {
    let mut circuit = Circuit::new(num_qubits);
    for qubit in 0..num_qubits {
        circuit
            .operations
            .push(Operation::Gate(GateOperation::new(Gate::H, vec![qubit])));
        circuit.operations.push(Operation::Gate(GateOperation {
            gate: Gate::Rz,
            targets: vec![qubit],
            params: vec![Parameter::angle_radians(0.013 * f64::from(qubit + 1))],
            controls: Vec::new(),
            op_id: None,
        }));
    }
    for qubit in 0..num_qubits.saturating_sub(1) {
        circuit.operations.push(Operation::Gate(GateOperation::new(
            Gate::Cz,
            vec![qubit, qubit + 1],
        )));
    }
    circuit
}

fn assert_matches_reference(backend: &CudaBackend, circuit: &Circuit) {
    let actual = match backend.execute(circuit, REQUEST).unwrap() {
        ExecutionOutput::StateVector(state) => state,
        other => panic!("unexpected QCUDA output: {other:?}"),
    };
    let expected = run_statevector(circuit).unwrap();
    assert_eq!(actual.len(), expected.len());
    for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        assert!(
            (*actual - *expected).norm() < 1.0e-9,
            "amplitude {index} differs: {actual:?} != {expected:?}"
        );
    }
}

fn bench_cuda_backend_initialization(c: &mut Criterion) {
    let mut group = c.benchmark_group("qcuda/backend_initialization");
    group.sample_size(10);
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));
    group.bench_function("device_0_context_and_nvrtc_kernel", |b| {
        b.iter(|| black_box(CudaBackend::new(DEVICE_ORDINAL).unwrap()));
    });
    group.finish();
}

fn bench_cuda_statevector_end_to_end(c: &mut Criterion) {
    let backend = CudaBackend::new(DEVICE_ORDINAL)
        .expect("QCUDA benchmark requires a CUDA-capable NVIDIA device and NVRTC");
    let mut group = c.benchmark_group("qcuda/statevector_end_to_end");
    group.sample_size(10);
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));

    for num_qubits in [10_u32, 14, 18, 20] {
        let circuit = statevector_circuit(num_qubits);
        assert_matches_reference(&backend, &circuit);
        group.throughput(Throughput::Elements(circuit.operations.len() as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(num_qubits),
            &circuit,
            |b, circuit| {
                b.iter(|| {
                    black_box(
                        backend
                            .execute(black_box(circuit), black_box(REQUEST))
                            .unwrap(),
                    )
                });
            },
        );
    }
    group.finish();
}

fn bench_cpu_statevector_reference(c: &mut Criterion) {
    let mut group = c.benchmark_group("qcuda/cpu_reference_statevector");
    group.sample_size(10);
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));

    for num_qubits in [10_u32, 14, 18, 20] {
        let circuit = statevector_circuit(num_qubits);
        group.throughput(Throughput::Elements(circuit.operations.len() as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(num_qubits),
            &circuit,
            |b, circuit| {
                b.iter(|| black_box(run_statevector(black_box(circuit)).unwrap()));
            },
        );
    }
    group.finish();
}

criterion_group!(
    qcuda_benches,
    bench_cuda_backend_initialization,
    bench_cuda_statevector_end_to_end,
    bench_cpu_statevector_reference
);
criterion_main!(qcuda_benches);
