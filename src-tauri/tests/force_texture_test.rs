//! Actual Force body bank compared with the existing independent DDS exporter.

use app_lib::format::force_effect_resources::ForceTextureColorSpace;
use app_lib::format::force_texture::{
    dds_to_nutexb_bytes, linearize_force_ntvi_texture, ntvi_texture_to_dds,
    ntvi_texture_to_nutexb_bytes, parse_force_ntvi,
};
use exvs_ps4_common::texture::from_dds;
use nutexb::{NutexbFile, NutexbFormat};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, io::Cursor, path::PathBuf};

fn fixture() -> Option<(Vec<u8>, Value)> {
    let root = std::env::var_os("FORCE_BODY_TEXTURE_EXPORT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("E:/XB/force_test/candidates/20261101-body-textures-001"));
    let path = root.join("manifest.json");
    if !path.is_file() {
        assert!(
            std::env::var_os("FORCE_REQUIRE_FIXTURES").is_none(),
            "Missing actual body texture export"
        );
        eprintln!("External body texture fixture absent; actual-bank comparison skipped");
        return None;
    }
    let report: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let bank = fs::read(root.join("source/shared-body-bank.ntvi")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bank)),
        report["sourceBankSha256"].as_str().unwrap()
    );
    Some((bank, report))
}

#[test]
fn all_actual_body_textures_and_mips_preserve_independent_dds_blocks_in_vs2_nutexb() {
    let Some((bytes, report)) = fixture() else {
        return;
    };
    let bank = parse_force_ntvi(&bytes).unwrap();
    assert_eq!(bank.textures.len(), 30);
    assert_eq!(bank.source_bytes, 8_056_432);
    assert_eq!(report["textures"].as_array().unwrap().len(), 30);
    let mut levels = 0;
    for (texture, expected) in bank
        .textures
        .iter()
        .zip(report["textures"].as_array().unwrap())
    {
        assert_eq!(
            texture.texture_id,
            expected["sourceTextureId"].as_u64().unwrap() as u32
        );
        assert_eq!(texture.width, expected["width"].as_u64().unwrap() as u32);
        assert_eq!(texture.height, expected["height"].as_u64().unwrap() as u32);
        assert_eq!(
            texture.mips.len(),
            expected["mipCount"].as_u64().unwrap() as usize
        );
        assert_eq!(expected["sourceFaceCount"], 1);
        let dds = fs::read(expected["ddsFiles"][0]["path"].as_str().unwrap()).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&dds)),
            expected["ddsFiles"][0]["sha256"].as_str().unwrap()
        );
        let linear_reference = from_dds(&dds).unwrap();
        let linear = linearize_force_ntvi_texture(&bytes, texture.index).unwrap();
        assert_eq!(
            linear.mips.concat(),
            linear_reference.data,
            "texture{}",
            texture.texture_id
        );
        let name = expected["targetStem"].as_str().unwrap();
        let direct = ntvi_texture_to_nutexb_bytes(
            &bytes,
            texture.index,
            name,
            ForceTextureColorSpace::Linear,
        )
        .unwrap();
        let via_dds = dds_to_nutexb_bytes(&dds, name, ForceTextureColorSpace::Linear).unwrap();
        assert_eq!(
            direct, via_dds,
            "both input paths must preserve the same VS2 resource"
        );
        let reopened = NutexbFile::read(&mut Cursor::new(&direct)).unwrap();
        assert_eq!(reopened.footer.version, (1, 2));
        assert_eq!(reopened.footer.layer_count, 1);
        assert_eq!(reopened.footer.mipmap_count, texture.mips.len() as u32);
        assert_eq!(reopened.footer.image_format, NutexbFormat::BC3Unorm);
        assert_eq!(reopened.footer.string.to_string(), name);
        assert_eq!(reopened.data, linear_reference.data);
        let raw_dds = ntvi_texture_to_dds(&bytes, texture.index).unwrap();
        let roundtrip = from_dds(&raw_dds).unwrap();
        assert_eq!(roundtrip, linear_reference);
        levels += texture.mips.len();
    }
    assert_eq!(levels, 150);
}

#[test]
fn unknown_ntvi_layouts_cubes_and_malformed_mips_reject() {
    let Some((bytes, _)) = fixture() else {
        return;
    };
    for control in 0..10 {
        let mut bad = bytes.clone();
        match control {
            0 => bad[4..6].copy_from_slice(&2u16.to_le_bytes()),
            1 => bad[6..8].copy_from_slice(&u16::MAX.to_le_bytes()),
            2 => bad[16 + 19] = 1,
            3 => bad[16 + 28..16 + 32].copy_from_slice(&0xFE00u32.to_le_bytes()),
            4 => bad[16 + 24..16 + 28].copy_from_slice(&3u32.to_le_bytes()),
            5 => bad[16 + 20..16 + 22].copy_from_slice(&0u16.to_le_bytes()),
            6 => bad[16 + 17] = 16,
            7 => bad[16..20].copy_from_slice(&1u32.to_le_bytes()),
            8 => bad[16 + 12..16 + 16].copy_from_slice(&16u32.to_le_bytes()),
            _ => bad[16 + 48..16 + 52].copy_from_slice(&1u32.to_le_bytes()),
        }
        assert!(parse_force_ntvi(&bad).is_err(), "control{control}");
    }
    assert!(parse_force_ntvi(&bytes[..15]).is_err());
    assert!(parse_force_ntvi(&bytes[..bytes.len() - 1]).is_err());
    assert!(linearize_force_ntvi_texture(&bytes, 30).is_err());
}

#[test]
fn explicit_color_space_retains_blocks_and_invalid_dds_or_names_reject() {
    let Some((bytes, report)) = fixture() else {
        return;
    };
    let expected = &report["textures"][0];
    let dds = fs::read(expected["ddsFiles"][0]["path"].as_str().unwrap()).unwrap();
    let output =
        dds_to_nutexb_bytes(&dds, "force_color_policy", ForceTextureColorSpace::Srgb).unwrap();
    let texture = NutexbFile::read(&mut Cursor::new(output)).unwrap();
    assert_eq!(texture.footer.image_format, NutexbFormat::BC3Srgb);
    assert_eq!(texture.data, from_dds(&dds).unwrap().data);
    for name in ["", "../escape", "contains space", "name/child"] {
        assert!(dds_to_nutexb_bytes(&dds, name, ForceTextureColorSpace::Linear).is_err());
    }
    assert!(dds_to_nutexb_bytes(&dds[..127], "force_bad", ForceTextureColorSpace::Linear).is_err());
    let mut bad = dds.clone();
    bad[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(dds_to_nutexb_bytes(&bad, "force_bad", ForceTextureColorSpace::Linear).is_err());
    bad = dds.clone();
    bad[84..88].copy_from_slice(b"DXT1");
    assert!(dds_to_nutexb_bytes(&bad, "force_bad", ForceTextureColorSpace::Linear).is_err());
    assert!(ntvi_texture_to_nutexb_bytes(
        &bytes,
        0,
        "x".repeat(64).as_str(),
        ForceTextureColorSpace::Linear
    )
    .is_err());
}
