// Ported from packages/core/src/base/version.ts.
#![allow(dead_code)]
pub const VERSIONS: [&str; 42] = [
    "v3.3.0","v3.4.0","v3.5.0","v3.6.0","v3.7.0","v3.8.0","v4.0.0","v4.1.0","v4.2.0","v4.3.0",
    "v4.4.0","v4.5.0","v4.6.0","v4.6.1","v4.7.0","v4.8.0","v5.0.0","v5.1.0","v5.2.0","v5.3.0",
    "v5.4.0","v5.5.0","v5.6.0","v5.7.0","v5.8.0","v6.0.0","v6.1.0","v6.2.0","v6.3.0","v6.4.0",
    "v6.5.0","v6.6.0","v6.7.0","v7.0.0","v7.1.0","v7.2.0","v7.3.0",
    // kept placeholders for versions shipped after the cloned repo snapshot
    "v7.3.1","v7.3.2","v7.3.3","v7.3.4","v7.3.5",
];
pub const CURRENT_VERSION: &str = "v7.3.0";
pub fn version_lt(a: &str, b: &str) -> bool { version_compare(a, b) < 0 }
pub fn version_compare(a: &str, b: &str) -> i32 {
    let ia = VERSIONS.iter().position(|v| *v == a).unwrap_or(usize::MAX) as i32;
    let ib = VERSIONS.iter().position(|v| *v == b).unwrap_or(usize::MAX) as i32;
    ia - ib
}
#[derive(Clone, Debug)]
pub enum VersionInfo { OfficialSince(&'static str), OfficialUntil(&'static str), Unspecified }
