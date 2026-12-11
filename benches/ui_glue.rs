use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;
use delax::slint_ui::frames::{
    EditorSnapshot, FrameReads, JumpSnapshot, SpectrumRaw, UiFrame, WaveSnapshot,
};
use delax::slint_ui::param_bus::{param_store, read_param, with_param_store};
use delax::slint_ui::transport::FRAME_STORE;
use std::collections::HashMap;

fn seed_params(n: usize) -> Vec<String> {
    let ids: Vec<String> = (0..n).map(|i| format!("param_{i}")).collect();
    let mut store = param_store().write().unwrap();
    store.clear();
    for (i, id) in ids.iter().enumerate() {
        store.insert(
            id.clone(),
            (i as f32 / n as f32, slint::SharedString::from("1.0")),
        );
    }
    ids
}

fn bench_param_lookup(c: &mut Criterion) {
    let ids = seed_params(200);

    let mut group = c.benchmark_group("param_lookup");
    group.bench_function("per_key_read_lock", |b| {
        b.iter(|| {
            let mut sum = 0.0f32;
            for id in &ids {
                if let Some((v, _)) = read_param(id) {
                    sum += v;
                }
            }
            black_box(sum)
        })
    });
    group.bench_function("single_snapshot", |b| {
        b.iter(|| {
            let sum = with_param_store(|store| {
                let mut sum = 0.0f32;
                for id in &ids {
                    if let Some((v, _)) = store.get(id) {
                        sum += *v;
                    }
                }
                sum
            });
            black_box(sum)
        })
    });
    group.finish();
}

fn bench_id_lookup(c: &mut Criterion) {
    let ids: Vec<String> = (0..200).map(|i| format!("param_{i}")).collect();
    let map: HashMap<String, usize> = ids.iter().cloned().enumerate().map(|(i, k)| (k, i)).collect();
    let target = ids[150].clone();

    let mut group = c.benchmark_group("id_lookup");
    group.bench_function("iter_find", |b| {
        b.iter(|| {
            black_box(
                map.iter()
                    .find(|(k, _)| *k == &target)
                    .map(|(_, v)| *v),
            )
        })
    });
    group.bench_function("get", |b| b.iter(|| black_box(map.get(&target).copied())));
    group.finish();
}

fn bench_frame_read(c: &mut Criterion) {
    // Register frame outputs in the global store (returns the input side; keep it alive).
    let _meters = FRAME_STORE.channel(UiFrame::default());
    let _wave = FRAME_STORE.channel(WaveSnapshot::default());
    let _spectrum = FRAME_STORE.channel(SpectrumRaw::default());
    let _editor = FRAME_STORE.channel(EditorSnapshot::default());
    let _jumps = FRAME_STORE.channel(JumpSnapshot::default());

    c.bench_function("frame_reads_read_clone", |b| b.iter(|| black_box(FrameReads::read())));
}

criterion_group!(benches, bench_param_lookup, bench_id_lookup, bench_frame_read);
criterion_main!(benches);
