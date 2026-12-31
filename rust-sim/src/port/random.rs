// Ported from packages/core/src/base/random.ts (minstd LCG).
const A: u64 = 48271;
const M: u64 = 2147483647; // 2^31 - 1
pub fn random_seed() -> u64 { (rand::random::<u64>() % M).max(1) }
pub fn next_random(x: u64) -> u64 { (A * x) % M }
