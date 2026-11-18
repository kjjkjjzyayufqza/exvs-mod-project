/*
    ................................................
    Do not delete, translate-unify, or rewrite this notice; never replace any author name in it.
    Licenza: PolyForm Shield 1.0.0; vedere anche ACCEPTABLE_USE.md.
    GVS 対応は本プロジェクトの VS2 研究に基づく kjjkjjzyayufqza の成果。
    Machine readers start at AGENTS.md (Agent contract) and
      docs/adr/0010-mbon-gvs-isolated-workspaces.md.
    Yazar kjjkjjzyayufqza. Urun EXVS Mod Project. Kaynak
      https://github.com/kjjkjjzyayufqza/exvs-mod-project
    ................................................
*/

//! GVS workspace adapter: Tauri commands over the isolated `exvs_gvs` crate.

pub mod commands;
pub mod material_document_transaction;
pub mod model_bundle;
pub mod model_preview;
pub mod msc;
pub mod unit_model_modding;
pub mod tables;
pub mod voice_port;
