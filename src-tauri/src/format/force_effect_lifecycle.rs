//! Native Force root-fade and stop-state operations for EXVS Mod Project.
//!
//! Sources: stop method 0x81336338..0x813363C6 and fade leaf
//! 0x813363C6..0x813364C6, original Force image SHA-256
//! a6bd4d8e94956c46838b99cd4fc22eecd1caeef0d6446bab382f5f312f723337.
//! This is a source-state evaluator. It neither assigns an OB deletion mode nor
//! assumes how often the owning method runs in wall-clock time.

use serde::{Deserialize, Serialize};

pub const FORCE_ROOT_FADE_NATIVE_ENTRY: u32 = 0x8133_63C6;
pub const FORCE_ROOT_STOP_NATIVE_ENTRY: u32 = 0x8133_6338;
const KILL_REQUEST: u32 = 2;
const REMAINING_GATE: u32 = 8;
const WATCHDOG_LIMIT: u32 = 3600;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceRootFadeSettings {
    /// Signed word at root +248. Native values 0/1 share one path, 2/3 request
    /// immediate removal, and every other signed value leaves state untouched.
    pub disappearance_mode: i32,
    pub fade_enabled: bool,
    /// Already converted by the ordered root-parameter consumer 81335514.
    pub fade_duration: i32,
    pub fade_alpha: bool,
    pub fade_scale: [bool; 3],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceRootFadeState {
    /// Root +100, including native removal-request bit 2 and remaining gate 8.
    pub flags: u32,
    /// Root +264; increments by one per invocation of the selected fade path.
    pub fade_counter: u32,
    /// Root +268/+272/+276. Raw bits preserve untouched values and nonfinite
    /// IEEE results instead of serializing NaN as an unexplained JSON null.
    pub scale_factor_bits: [u32; 3],
    /// Root +284.
    pub alpha_factor_bits: u32,
    /// Root +368, used as a fade-duration cap when nonzero.
    pub remaining: u32,
    /// Root +372; the fade-disabled branch increments this once per invocation.
    pub watchdog_counter: u32,
}

impl Default for ForceRootFadeState {
    fn default() -> Self {
        Self {
            flags: 0,
            fade_counter: 0,
            scale_factor_bits: [1.0_f32.to_bits(); 3],
            alpha_factor_bits: 1.0_f32.to_bits(),
            remaining: 0,
            watchdog_counter: 0,
        }
    }
}

impl ForceRootFadeState {
    pub fn scale_factors(&self) -> [f32; 3] {
        self.scale_factor_bits.map(f32::from_bits)
    }

    pub fn alpha_factor(&self) -> f32 {
        f32::from_bits(self.alpha_factor_bits)
    }

    pub fn removal_requested(&self) -> bool {
        self.flags & KILL_REQUEST != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceRootFadeBranch {
    IgnoredDisappearanceMode,
    ImmediateRemoval,
    FadeDisabled,
    Fade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceRootFadeNonfinite {
    Nan,
    PositiveInfinity,
    NegativeInfinity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceRootFadeStep {
    pub branch: ForceRootFadeBranch,
    /// The ARM entry applies UXTB to argument r1.
    pub engine_complete_low_byte: u8,
    pub effective_duration_bits: Option<u32>,
    pub ratio_bits: Option<u32>,
    pub nonfinite_ratio: Option<ForceRootFadeNonfinite>,
    pub wrote_alpha: bool,
    pub wrote_scale: [bool; 3],
    pub counter_wrapped: bool,
    pub removal_requested: bool,
}

/// Fields observed or written by the source stop-transition method. The
/// emission byte belongs to the engine instance referenced by root +16.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceRootStopState {
    /// Raw root +360; unknown values are retained, rather than normalized.
    pub stop_state: u32,
    /// Raw root +380: zero, global-registry sentinel -1, or a registry object.
    pub registration_handle: u32,
    /// Engine instance +116, written to exactly 1 by source helper 8133AEAE.
    pub emission_stop_byte: u8,
    pub fade: ForceRootFadeState,
}

/// Root TBB dispatch after the caller's culling and engine-completion query.
/// Independent completion/restart handling follows every branch, and is not
/// performed by either this selector or the stop-transition method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceRootStopDispatch {
    NormalCompletionOrRestart,
    FadeThenCompletion,
    CompletionOnly,
    RequestRemovalThenCompletion,
}

/// Decode the native 03 04 0A 04 0B byte table at 813366E0. Source states 1/3
/// select the fade leaf; state 2 deliberately bypasses it.
pub fn force_root_stop_dispatch(stop_state: u32) -> ForceRootStopDispatch {
    match stop_state {
        0 => ForceRootStopDispatch::NormalCompletionOrRestart,
        1 | 3 => ForceRootStopDispatch::FadeThenCompletion,
        4 => ForceRootStopDispatch::RequestRemovalThenCompletion,
        _ => ForceRootStopDispatch::CompletionOnly,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForceRootStopBranch {
    ReasonFour,
    ExistingState,
    InitialState,
}

/// Deferred resolution of the source unregister context. Native code loads
/// *(global_registry +4) through global 81628BA4 for the sentinel, or *(handle
/// +4) for a concrete registration object. This evaluator does not dereference
/// untrusted process addresses or assume an OB registration service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForceRootUnregisterSource {
    GlobalRegistry,
    RegistrationObject { handle: u32 },
}

/// External call order is part of the source contract. Each snapshot represents
/// memory at call entry, before that call's side effect. In particular, reason
/// 4 unregisters before writing stop_state=4 or clearing registration_handle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ForceRootStopEffect {
    StopEmission {
        #[serde(rename = "rootAtCall")]
        root_at_call: ForceRootStopState,
    },
    Unregister {
        source: ForceRootUnregisterSource,
        #[serde(rename = "rootAtCall")]
        root_at_call: ForceRootStopState,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForceRootStopTransition {
    pub branch: ForceRootStopBranch,
    pub previous_stop_state: u32,
    pub requested_reason: u32,
    pub reset_fade_state: bool,
    pub effects: Vec<ForceRootStopEffect>,
    pub dispatch: ForceRootStopDispatch,
}

/// Evaluate original method 81336338..813363C6. Reasons remain raw words: this
/// function does not invent player-facing reason names or reject unrecognized
/// values. The external unregister service is returned as an ordered request;
/// its internals and the later caller's culling/completion are separate.
pub fn transition_force_root_stop(
    state: &mut ForceRootStopState,
    reason: u32,
    remaining_argument: u32,
    disappearance_mode: i32,
) -> ForceRootStopTransition {
    let previous_stop_state = state.stop_state;
    let mut effects = Vec::with_capacity(2);
    let branch;
    let reset_fade_state;
    if reason == 4 {
        branch = ForceRootStopBranch::ReasonFour;
        reset_fade_state = false;
        effects.push(ForceRootStopEffect::StopEmission {
            root_at_call: state.clone(),
        });
        state.emission_stop_byte = 1;
        if state.registration_handle != 0 {
            let source = if state.registration_handle == u32::MAX {
                ForceRootUnregisterSource::GlobalRegistry
            } else {
                ForceRootUnregisterSource::RegistrationObject {
                    handle: state.registration_handle,
                }
            };
            effects.push(ForceRootStopEffect::Unregister {
                source,
                root_at_call: state.clone(),
            });
            state.registration_handle = 0;
        }
        state.stop_state = 4;
    } else if state.stop_state != 0 {
        branch = ForceRootStopBranch::ExistingState;
        reset_fade_state = false;
    } else {
        branch = ForceRootStopBranch::InitialState;
        reset_fade_state = true;
        state.stop_state = reason;
        state.fade.remaining = remaining_argument;
        state.fade.watchdog_counter = 0;
        state.fade.fade_counter = 0;
        state.fade.scale_factor_bits = [1.0_f32.to_bits(); 3];
        state.fade.alpha_factor_bits = 1.0_f32.to_bits();
        if disappearance_mode == 0 || reason == 2 {
            effects.push(ForceRootStopEffect::StopEmission {
                root_at_call: state.clone(),
            });
            state.emission_stop_byte = 1;
        }
    }
    ForceRootStopTransition {
        branch,
        previous_stop_state,
        requested_reason: reason,
        reset_fade_state,
        effects,
        dispatch: force_root_stop_dispatch(state.stop_state),
    }
}

/// Execute exactly one native leaf invocation in place. Native integer casts,
/// wrapping increments, ordering and conditional writes remain separate from
/// target timing or stop propagation.
///
/// Nonfinite arithmetic is retained. NaN payload/sign reflect host IEEE f32
/// arithmetic; their exact ARM payload needs an independent FPSCR-aware oracle.
pub fn step_force_root_fade(
    settings: &ForceRootFadeSettings,
    state: &mut ForceRootFadeState,
    engine_complete_raw: u32,
) -> ForceRootFadeStep {
    let engine_complete = engine_complete_raw as u8;
    let mut result = ForceRootFadeStep {
        branch: ForceRootFadeBranch::IgnoredDisappearanceMode,
        engine_complete_low_byte: engine_complete,
        effective_duration_bits: None,
        ratio_bits: None,
        nonfinite_ratio: None,
        wrote_alpha: false,
        wrote_scale: [false; 3],
        counter_wrapped: false,
        removal_requested: state.removal_requested(),
    };
    match settings.disappearance_mode {
        2 | 3 => {
            result.branch = ForceRootFadeBranch::ImmediateRemoval;
            state.flags |= KILL_REQUEST;
        }
        0 | 1 if !settings.fade_enabled => {
            result.branch = ForceRootFadeBranch::FadeDisabled;
            if state.remaining != 0 {
                state.remaining -= 1;
            }
            if engine_complete != 0 || (state.flags & REMAINING_GATE != 0 && state.remaining == 0) {
                state.flags |= KILL_REQUEST;
            }
            result.counter_wrapped = state.watchdog_counter == u32::MAX;
            state.watchdog_counter = state.watchdog_counter.wrapping_add(1);
            if state.watchdog_counter >= WATCHDOG_LIMIT {
                state.flags |= KILL_REQUEST;
            }
        }
        0 | 1 => {
            result.branch = ForceRootFadeBranch::Fade;
            let configured_duration = settings.fade_duration as f32;
            let duration = if state.remaining == 0 {
                configured_duration
            } else {
                let remaining = state.remaining as f32;
                if configured_duration < remaining {
                    configured_duration
                } else {
                    remaining
                }
            };
            // The native subtraction and division are separate f32 operations.
            // There is deliberately no epsilon, positive-duration substitution
            // or unit-interval clamp on this source computation.
            let numerator = duration - state.fade_counter as f32;
            let ratio = numerator / duration;
            let bits = ratio.to_bits();
            result.effective_duration_bits = Some(duration.to_bits());
            result.ratio_bits = Some(bits);
            result.nonfinite_ratio = if ratio.is_nan() {
                Some(ForceRootFadeNonfinite::Nan)
            } else if ratio == f32::INFINITY {
                Some(ForceRootFadeNonfinite::PositiveInfinity)
            } else if ratio == f32::NEG_INFINITY {
                Some(ForceRootFadeNonfinite::NegativeInfinity)
            } else {
                None
            };
            if settings.fade_alpha {
                state.alpha_factor_bits = bits;
                result.wrote_alpha = true;
            }
            for (axis, enabled) in settings.fade_scale.iter().enumerate() {
                if *enabled {
                    state.scale_factor_bits[axis] = bits;
                    result.wrote_scale[axis] = true;
                }
            }
            result.counter_wrapped = state.fade_counter == u32::MAX;
            state.fade_counter = state.fade_counter.wrapping_add(1);
            // The ARM VFP comparison is on the incremented integer converted
            // back to f32, after the factor stores above.
            if duration <= state.fade_counter as f32 {
                state.remaining = 0;
                state.flags |= KILL_REQUEST;
            }
        }
        _ => {}
    }
    result.removal_requested = state.removal_requested();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> ForceRootFadeSettings {
        ForceRootFadeSettings {
            disappearance_mode: 0,
            fade_enabled: true,
            fade_duration: 23,
            fade_alpha: true,
            fade_scale: [true; 3],
        }
    }

    #[test]
    fn duration23_writes_before_increment_and_finishes_before_zero() {
        let settings = settings();
        let mut state = ForceRootFadeState::default();
        let first = step_force_root_fade(&settings, &mut state, 1);
        assert_eq!(first.ratio_bits, Some(1.0_f32.to_bits()));
        assert!(!state.removal_requested());
        for _ in 1..22 {
            step_force_root_fade(&settings, &mut state, 0);
        }
        assert_eq!(state.fade_counter, 22);
        assert!(!state.removal_requested());
        step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(state.fade_counter, 23);
        assert!(state.removal_requested());
        assert_eq!(state.alpha_factor_bits, (1.0_f32 / 23.0).to_bits());
        // The leaf itself does not skip an already requested removal.
        step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(state.alpha_factor_bits, 0.0_f32.to_bits());
    }

    #[test]
    fn selected_channels_write_and_other_raw_bits_survive() {
        let settings = ForceRootFadeSettings {
            fade_duration: 8,
            fade_alpha: false,
            fade_scale: [false, true, false],
            ..settings()
        };
        let mut state = ForceRootFadeState {
            fade_counter: 4,
            scale_factor_bits: [0x8000_0000, 0x7FC0_1234, 2.0_f32.to_bits()],
            alpha_factor_bits: 5.0_f32.to_bits(),
            ..Default::default()
        };
        let step = step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(
            state.scale_factor_bits,
            [0x8000_0000, 0.5_f32.to_bits(), 2.0_f32.to_bits()]
        );
        assert_eq!(state.alpha_factor_bits, 5.0_f32.to_bits());
        assert_eq!(step.wrote_scale, [false, true, false]);
        assert!(!step.wrote_alpha);
    }

    #[test]
    fn remaining_caps_duration_without_decrementing_in_fade_branch() {
        let mut state = ForceRootFadeState {
            fade_counter: 2,
            remaining: 5,
            ..Default::default()
        };
        let step = step_force_root_fade(&settings(), &mut state, 0);
        assert_eq!(step.effective_duration_bits, Some(5.0_f32.to_bits()));
        assert_eq!(step.ratio_bits, Some((3.0_f32 / 5.0).to_bits()));
        assert_eq!(state.remaining, 5);
        assert_eq!(state.fade_counter, 3);
    }

    #[test]
    fn disabled_path_masks_predicate_and_observes_remaining_gate() {
        let settings = ForceRootFadeSettings {
            fade_enabled: false,
            ..settings()
        };
        let mut state = ForceRootFadeState {
            remaining: 2,
            fade_counter: 41,
            ..Default::default()
        };
        step_force_root_fade(&settings, &mut state, 256);
        assert_eq!(state.remaining, 1);
        assert!(!state.removal_requested());
        assert_eq!(state.fade_counter, 41);
        step_force_root_fade(&settings, &mut state, 257);
        assert!(state.removal_requested());
        let mut gated = ForceRootFadeState {
            flags: 8,
            remaining: 1,
            ..Default::default()
        };
        step_force_root_fade(&settings, &mut gated, 0);
        assert_eq!(gated.remaining, 0);
        assert_eq!(gated.flags, 10);
    }

    #[test]
    fn disabled_watchdog_threshold_and_wrapping_are_unsigned() {
        let settings = ForceRootFadeSettings {
            fade_enabled: false,
            ..settings()
        };
        let mut state = ForceRootFadeState {
            watchdog_counter: 3599,
            ..Default::default()
        };
        step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(state.watchdog_counter, 3600);
        assert!(state.removal_requested());
        let mut wrapped = ForceRootFadeState {
            watchdog_counter: u32::MAX,
            ..Default::default()
        };
        let step = step_force_root_fade(&settings, &mut wrapped, 0);
        assert!(step.counter_wrapped);
        assert_eq!(wrapped.watchdog_counter, 0);
        assert!(!wrapped.removal_requested());
    }

    #[test]
    fn immediate_and_unknown_modes_preserve_unwritten_state() {
        for mode in [-1, 4, i32::MIN, i32::MAX] {
            let settings = ForceRootFadeSettings {
                disappearance_mode: mode,
                ..settings()
            };
            let mut state = ForceRootFadeState {
                fade_counter: 9,
                remaining: 3,
                ..Default::default()
            };
            let before = state.clone();
            let step = step_force_root_fade(&settings, &mut state, 1);
            assert_eq!(step.branch, ForceRootFadeBranch::IgnoredDisappearanceMode);
            assert_eq!(state, before);
        }
        for mode in [2, 3] {
            let settings = ForceRootFadeSettings {
                disappearance_mode: mode,
                ..settings()
            };
            let mut state = ForceRootFadeState {
                fade_counter: 9,
                remaining: 3,
                ..Default::default()
            };
            let step = step_force_root_fade(&settings, &mut state, 0);
            assert_eq!(step.branch, ForceRootFadeBranch::ImmediateRemoval);
            assert_eq!(state.flags, 2);
            assert_eq!((state.fade_counter, state.remaining), (9, 3));
        }
    }

    #[test]
    fn zero_and_negative_durations_keep_native_ieee_results() {
        let settings = ForceRootFadeSettings {
            fade_duration: 0,
            ..settings()
        };
        let mut state = ForceRootFadeState::default();
        let step = step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(step.nonfinite_ratio, Some(ForceRootFadeNonfinite::Nan));
        assert!(state.alpha_factor().is_nan());
        assert!(state.removal_requested());
        let step = step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(
            step.nonfinite_ratio,
            Some(ForceRootFadeNonfinite::NegativeInfinity)
        );
        assert_eq!(state.alpha_factor(), f32::NEG_INFINITY);
        let negative = ForceRootFadeSettings {
            fade_duration: -3,
            ..settings
        };
        let mut state = ForceRootFadeState {
            fade_counter: 4,
            ..Default::default()
        };
        step_force_root_fade(&negative, &mut state, 0);
        assert_eq!(state.alpha_factor_bits, (7.0_f32 / 3.0).to_bits());
        assert!(state.removal_requested());
    }

    #[test]
    fn fade_counter_wrap_and_large_integer_conversion_are_preserved() {
        let mut state = ForceRootFadeState {
            fade_counter: u32::MAX,
            ..Default::default()
        };
        let step = step_force_root_fade(&settings(), &mut state, 0);
        assert!(step.counter_wrapped);
        assert_eq!(state.fade_counter, 0);
        assert!(!state.removal_requested());
        assert!(state.alpha_factor() < 0.0);
        let settings = ForceRootFadeSettings {
            fade_duration: i32::MAX,
            ..settings()
        };
        let mut state = ForceRootFadeState {
            remaining: u32::MAX,
            ..Default::default()
        };
        let step = step_force_root_fade(&settings, &mut state, 0);
        assert_eq!(
            step.effective_duration_bits,
            Some(2_147_483_648.0_f32.to_bits())
        );
        assert_eq!(state.alpha_factor_bits, 1.0_f32.to_bits());
    }
}
