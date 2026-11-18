use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use app_lib::exvs2_json_cli::run_cli_with_args;
use app_lib::format::fhm2d_pack::repack_fhm2d_from_structure;
use serde_json::{json, Value};
use ssbh_data::anim_data::AnimData;

struct Fixture {
    _directory: tempfile::TempDir,
    root: PathBuf,
    target: PathBuf,
    structure: PathBuf,
    source: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        // Agent CLI artifacts stay under repository tmp, including test fixtures.
        let base =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tmp/exvs2-json/motion-add-tests");
        fs::create_dir_all(&base).unwrap();
        let directory = tempfile::tempdir_in(base).unwrap();
        let root = directory.path().to_path_buf();
        let target = root.join("motion");
        fs::create_dir_all(target.join("0/0")).unwrap();
        let source = root.join("added.nuanmb");
        let mut bytes = Cursor::new(Vec::new());
        AnimData {
            major_version: 1,
            minor_version: 2,
            name: None,
            final_frame_index: 0.0,
            groups: Vec::new(),
        }
        .write(&mut bytes)
        .unwrap();
        fs::write(&source, bytes.get_ref()).unwrap();
        fs::write(target.join("0/0/original.nuanmb"), bytes.get_ref()).unwrap();
        let structure = root.join("motion_structure.json");
        let project = json!({
            "Name":"motion", "Magic":0, "UnkCount":0, "Fhm2dTotalCount":1,
            "customMetadata":{"keep":true},
            "SubFileData":[{"index":0,"fileIndex":7,"fileType":".nuanmb",
                "fileUrl":".\\motion\\0\\0\\original.nuanmb","fileBaseName":"original"}],
            "SubFileStructure":[
                {"type":"Folder","unk1":"00000000","folderCount":1},
                {"type":"Folder","unk1":"00000000","folderCount":2},
                {"type":"Item","fileIndex":7,"unk1":"01000000","originalFileIndex":4},
                {"type":"Item","fileIndex":7,"unk1":"02000000","originalFileIndex":4},
                {"type":"EndMark","endMarkCount":2}
            ],
            "SubFileParseStructure":{"name":"Root","children":[
                {"type":"Folder","name":"0","children":[
                    {"type":"Folder","name":"0","children":[
                        {"type":"Item","name":"7","link":false},
                        {"type":"Item","name":"7","link":true}
                    ]}
                ]}
            ]}
        });
        fs::write(&structure, serde_json::to_vec(&project).unwrap()).unwrap();
        Self {
            _directory: directory,
            root,
            target,
            structure,
            source,
        }
    }

    fn request(&self) -> Value {
        json!({"targetFolder":self.target,"source":self.source,"actionId":"0x12345678"})
    }

    fn run(&self, request: Value, flags: &[&str]) -> Result<Value, String> {
        let mut args = vec![
            "add-motion".to_string(),
            "--request-json".into(),
            request.to_string(),
        ];
        args.extend(flags.iter().map(|s| s.to_string()));
        serde_json::from_str(&run_cli_with_args(args)?).map_err(|e| e.to_string())
    }

    fn project(&self) -> Value {
        serde_json::from_slice(&fs::read(&self.structure).unwrap()).unwrap()
    }
}

#[test]
fn adds_single_clip_preserving_aliases_and_can_repack() {
    let f = Fixture::new();
    let before = f.project();
    let report = f.run(f.request(), &["--in-place"]).unwrap();
    let project = f.project();
    assert_eq!(report["filesAdded"], 1);
    assert_eq!(project["Fhm2dTotalCount"], 2);
    assert_eq!(project["customMetadata"], before["customMetadata"]);
    assert_eq!(project["SubFileData"][0], before["SubFileData"][0]);
    let structure = project["SubFileStructure"].as_array().unwrap();
    assert_eq!(structure[1]["folderCount"], 3);
    assert_eq!(structure[2], before["SubFileStructure"][2]);
    assert_eq!(structure[3], before["SubFileStructure"][3]);
    assert_eq!(structure[4]["fileIndex"], 8);
    assert_eq!(structure[4]["unk1"], "78563412");
    let children = &project["SubFileParseStructure"]["children"][0]["children"][0]["children"];
    assert_eq!(children.as_array().unwrap().len(), 3);
    assert_eq!(children[1]["link"], true);
    assert_eq!(children[2]["name"], "8");
    assert_eq!(
        fs::read(f.target.join("0/0/added.nuanmb")).unwrap(),
        fs::read(&f.source).unwrap()
    );
    let output = f.root.join("packed.fhm2d");
    let packed = repack_fhm2d_from_structure(
        f.structure.to_str().unwrap(),
        output.to_str().unwrap(),
        true,
        None,
    )
    .unwrap();
    assert_eq!(packed.total_files, 2);
    assert!(packed.output_size > 0);
}

#[test]
fn adds_bundle_with_action_on_folder_and_model_ids_on_items() {
    let f = Fixture::new();
    let request = json!({"target":f.target,"actionId":"0x12345678","folderName":"new_bundle",
    "clips":[
        {"source":f.source,"name":"body","modelId":"0x11223344"},
        {"source":f.source,"name":"wing","modelId":"0xAABBCCDD"}
    ]});
    let report = f.run(request, &["--in-place"]).unwrap();
    assert_eq!(report["filesAdded"], 2);
    let project = f.project();
    assert_eq!(project["Fhm2dTotalCount"], 3);
    let entries = project["SubFileStructure"].as_array().unwrap();
    assert_eq!(entries[4]["type"], "Folder");
    assert_eq!(entries[4]["unk1"], "78563412");
    assert_eq!(entries[4]["unk3"], 2);
    assert_eq!(entries[4]["folderCount"], 2);
    assert_eq!(entries[5]["unk1"], "00000000");
    assert_eq!(entries[5]["unk2"], "44332211");
    assert_eq!(entries[6]["unk2"], "ddccbbaa");
    assert!(f.target.join("0/0/new_bundle/body.nuanmb").is_file());
}

#[test]
fn output_folder_has_complete_pool_and_source_pack_is_unchanged() {
    let f = Fixture::new();
    let before = fs::read(&f.structure).unwrap();
    let output = f.root.join("copy");
    f.run(f.request(), &["--output", output.to_str().unwrap()])
        .unwrap();
    assert_eq!(fs::read(&f.structure).unwrap(), before);
    assert!(!f.target.join("0/0/added.nuanmb").exists());
    assert!(output.join("0/0/original.nuanmb").is_file());
    assert!(output.join("0/0/added.nuanmb").is_file());
    let project: Value =
        serde_json::from_slice(&fs::read(f.root.join("copy_structure.json")).unwrap()).unwrap();
    assert_eq!(
        project["SubFileData"][0]["fileUrl"],
        ".\\copy\\0\\0\\original.nuanmb"
    );
    assert_eq!(
        project["SubFileData"][1]["fileUrl"],
        ".\\copy\\0\\0\\added.nuanmb"
    );
}

#[test]
fn dry_run_writes_nothing_and_reports_planned_paths() {
    let f = Fixture::new();
    let before = fs::read(&f.structure).unwrap();
    let report = f.run(f.request(), &["--dry-run"]).unwrap();
    assert_eq!(report["written"], false);
    assert_eq!(report["added"][0]["fileIndex"], 8);
    assert_eq!(fs::read(&f.structure).unwrap(), before);
    assert!(!f.target.join("0/0/added.nuanmb").exists());
}

#[test]
fn conflicts_invalid_sources_and_paths_leave_pack_unchanged() {
    let f = Fixture::new();
    let before = fs::read(&f.structure).unwrap();
    let mut request = f.request();
    request["actionId"] = json!(1);
    assert!(f
        .run(request, &["--in-place"])
        .unwrap_err()
        .contains("Action ID already exists"));
    let mut request = f.request();
    request["name"] = json!("original");
    assert!(f
        .run(request, &["--in-place"])
        .unwrap_err()
        .contains("already exists"));
    let mut request = f.request();
    request["parentFolder"] = json!("../outside");
    assert!(f.run(request, &["--in-place"]).is_err());
    let request = json!({"targetFolder":f.target,"actionId":100,"clips":[
        {"source":f.source,"name":"valid","modelId":10},
        {"source":f.root.join("missing.nuanmb"),"name":"missing","modelId":20}
    ]});
    assert!(f
        .run(request, &["--in-place"])
        .unwrap_err()
        .contains("Cannot read"));
    assert!(!f.target.join("0/0/0/valid.nuanmb").exists());
    assert_eq!(fs::read(&f.structure).unwrap(), before);
    fs::write(&f.source, b"invalid clip").unwrap();
    assert!(f
        .run(f.request(), &["--in-place"])
        .unwrap_err()
        .contains("Invalid NUANMB"));
    assert!(!f.target.join("0/0/added.nuanmb").exists());
}

#[test]
fn rejects_implicit_writes_and_ambiguous_requests() {
    let f = Fixture::new();
    assert!(f.run(f.request(), &[]).unwrap_err().contains("--in-place"));
    let mut request = f.request();
    request["clips"] = json!([]);
    assert!(f.run(request, &["--dry-run"]).is_err());
    let mut request = f.request();
    request["actionId"] = json!(-1);
    assert!(f
        .run(request, &["--dry-run"])
        .unwrap_err()
        .contains("actionId"));
    assert!(run_cli_with_args([
        "add-motion",
        "--request",
        "one.json",
        "--request-json",
        "{}"
    ])
    .unwrap_err()
    .contains("cannot be used"));
}

#[test]
fn accepts_bom_request_files_and_help_lists_the_command() {
    let f = Fixture::new();
    let path = f.root.join("request.json");
    fs::write(&path, format!("\u{feff}{}", f.request())).unwrap();
    let output = run_cli_with_args([
        "add-motion",
        "--request",
        path.to_str().unwrap(),
        "--dry-run",
    ])
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap()["filesAdded"],
        1
    );
    assert!(run_cli_with_args(["--help"])
        .unwrap()
        .contains("add-motion"));
    assert!(run_cli_with_args(["add-motion", "--help"])
        .unwrap()
        .contains("--in-place"));
}
