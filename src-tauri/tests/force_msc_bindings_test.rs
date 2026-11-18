//! Optional integration checks against a locally sourced service-contract fixture.
//! The fixture and native evidence remain outside Git.

use app_lib::format::{force_msc, force_msc_bindings};

use force_msc::HostRequest;
use force_msc_bindings::{BindingRegistry, ServiceContract};

#[test]
#[ignore = "requires FORCE_SERVICE_BINDINGS_FIXTURE from local native evidence"]
fn actual_native_vectors_keep_slot_two_and_selector_semantics_separate() {
    let path = std::env::var_os("FORCE_SERVICE_BINDINGS_FIXTURE")
        .expect("set FORCE_SERVICE_BINDINGS_FIXTURE to the local service-bindings.json");
    let bytes = std::fs::read(path).expect("read local source service fixture");
    let contracts: Vec<ServiceContract> =
        serde_json::from_slice(&bytes).expect("parse actual source service contracts");
    let registry = BindingRegistry::new(contracts).expect("validate native contract evidence");
    let motion = registry
        .contracts()
        .iter()
        .find(|contract| contract.service.interface_id == "force.motion.wrapper.v1")
        .expect("native Motion interface");
    let ai = registry
        .contracts()
        .iter()
        .find(|contract| contract.service.interface_id == "force.ai.wrapper.v1")
        .expect("native AI interface");
    assert_eq!(motion.vector_slots, 118);
    assert_eq!(ai.vector_slots, 20);
    assert_ne!(motion.service, ai.service);
    let request = |service: &force_msc::ServiceIdentity, arguments: Vec<u32>| HostRequest {
        service: service.clone(),
        vector_index: 2,
        arguments,
        owner: 0,
        call_context: 0,
        source_address: None,
    };
    let motion_request = request(&motion.service, vec![1, 100]);
    let ai_request = request(&ai.service, vec![1, 0, 100]);
    let motion_binding = registry.resolve(&motion_request).unwrap();
    let ai_binding = registry.resolve(&ai_request).unwrap();
    assert_eq!(motion_binding.semantic, "motion.animationDuration100");
    assert_eq!(ai_binding.semantic, "ai.orFutureControllerMask");
    assert_ne!(motion_binding.native_entry, ai_binding.native_entry);
    assert!(registry
        .resolve(&request(&ai.service, motion_request.arguments.clone()))
        .is_err());
    let mut wrong_image = motion_request.clone();
    wrong_image.service.module_image_sha256 = "0".repeat(64);
    assert!(registry.resolve(&wrong_image).is_err());
    assert!(registry.lower(&motion_request, &"0".repeat(64)).is_err());
    assert!(registry.lower(&ai_request, &"0".repeat(64)).is_err());
}
