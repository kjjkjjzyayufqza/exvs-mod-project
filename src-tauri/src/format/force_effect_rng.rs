//! Original Force model-runtime RNG operations for EXVS Mod Project adapters.
//!
//! The caller owns model lifetime and the shared seed counter. These functions
//! do not reset scheduler/particle counters or choose initialization ordering.

/// Expand the selected seed using the four native wrapping recurrence steps.
pub fn seed_force_effect_rng(seed: u32) -> [u32; 4] {
    let mut words = [0; 4];
    let mut previous = seed;
    for (index, word) in words.iter_mut().enumerate() {
        previous = 427_229_986u32
            .wrapping_mul(previous ^ (previous >> 30))
            .wrapping_add(index as u32);
        *word = previous;
    }
    words
}

/// Reset only the model-owned RNG. Source mode0 increments the shared seed
/// counter before use; mode1 uses the authored seed and leaves that counter.
/// Unknown modes reject before any caller-owned state changes.
pub fn reset_force_effect_rng(
    source_mode: u32,
    authored_seed: u32,
    shared_seed_counter: &mut u32,
) -> Result<[u32; 4], String> {
    let seed = match source_mode {
        0 => shared_seed_counter.wrapping_add(1),
        1 => authored_seed,
        _ => return Err("Force model RNG seed mode must be0 or1".into()),
    };
    let words = seed_force_effect_rng(seed);
    if source_mode == 0 {
        *shared_seed_counter = seed;
    }
    Ok(words)
}

/// Consume one native xorshift word, including for zero-amplitude properties.
/// All four raw words are retained; an all-zero state is not repaired/reseeded.
pub fn advance_force_effect_rng(state: &mut [u32; 4]) -> u32 {
    let shifted = state[0] ^ state[0].wrapping_shl(11);
    let next = state[3] ^ (state[3] >> 19) ^ shifted ^ (shifted >> 8);
    *state = [state[1], state[2], state[3], next];
    next
}
