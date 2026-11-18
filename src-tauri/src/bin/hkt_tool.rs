// EXVS Mod Project by kjjkjjzyayufqza. PolyForm Shield 1.0.0.
// Read AGENTS.md and ACCEPTABLE_USE.md before editing or copying.

#[path = "../cli_group.rs"]
mod cli_group;
#[path = "../../legacy-bin/hkt_compress_compare.rs"]
mod compress_compare;
#[path = "../../legacy-bin/gen_hkt_from_import.rs"]
mod from_import;
#[path = "../../legacy-bin/gen_simple_hkt.rs"]
mod simple;
#[path = "../../legacy-bin/debug_hkt_to_obj.rs"]
mod to_obj;
#[path = "../../legacy-bin/gen_hkt_variants.rs"]
mod variants;
#[path = "../../legacy-bin/hkt_xml_to_obj.rs"]
mod xml_to_obj;

fn main() {
    use cli_group::Command;
    let commands = [
        Command {
            name: "from-import",
            description: "Generate HKT from an FBX/DAE model",
            usage: "Usage: hkt_tool from-import <input.fbx|input.dae> <output.hkt>",
            required_args: 2,
            run: |args| {
                from_import::run_with_args(args);
                Ok(())
            },
        },
        Command {
            name: "variants",
            description: "Generate collision variants from NUMSHB",
            usage: "Usage: hkt_tool variants <input.numshb> <out_dir>",
            required_args: 2,
            run: |args| {
                variants::run_with_args(args);
                Ok(())
            },
        },
        Command {
            name: "simple",
            description: "Generate simple replacement collision meshes",
            usage: "Usage: hkt_tool simple <input.numshb> <template.xml> <out_dir>",
            required_args: 3,
            run: |args| {
                simple::run_with_args(args);
                Ok(())
            },
        },
        Command {
            name: "compress-compare",
            description: "Compare HKT compression variants",
            usage: "Usage: hkt_tool compress-compare <input.fbx> <out_dir>",
            required_args: 2,
            run: |args| {
                compress_compare::run_with_args(args);
                Ok(())
            },
        },
        Command {
            name: "xml-to-obj",
            description: "Convert collision XML to Wavefront OBJ",
            usage: "Usage: hkt_tool xml-to-obj <input.xml> <output.obj>",
            required_args: 2,
            run: |args| {
                xml_to_obj::run_with_args(args);
                Ok(())
            },
        },
        Command {
            name: "to-obj",
            description: "Inspect imported collision meshes and export OBJ diagnostics",
            usage: "Usage: hkt_tool to-obj <input.fbx|input.dae> [more inputs]",
            required_args: 1,
            run: |args| {
                to_obj::run_with_args(args);
                Ok(())
            },
        },
    ];
    if let Err(error) = cli_group::run(
        "hkt_tool",
        &commands,
        &std::env::args().skip(1).collect::<Vec<_>>(),
    ) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
