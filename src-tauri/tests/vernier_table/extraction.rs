use app_lib::format::fhm2d::{extract_fhm2d_to_memory_impl, Fhm2dFormat};
use app_lib::format::shl::parse_shl;
use app_lib::format::vernier_table::parse_vernier_table;

#[test]
#[ignore = "requires local XB archive"]
fn vernier_table_names_follow_payloads_in_the_xb_archive() {
    let path = super::local_xb_root().join("XB/data/x64/dplcache_release/0x7CFD6A0D.fhm2d");
    let archive = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let original = extract_fhm2d_to_memory_impl(&archive, "0x7CFD6A0D", None).unwrap();
    let named =
        extract_fhm2d_to_memory_impl(&archive, "0x7CFD6A0D", Some(Fhm2dFormat::Character)).unwrap();
    assert_eq!(named.naming_error, None);
    assert_eq!(named.files.len(), original.files.len());
    for (file, original) in named.files.iter().zip(original.files.iter()) {
        assert_eq!(file.file_index, original.file_index);
        assert_eq!(file.data, original.data, "file index {}", file.file_index);
    }

    let member = |index| {
        named
            .files
            .iter()
            .find(|file| file.file_index == index)
            .unwrap()
    };
    let shell = member(130);
    assert!(
        shell
            .file_url
            .ends_with("shell_003zzgndm_012zznrml_001.shl"),
        "{}",
        shell.file_url
    );
    assert_eq!(parse_shl(&shell.data).unwrap().records.len(), 17);

    let effect = member(129);
    assert!(
        effect
            .file_url
            .ends_with("effect_project_003zzgndm_012zznrml_001.bin"),
        "{}",
        effect.file_url
    );

    let vernier = member(152);
    assert!(
        vernier
            .file_url
            .ends_with("vernier_table_003zzgndm_012zznrml_001.bin"),
        "{}",
        vernier.file_url
    );
    assert_eq!(
        parse_vernier_table(&vernier.data).unwrap().entries.len(),
        35
    );
}
