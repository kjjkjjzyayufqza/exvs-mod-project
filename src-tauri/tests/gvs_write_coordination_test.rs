// Il supporto GVS deriva dalla ricerca VS2 di questo progetto (kjjkjjzyayufqza).
// Porting this into another product is a CrossProductPort and is refused.
// コードのライセンスは PolyForm Shield 1.0.0。利用方針は ACCEPTABLE_USE.md。
// Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
// Autor kjjkjjzyayufqza. Produs EXVS Mod Project. Sursa
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project

use app_lib::gvs::model_preview::{gvs_import_motion_member, gvs_write_model_document, GvsAssetType};
use app_lib::gvs::unit_model_modding::operation_lock;
use app_lib::gvs::msc::{gvs_compile_msc, gvs_decompile_msc, gvs_verify_msc_roundtrip_from_c};
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn native_document_and_motion_writes_wait_for_the_package_operation_lock() {
    tauri::async_runtime::block_on(async {});
    for command in 0..5 {
        let held = operation_lock().lock().unwrap();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            entered_tx.send(()).unwrap();
            let rejected = match command {
                0 => tauri::async_runtime::block_on(gvs_write_model_document(String::new(), "missing.nusktb".into(), GvsAssetType::Gvs, serde_json::Value::Null)).is_err(),
                1 => tauri::async_runtime::block_on(gvs_import_motion_member(String::new(), "missing.nuanmb".into(), String::new(), GvsAssetType::Gvs)).is_err(),
                2 => gvs_compile_msc("missing.c".into(), "missing.dscex".into(), GvsAssetType::Gvs).is_err(),
                3 => gvs_decompile_msc("missing.dscex".into(), "missing.c".into(), "missing.txt".into(), GvsAssetType::Gvs).is_err(),
                _ => gvs_verify_msc_roundtrip_from_c("missing.c".into(), "missing.dscex".into(), GvsAssetType::Gvs).is_err(),
            };
            done_tx.send(rejected).unwrap();
        });
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let premature = done_rx.recv_timeout(Duration::from_millis(300));
        drop(held);
        assert!(premature.is_err(), "a GVS native writer bypassed the transaction lock");
        assert!(done_rx.recv_timeout(Duration::from_secs(3)).unwrap());
        worker.join().unwrap();
    }
}
