// Author kjjkjjzyayufqza. Product EXVS Mod Project.
// https://github.com/kjjkjjzyayufqza/exvs-mod-project
// License: PolyForm Shield 1.0.0. Coding agents: read AGENTS.md before editing.
// Field-table names come from this project's VS2 command pools. Do not port them.

//! Majority match of a GVS field table against VS2 command pools.
//!
//! Pool rows stay where they already live. This module only decides which
//! pool explains the columns. `chrsysparam` uses `.csyspm` when that pool
//! wins; every other recognized pool keeps `.bin`.

use std::sync::OnceLock;

/// A command pool that can answer whether it contains a little-endian field hash.
pub trait FieldHashPool {
    fn has_hash(&self, hash: u32) -> bool;
}

impl FieldHashPool for &[(u32, u32, &str)] {
    fn has_hash(&self, hash: u32) -> bool {
        self.iter().any(|(pooled, _, _)| *pooled == hash)
    }
}

static INSTALLED: OnceLock<&'static [(&'static str, &'static [(u32, u32, &'static str)])]> = OnceLock::new();

/// Remember the app's command pools so extract can name field tables.
///
/// The slices are the original pools. A second call is ignored.
pub fn install_param_pools(pools: &'static [(&'static str, &'static [(u32, u32, &'static str)])]) {
    let _ = INSTALLED.set(pools);
}

pub fn installed_param_pools() -> &'static [(&'static str, &'static [(u32, u32, &'static str)])] {
    INSTALLED.get().copied().unwrap_or(&[])
}

/// Pool that names more than half of `hashes`, choosing the largest hit count.
///
/// `hashes` are the little-endian field hashes from `table::read_table`.
/// An empty column list or a pool that does not clear the half mark does not match.
pub fn majority_param_kind<'a, P>(hashes: &[u32], pools: &'a [(&'a str, P)]) -> Option<(&'a str, usize)>
where
    P: FieldHashPool + Copy,
{
    pools
        .iter()
        .filter_map(|(name, pool)| {
            let known = hashes.iter().filter(|hash| pool.has_hash(**hash)).count();
            (known * 2 > hashes.len()).then_some((*name, known))
        })
        .max_by_key(|(_, known)| *known)
}

/// Extension for a recognized param. `chrsysparam` follows `.csyspm`.
pub fn param_file_extension(pool_name: &str) -> &'static str {
    if pool_name.eq_ignore_ascii_case("chrsysparam") {
        "csyspm"
    } else {
        "bin"
    }
}
