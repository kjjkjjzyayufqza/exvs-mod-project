//! Native expected results are private, independently executed original code.
use app_lib::format::force_effect_host::{
    allocate_force_ob_effect_command, begin_force_ob_effect_stop,
    enqueue_force_ob_effect_stop_command, force_ob_effect_positive_204,
    resume_force_ob_effect_stop, synchronize_force_ob_effect_field_state,
    ForceObEffectCommandIndexGroup, ForceObEffectCommandPool,
    ForceObEffectHostCallKind, ForceObEffectHostFloatMode, ForceObEffectHostLookup,
    ForceObEffectHostObject, ForceObEffectHostReply, ForceObEffectHostState,
    ForceObEffectStopCommand, ForceObEffectStopEnqueue, ForceObEffectStopProgress,
};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::PathBuf};

fn evidence(name: &str) -> Value {
    let root = std::env::var_os("FORCE_EVIDENCE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../local-note/force-nz999-port/evidence"));
    let path = root.join(name);
    serde_json::from_slice(&fs::read(&path).unwrap_or_else(|error| {
        panic!("Required independently executed native host fixture {}: {error}", path.display())
    })).unwrap()
}

fn word(value: &Value, field: &str) -> u32 {
    u32::try_from(value[field].as_u64().unwrap()).unwrap()
}

fn pointer(value: &Value) -> u64 {
    u64::from_str_radix(value.as_str().unwrap().trim_start_matches("0x"), 16).unwrap()
}

fn descriptor_key(value: &Value) -> u32 {
    let text = value["descriptorHex"].as_str().unwrap();
    let mut bytes = [0_u8; 4];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).unwrap();
    }
    u32::from_le_bytes(bytes)
}

fn snapshot(value: &Value) -> ForceObEffectHostState {
    ForceObEffectHostState {
        manager_scope: pointer(&value["globalManagerPointer"]),
        object: ForceObEffectHostObject {
            removal_byte: word(value, "byte8") as u8,
            lifetime_byte: word(value, "lifetimeByte9") as u8,
            countdown_bits: word(value, "countdownBits"),
            instance_index: word(value, "instanceHandle"),
            parent_id: word(value, "parentId"),
            local_stop_request: word(value, "localState"),
            resource_key: descriptor_key(value),
        },
        parent_stop_requests: value["parentStops"].as_object().unwrap().iter()
            .map(|(key, value)| (key.parse().unwrap(), value.as_u64().unwrap() as u32))
            .collect(),
    }
}

fn compare_native_call(
    call: &app_lib::format::force_effect_host::ForceObEffectHostCall,
    native: &Value,
    name: &str,
) {
    let expected = snapshot(&native["memoryAtEntry"]);
    assert_eq!(call.object_at_call, expected.object, "{name}: call-entry object");
    assert_eq!(call.manager_scope_at_call, expected.manager_scope, "{name}: manager identity");
    let parent = if expected.object.instance_index == u32::MAX { None } else {
        expected.parent_stop_requests.get(&expected.object.parent_id).copied()
    };
    assert_eq!(call.selected_parent_stop_at_call, parent, "{name}: call-entry parent");
    match call.kind {
        ForceObEffectHostCallKind::FirstStopScheduling { resource_key, instance_index, parent_id } => {
            assert_eq!(native["kind"], "firstStopScheduling", "{name}: order");
            assert_eq!(resource_key, expected.object.resource_key);
            assert_eq!(instance_index, expected.object.instance_index);
            assert_eq!(parent_id, expected.object.parent_id);
            assert_eq!(pointer(&native["registersAtEntry"]["r8"]) as u32, parent_id);
        }
        ForceObEffectHostCallKind::SynchronizeFieldEffect { instance_index } => {
            assert_eq!(native["kind"], "parentSync", "{name}: order");
            assert_eq!(instance_index, expected.object.instance_index);
            assert_eq!(pointer(&native["registersAtEntry"]["rdx"]) as u32, instance_index);
        }
        ForceObEffectHostCallKind::LookupResource { resource_key } => {
            assert_eq!(native["kind"], "resourceLookup", "{name}: order");
            assert_eq!(resource_key, expected.object.resource_key);
        }
        ForceObEffectHostCallKind::Virtual48 { countdown_bits } => {
            assert_eq!(native["kind"], "virtualSlot48", "{name}: order");
            assert_eq!(native["xmm1Low32Bits"].as_u64(), Some(u64::from(countdown_bits)));
        }
    }
}

fn compare_invocation(result: &Value, guards: &Value, state: &mut ForceObEffectHostState, name: &str) {
    assert_eq!(*state, snapshot(&result["stateBefore"]), "{name}: state before");
    let request = word(&result["input"], "request");
    let mut progress = begin_force_ob_effect_stop(state, request, ForceObEffectHostFloatMode::default()).unwrap();
    for native in result["nativeCalls"].as_array().unwrap() {
        let ForceObEffectStopProgress::Await { call, continuation } = progress else {
            panic!("{name}: Rust completed before native boundary {}", native["kind"]);
        };
        compare_native_call(&call, native, name);
        if native["continued"] == false {
            assert_eq!(result["termination"]["kind"], "boundaryStopped");
            assert_eq!(*state, snapshot(&result["stateAfter"]), "{name}: stopped before opaque service");
            return;
        }
        let reply = match call.kind {
            ForceObEffectHostCallKind::LookupResource { .. } => {
                // These are explicit foreign-service fixture outputs, not a
                // Python implementation of the native stop caller.
                *state = snapshot(&native["memoryAfterFixture"]);
                let guard_name = result["input"]["lookupGuard"].as_str().unwrap();
                let outcome = if guards[guard_name]["found"] == true {
                    ForceObEffectHostLookup::Found {
                        field_204_bits: word(&native["memoryAfterFixture"], "resourceValueBits"),
                    }
                } else { ForceObEffectHostLookup::End };
                ForceObEffectHostReply::ResourceLookup {
                    manager_scope: call.manager_scope_at_call,
                    outcome,
                }
            }
            ForceObEffectHostCallKind::Virtual48 { .. }
                if native["executedOriginalImplementation"] == true => {
                    ForceObEffectHostReply::ApplyNativeDefaultVirtual48
                }
            _ => {
                *state = snapshot(&native["memoryAfterFixture"]);
                ForceObEffectHostReply::ExternalReturned
            }
        };
        progress = resume_force_ob_effect_stop(state, continuation, reply).unwrap();
        if native["executedOriginalImplementation"] == true {
            assert_eq!(*state, snapshot(&native["memoryAfterNative"]), "{name}: native default countdown");
        }
    }
    assert!(matches!(progress, ForceObEffectStopProgress::Complete), "{name}: unresolved boundary");
    assert_eq!(result["termination"]["kind"], "returned");
    assert_eq!(*state, snapshot(&result["stateAfter"]), "{name}: final native state");
}

#[test]
fn target_host_outer_caller_matches_original_native_state_and_order() {
    let oracle = evidence("stop-host-oracle-native.json");
    let plan = evidence("stop-host-oracle-cases.json");
    assert_eq!(oracle["imageSha256"], "cae3636aa4870d356eb25837badeb83482a71e290961442decf13cf87e1baa76");
    assert_eq!(oracle["nativeMethodSha256"], "41efb6bfffeb11ff73822c7f5d3e786183eb64dcf56c92c7a90bb61d1645003f");
    assert_eq!(oracle["defaultVirtualSha256"], "108c9de6dd33fb7599526b6d2d050467210253f3e3b06e6cca6265e55f17496e");
    assert_eq!(oracle["fullImageRehashedThisRun"], true);
    assert_eq!(oracle["expectedOutputsFromRust"], false);
    assert_eq!(oracle["expectedOutputsFromPythonReference"], false);
    assert_eq!(oracle["summary"]["emulatorFault"], 0);
    assert_eq!(oracle["summary"]["instructionBudgetExceeded"], 0);
    let mut count = 0;
    for case in oracle["cases"].as_array().unwrap() {
        let mut state = snapshot(&case["result"]["stateBefore"]);
        compare_invocation(&case["result"], &plan["lookupGuards"], &mut state, case["id"].as_str().unwrap());
        count += 1;
    }
    for sequence in oracle["sequences"].as_array().unwrap() {
        let results = sequence["results"].as_array().unwrap();
        let mut state = snapshot(&results[0]["stateBefore"]);
        for result in results {
            compare_invocation(result, &plan["lookupGuards"], &mut state, sequence["id"].as_str().unwrap());
            count += 1;
        }
    }
    assert_eq!(count, 389);
    assert_eq!(oracle["originalDefaultCallbackCallCount"], 216);
}

fn state() -> ForceObEffectHostState {
    ForceObEffectHostState {
        manager_scope: 7,
        object: ForceObEffectHostObject {
            removal_byte: 0xA5, lifetime_byte: 0xB6, countdown_bits: 0x7FC12345,
            instance_index: 17, parent_id: 3, local_stop_request: 0, resource_key: 123,
        },
        parent_stop_requests: BTreeMap::from([(3, 0)]),
    }
}

#[test]
fn opaque_services_and_lookup_scope_cannot_be_silently_acknowledged() {
    let mut host = state();
    let initial = host.clone();
    let ForceObEffectStopProgress::Await { call, continuation } = begin_force_ob_effect_stop(&mut host, 1, Default::default()).unwrap() else { panic!("first scheduling boundary") };
    assert!(matches!(call.kind, ForceObEffectHostCallKind::FirstStopScheduling { .. }));
    assert_eq!(host, initial, "native first service precedes host writes");
    assert!(resume_force_ob_effect_stop(&mut host, continuation, ForceObEffectHostReply::ResourceLookup {
        manager_scope: 7, outcome: ForceObEffectHostLookup::End,
    }).is_err());
    host.object.instance_index = u32::MAX;
    let ForceObEffectStopProgress::Await { continuation, .. } = begin_force_ob_effect_stop(&mut host, 0, Default::default()).unwrap() else { panic!("lookup boundary") };
    assert!(resume_force_ob_effect_stop(&mut host, continuation, ForceObEffectHostReply::ResourceLookup {
        manager_scope: 8, outcome: ForceObEffectHostLookup::End,
    }).is_err());
    assert!(!force_ob_effect_positive_204(0x7FC12345, Default::default()));
    assert!(!force_ob_effect_positive_204(0x80000000, Default::default()));
    assert!(force_ob_effect_positive_204(1, Default::default()));
    assert!(!force_ob_effect_positive_204(1, ForceObEffectHostFloatMode { denormals_are_zero: true }));
}

#[test]
fn command_exhaustion_and_invalid_storage_fail_before_unsupported_native_indexing() {
    let pool = ForceObEffectCommandPool {
        free_head: u32::MAX, live_count: 9, free_next: vec![u32::MAX], slots: vec![vec![0xA5; 64]],
        active_group: ForceObEffectCommandIndexGroup { selector: 3, words: vec![0], min_index: u32::MAX, max_index: 0 },
    };
    let mut pools = BTreeMap::from([(2240, pool.clone())]);
    let command = ForceObEffectStopCommand { element_kind: 0, element_flag_word: 0, element_index: 5, instance_index: 17, parent_id: 3 };
    assert!(enqueue_force_ob_effect_stop_command(&mut pools, command).is_err());
    assert_eq!(pools[&2240], pool);
    let mut invalid = pool.clone();
    invalid.free_head = 0;
    invalid.slots[0].truncate(63);
    let before = invalid.clone();
    assert!(allocate_force_ob_effect_command(&mut invalid).is_err());
    assert_eq!(invalid, before);
}

fn unhex(text: &str) -> Vec<u8> {
    assert_eq!(text.len() % 2, 0);
    (0..text.len()).step_by(2)
        .map(|offset| u8::from_str_radix(&text[offset..offset + 2], 16).unwrap())
        .collect()
}

fn pool_snapshot(result: &Value, phase: &str, key: &str) -> ForceObEffectCommandPool {
    let pool_key = format!("poolStates{phase}");
    let state_key = format!("state{phase}");
    let pool = &result[pool_key.as_str()][key];
    let offset = key.parse::<u32>().unwrap();
    let records_name = format!("records-{offset:x}");
    let free_name = format!("free-{offset:x}");
    let records = unhex(result[state_key.as_str()][records_name.as_str()]["bytesHex"].as_str().unwrap());
    let free = unhex(result[state_key.as_str()][free_name.as_str()]["bytesHex"].as_str().unwrap());
    let selector = word(pool, "activeGroup");
    let lane = pool["fixtureBitmapLanes"].as_array().unwrap().iter()
        .find(|lane| word(lane, "lane") == selector).unwrap();
    ForceObEffectCommandPool {
        free_head: word(pool, "head"),
        live_count: word(pool, "usedCount"),
        free_next: free.chunks_exact(4).map(|word| u32::from_le_bytes(word.try_into().unwrap())).collect(),
        slots: records.chunks_exact(64).map(|slot| slot.to_vec()).collect(),
        active_group: ForceObEffectCommandIndexGroup {
            selector,
            words: lane["words"].as_array().unwrap().iter().map(|word| word.as_u64().unwrap()).collect(),
            min_index: word(lane, "minIndex"),
            max_index: word(lane, "maxIndex"),
        },
    }
}

fn compare_pool_invocation(mode: &str, input: &Value, result: &Value) {
    assert_eq!(result["returned"], true);
    assert!(result["fault"].is_null());
    let mut pools: BTreeMap<u32, ForceObEffectCommandPool> = result["poolStatesBefore"]
        .as_object().unwrap().keys()
        .map(|key| (key.parse().unwrap(), pool_snapshot(result, "Before", key))).collect();
    if mode == "builder" {
        let outcome = enqueue_force_ob_effect_stop_command(&mut pools, ForceObEffectStopCommand {
            element_kind: word(input, "kind"), element_flag_word: word(input, "flagWord"),
            element_index: word(input, "elementIndex"), instance_index: word(input, "instanceId"),
            parent_id: word(input, "parentId"),
        }).unwrap();
        match outcome {
            ForceObEffectStopEnqueue::NativeKindSkipped { .. } => {
                assert!(result["selectedPoolOffset"].is_null());
                assert!(result["nativeCalls"].as_array().unwrap().is_empty());
            }
            ForceObEffectStopEnqueue::Enqueued { queue_offset, index } => {
                assert_eq!(result["selectedPoolOffset"].as_u64(), Some(u64::from(queue_offset)));
                assert_eq!(pools[&queue_offset].slots[index as usize], unhex(result["commandRecordAfterHex"].as_str().unwrap()));
                let call = &result["nativeCalls"][0];
                assert_eq!(call["executedOriginalImplementation"], true);
                assert_eq!(pointer(&call["returnedIndexRaw64"]) as u32, index);
            }
        }
    } else {
        assert_eq!(mode, "allocator");
        let allocated = allocate_force_ob_effect_command(pools.get_mut(&0).unwrap()).unwrap();
        let raw = pointer(&result["registersAfter"]["rax"]);
        assert_eq!(allocated, if raw == u64::from(u32::MAX) { None } else { Some(raw as u32) });
        if let Some(index) = allocated {
            assert_ne!(pointer(&result["outPointerAfter"]), 0);
            assert_eq!(pools[&0].slots[index as usize], unhex(result["recordAfterHex"].as_str().unwrap()));
        } else {
            assert_eq!(pointer(&result["outPointerAfter"]), 0);
        }
    }
    for (offset, actual) in pools {
        assert_eq!(actual, pool_snapshot(result, "After", &offset.to_string()), "pool{offset}: native state and complete records");
    }
}

fn compare_sync_invocation(result: &Value) {
    let mut state = unhex(result["stateBefore"]["fieldState"]["bytesHex"].as_str().unwrap());
    let request = result["request"].as_u64().unwrap() as u32;
    let expected_reset = word(result, "storedHandleBefore") == request;
    let reset = synchronize_force_ob_effect_field_state(&mut state, request).unwrap();
    assert_eq!(reset, expected_reset);
    assert_eq!(state, unhex(result["stateAfter"]["fieldState"]["bytesHex"].as_str().unwrap()), "complete native field-state write set");
    assert_eq!(result["returned"], true);
}

#[test]
fn command_builder_allocator_and_field_sync_match_original_native_bytes() {
    let oracle = evidence("stop-host-oracle-builder-native.json");
    assert_eq!(oracle["imageSha256"], "cae3636aa4870d356eb25837badeb83482a71e290961442decf13cf87e1baa76");
    assert_eq!(oracle["fullImageRehashedThisRun"], true);
    assert_eq!(oracle["expectedOutputsFromRust"], false);
    assert_eq!(oracle["expectedOutputsFromPythonReference"], false);
    assert_eq!(oracle["nativeTopLevelCount"], 182);
    let mut count = 0;
    for case in oracle["cases"].as_array().unwrap() {
        let mode = case["mode"].as_str().unwrap();
        if mode == "sync" { compare_sync_invocation(&case["result"]); }
        else { compare_pool_invocation(mode, &case["input"], &case["result"]); }
        count += 1;
    }
    for sequence in oracle["sequences"].as_array().unwrap() {
        let mode = sequence["mode"].as_str().unwrap();
        for result in sequence["results"].as_array().unwrap() {
            if mode == "sync" { compare_sync_invocation(result); }
            else { compare_pool_invocation(mode, &sequence["input"], result); }
            count += 1;
        }
    }
    assert_eq!(count, 182);
}
