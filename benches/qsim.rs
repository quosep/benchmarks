use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use quosep_qci::{Circuit, Control, Gate, GateOperation, Operation};
use quosep_qsim::StabilizerSimulator;

const SEED: u64 = 0x5153_494D_4245_4E43;

fn gate(gate: Gate, targets: Vec<u32>) -> Operation {
    Operation::Gate(GateOperation::new(gate, targets))
}

fn controlled_x(control: u32, target: u32) -> Operation {
    let mut operation = GateOperation::new(Gate::X, vec![target]);
    operation.controls.push(Control {
        qubit: control,
        value: true,
    });
    Operation::Gate(operation)
}

fn clifford_circuit_with_layers(num_qubits: u32, layers: u32) -> Circuit {
    let mut circuit = Circuit::new(num_qubits);
    for _ in 0..layers {
        for qubit in 0..num_qubits {
            circuit.operations.push(gate(Gate::H, vec![qubit]));
            circuit.operations.push(gate(Gate::S, vec![qubit]));
        }
        for qubit in 0..num_qubits.saturating_sub(1) {
            circuit
                .operations
                .push(gate(Gate::Cz, vec![qubit, qubit + 1]));
        }
    }
    circuit
}

fn clifford_circuit(num_qubits: u32) -> Circuit {
    clifford_circuit_with_layers(num_qubits, 1)
}

fn repeated_measurement_circuit(measurements: u32) -> Circuit {
    let mut circuit = Circuit::new(1);
    circuit.num_clbits = measurements;
    circuit.operations.push(gate(Gate::H, vec![0]));
    for target in 0..measurements {
        circuit.operations.push(Operation::Measure {
            qubit: 0,
            target,
            op_id: None,
        });
    }
    circuit
}

fn ghz_measurement_circuit(num_qubits: u32) -> Circuit {
    let mut circuit = Circuit::new(num_qubits);
    circuit.num_clbits = num_qubits;
    if num_qubits > 0 {
        circuit.operations.push(gate(Gate::H, vec![0]));
        for target in 1..num_qubits {
            circuit.operations.push(controlled_x(target - 1, target));
        }
        for qubit in 0..num_qubits {
            circuit.operations.push(Operation::Measure {
                qubit,
                target: qubit,
                op_id: None,
            });
        }
    }
    circuit
}

fn bench_tableau_construction(c: &mut Criterion) {
    let mut group = c.benchmark_group("qsim/tableau_construction");
    for num_qubits in [16_u32, 64, 256, 512, 1024, 2048, 4096] {
        group.throughput(Throughput::Elements(num_qubits as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(num_qubits),
            &num_qubits,
            |b, &num_qubits| {
                b.iter(|| {
                    black_box(
                        StabilizerSimulator::new(black_box(num_qubits), black_box(SEED)).unwrap(),
                    )
                });
            },
        );
    }
    group.finish();
}

fn bench_empty_circuit_baseline(c: &mut Criterion) {
    let mut group = c.benchmark_group("qsim/empty_circuit_baseline");
    for num_qubits in [16_u32, 64, 256, 512] {
        let circuit = Circuit::new(num_qubits);
        group.bench_with_input(
            BenchmarkId::from_parameter(num_qubits),
            &circuit,
            |b, circuit| {
                b.iter(|| {
                    black_box(
                        StabilizerSimulator::run(black_box(circuit), black_box(SEED)).unwrap(),
                    )
                });
            },
        );
    }
    group.finish();
}

fn bench_clifford_execution(c: &mut Criterion) {
    let mut group = c.benchmark_group("qsim/clifford_execution");
    for num_qubits in [16_u32, 64, 256, 512, 1024, 2048] {
        let circuit = clifford_circuit(num_qubits);
        group.throughput(Throughput::Elements(circuit.operations.len() as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(num_qubits),
            &circuit,
            |b, circuit| {
                b.iter(|| {
                    black_box(
                        StabilizerSimulator::run(black_box(circuit), black_box(SEED)).unwrap(),
                    )
                });
            },
        );
    }
    group.finish();
}

fn bench_clifford_depth(c: &mut Criterion) {
    let num_qubits = 64_u32;
    let mut group = c.benchmark_group("qsim/clifford_depth");
    for layers in [1_u32, 4, 16, 64] {
        let circuit = clifford_circuit_with_layers(num_qubits, layers);
        group.throughput(Throughput::Elements(circuit.operations.len() as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(layers),
            &circuit,
            |b, circuit| {
                b.iter(|| {
                    black_box(
                        StabilizerSimulator::run(black_box(circuit), black_box(SEED)).unwrap(),
                    )
                });
            },
        );
    }
    group.finish();
}

fn bench_deterministic_measurement(c: &mut Criterion) {
    let mut group = c.benchmark_group("qsim/repeated_measurement");
    for measurements in [8_u32, 64, 256] {
        let circuit = repeated_measurement_circuit(measurements);
        group.throughput(Throughput::Elements(measurements as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(measurements),
            &circuit,
            |b, circuit| {
                b.iter(|| {
                    black_box(
                        StabilizerSimulator::run(black_box(circuit), black_box(SEED)).unwrap(),
                    )
                });
            },
        );
    }
    group.finish();
}

fn bench_deterministic_measurement_width(c: &mut Criterion) {
    let mut group = c.benchmark_group("qsim/deterministic_measurement_width");
    for num_qubits in [16_u32, 64, 256, 512, 1024] {
        let circuit = ghz_measurement_circuit(num_qubits);
        group.throughput(Throughput::Elements(num_qubits as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(num_qubits),
            &circuit,
            |b, circuit| {
                b.iter(|| {
                    black_box(
                        StabilizerSimulator::run(black_box(circuit), black_box(SEED)).unwrap(),
                    )
                });
            },
        );
    }
    group.finish();
}

fn bench_shot_aggregation(c: &mut Criterion) {
    let mut group = c.benchmark_group("qsim/shot_aggregation");
    for num_qubits in [4_u32, 16, 64] {
        let circuit = ghz_measurement_circuit(num_qubits);
        let shots = 256_usize;
        group.throughput(Throughput::Elements((shots * num_qubits as usize) as u64));
        group.bench_with_input(
            BenchmarkId::new("counts", num_qubits),
            &circuit,
            |b, circuit| {
                b.iter(|| {
                    black_box(
                        StabilizerSimulator::run_shots_counts(
                            black_box(circuit),
                            black_box(shots),
                            black_box(SEED),
                        )
                        .unwrap(),
                    )
                });
            },
        );
    }
    group.finish();
}

fn bench_detailed_vs_aggregated(c: &mut Criterion) {
    let circuit = ghz_measurement_circuit(16);
    let shots = 256_usize;
    let mut group = c.benchmark_group("qsim/shot_result_mode");
    group.throughput(Throughput::Elements(shots as u64));
    group.bench_function("detailed", |b| {
        b.iter(|| {
            black_box(
                StabilizerSimulator::run_shots(
                    black_box(&circuit),
                    black_box(shots),
                    black_box(SEED),
                )
                .unwrap(),
            )
        });
    });
    group.bench_function("aggregated_counts", |b| {
        b.iter(|| {
            black_box(
                StabilizerSimulator::run_shots_counts(
                    black_box(&circuit),
                    black_box(shots),
                    black_box(SEED),
                )
                .unwrap(),
            )
        });
    });
    group.finish();
}

criterion_group!(
    qsim_benches,
    bench_tableau_construction,
    bench_empty_circuit_baseline,
    bench_clifford_execution,
    bench_clifford_depth,
    bench_deterministic_measurement,
    bench_deterministic_measurement_width,
    bench_shot_aggregation,
    bench_detailed_vs_aggregated
);
criterion_main!(qsim_benches);
