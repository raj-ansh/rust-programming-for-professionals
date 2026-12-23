//! Benchmarks for parsing and splitting money.

use std::hint::black_box;

use acme_money::{Currency, Money};
use criterion::{Criterion, criterion_group, criterion_main};

fn bench_parse(c: &mut Criterion) {
    c.bench_function("parse 12345.67 USD", |b| {
        b.iter(|| Money::parse(black_box("12345.67"), Currency::Usd))
    });
}

fn bench_allocate(c: &mut Criterion) {
    let amount = Money::from_minor(1_000_000, Currency::Inr);
    c.bench_function("allocate into 7", |b| {
        b.iter(|| black_box(amount).allocate(black_box(7)))
    });
}

criterion_group!(benches, bench_parse, bench_allocate);
criterion_main!(benches);
