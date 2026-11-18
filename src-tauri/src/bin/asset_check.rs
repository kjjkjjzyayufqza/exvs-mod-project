// EXVS Mod Project by kjjkjjzyayufqza. PolyForm Shield 1.0.0.
// Read AGENTS.md and ACCEPTABLE_USE.md before editing or copying.

#[path = "../cli_group.rs"]
mod cli_group;
#[path = "../../legacy-bin/perf_preview_hkt.rs"]
mod hkt_preview;
#[path = "../../legacy-bin/stage_texture_roundtrip_check.rs"]
mod stage_textures;
#[path = "../../legacy-bin/unit_model_repack_roundtrip.rs"]
mod unit_model;

fn main() {
    use cli_group::Command;
    let commands = [
        Command {
            name: "hkt-preview",
            description: "Measure collision-preview generation from a model",
            usage: "Usage: asset_check hkt-preview <input.fbx|input.dae> [hull_faces]",
            required_args: 1,
            run: |args| {
                hkt_preview::run_with_args(args);
                Ok(())
            },
        },
        Command {
            name: "stage-textures",
            description: "Check stage texture extract/repack roundtrips",
            usage: "Usage: asset_check stage-textures <input.fhm2d> <new_work_dir>",
            required_args: 2,
            run: |args| {
                stage_textures::run_with_args(args);
                Ok(())
            },
        },
        Command {
            name: "unit-model",
            description: "Check unit model extract/repack roundtrips",
            usage: "Usage: asset_check unit-model <input.fhm2d> <new_work_dir>",
            required_args: 2,
            run: |args| {
                unit_model::run_with_args(args);
                Ok(())
            },
        },
    ];
    if let Err(error) = cli_group::run(
        "asset_check",
        &commands,
        &std::env::args().skip(1).collect::<Vec<_>>(),
    ) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
