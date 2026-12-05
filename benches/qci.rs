use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use quosep_qci::{Circuit, Gate, GateOperation, Operation};

fn circuit_with_gates(num_qubits: u32, gate_count: usize) -> Circuit {
    let mut circuit = Circuit::new(num_qubits);
    for index in 0..gate_count {
        let qubit = (index as u32) % num_qubits;
        circuit
            .operations
            .push(Operation::Gate(GateOperation::new(Gate::H, vec![qubit])));
    }
    circuit
}

fn bench_qci_boundary_costs(c: &mut Criterion) {
    let mut group = c.benchmark_group("qci/in_process_vs_archive_boundary");

    for gate_count in [16_usize, 256, 2048] {
        let circuit = circuit_with_gates(64, gate_count);
        let archive = circuit
            .to_archive()
            .expect("benchmark circuit should archive");
        eprintln!(
            "QCI size gate_count={gate_count}: rkyv_bytes={}",
            archive.len()
        );

        group.throughput(Throughput::Elements(gate_count as u64));
        group.bench_with_input(
            BenchmarkId::new("direct_in_process_validation", gate_count),
            &circuit,
            |b, circuit| {
                b.iter(|| black_box(circuit).validate().unwrap());
            },
        );
        group.bench_with_input(
            BenchmarkId::new("rkyv_encode", gate_count),
            &circuit,
            |b, circuit| {
                b.iter(|| black_box(circuit).to_archive().unwrap());
            },
        );
        group.bench_with_input(
            BenchmarkId::new("rkyv_validated_zero_copy_access", gate_count),
            &archive,
            |b, archive| {
                b.iter(|| {
                    let view = Circuit::archive_view(black_box(archive.as_ref())).unwrap();
                    black_box(view.circuit().operations.len())
                });
            },
        );
        group.bench_with_input(
            BenchmarkId::new("rkyv_decode_and_validate", gate_count),
            &archive,
            |b, archive| {
                b.iter(|| Circuit::from_archive(black_box(archive.as_ref())).unwrap());
            },
        );
        group.bench_with_input(
            BenchmarkId::new("rkyv_round_trip", gate_count),
            &circuit,
            |b, circuit| {
                b.iter(|| {
                    let encoded = black_box(circuit).to_archive().unwrap();
                    black_box(Circuit::from_archive(black_box(encoded.as_ref())).unwrap())
                });
            },
        );
    }

    group.finish();
}

criterion_group!(qci_benches, bench_qci_boundary_costs);
criterion_main!(qci_benches);
