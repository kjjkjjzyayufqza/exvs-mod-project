use super::util::{normalize_type_name, supported_type_list};
use crate::format::unit_param_table::UnitParamTable;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InspectType {
    Jnttbl,
    CharacterIdTable,
    VernierTable,
    ArmsParam,
    BulletParam,
    SpeedParam,
    CharacterParam,
    ProjectileDepictionTable,
    HitGroupIdDef,
    InteractionId,
    GrapParam,
    NaviList,
    PilotList,
    SeriesList,
    ChrSysParam,
    Nusktb,
    Numshb,
    Numdlb,
    Nuanmb,
    Vot,
    /// Any param-bin table no typed view covers (sound tables such as `charaseparamtable`): columns and raw rows.
    ParamTable,
}

impl InspectType {
    pub fn as_str(self) -> &'static str {
        match self {
            InspectType::Jnttbl => "jnttbl",
            InspectType::CharacterIdTable => "character_id_table",
            InspectType::VernierTable => "vernier_table",
            InspectType::ArmsParam => "armsparam",
            InspectType::BulletParam => "bulletparam",
            InspectType::SpeedParam => "speedparam",
            InspectType::CharacterParam => "characterparam",
            InspectType::ProjectileDepictionTable => "projectile_depiction_table",
            InspectType::HitGroupIdDef => "hitgroupiddef",
            InspectType::InteractionId => "interactionid",
            InspectType::GrapParam => "grapparam",
            InspectType::NaviList => "navi_list",
            InspectType::PilotList => "pilot_list",
            InspectType::SeriesList => "series_list",
            InspectType::ChrSysParam => "chrsysparam",
            InspectType::Nusktb => "nusktb",
            InspectType::Numshb => "numshb",
            InspectType::Numdlb => "numdlb",
            InspectType::Nuanmb => "nuanmb",
            InspectType::Vot => "vot",
            InspectType::ParamTable => "param_table",
        }
    }

    /// The unit param table this type reads, for the content check (`unit_param_table`).
    pub(crate) fn unit_param_table(self) -> Option<UnitParamTable> {
        match self {
            InspectType::ArmsParam => Some(UnitParamTable::ArmsParam),
            InspectType::BulletParam => Some(UnitParamTable::BulletParam),
            InspectType::CharacterParam => Some(UnitParamTable::CharacterParam),
            InspectType::ChrSysParam => Some(UnitParamTable::ChrSysParam),
            InspectType::GrapParam => Some(UnitParamTable::GrapParam),
            InspectType::HitGroupIdDef => Some(UnitParamTable::HitGroupIdDef),
            InspectType::InteractionId => Some(UnitParamTable::InteractionId),
            InspectType::ProjectileDepictionTable => Some(UnitParamTable::ProjectileDepictionTable),
            InspectType::SpeedParam => Some(UnitParamTable::SpeedParam),
            _ => None,
        }
    }

    pub(crate) fn of_unit_param_table(table: UnitParamTable) -> Self {
        match table {
            UnitParamTable::ArmsParam => InspectType::ArmsParam,
            UnitParamTable::BulletParam => InspectType::BulletParam,
            UnitParamTable::CharacterParam => InspectType::CharacterParam,
            UnitParamTable::ChrSysParam => InspectType::ChrSysParam,
            UnitParamTable::GrapParam => InspectType::GrapParam,
            UnitParamTable::HitGroupIdDef => InspectType::HitGroupIdDef,
            UnitParamTable::InteractionId => InspectType::InteractionId,
            UnitParamTable::ProjectileDepictionTable => InspectType::ProjectileDepictionTable,
            UnitParamTable::SpeedParam => InspectType::SpeedParam,
        }
    }

    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        match normalize_type_name(value).as_str() {
            "jnttbl" => Ok(InspectType::Jnttbl),
            "character_id_table" => Ok(InspectType::CharacterIdTable),
            "vernier_table" => Ok(InspectType::VernierTable),
            "armsparam" => Ok(InspectType::ArmsParam),
            "bulletparam" => Ok(InspectType::BulletParam),
            "speedparam" => Ok(InspectType::SpeedParam),
            "characterparam" | "character_param" => Ok(InspectType::CharacterParam),
            "projectile_depiction_table" => Ok(InspectType::ProjectileDepictionTable),
            "hitgroupiddef" | "hitgroup_id_def" | "hitgroup" => Ok(InspectType::HitGroupIdDef),
            "interactionid" | "interaction_id" | "interaction" => Ok(InspectType::InteractionId),
            "grapparam" | "grap_param" | "grap" => Ok(InspectType::GrapParam),
            "navi_list" | "navilist" => Ok(InspectType::NaviList),
            "pilot_list" | "pilotlist" => Ok(InspectType::PilotList),
            "series_list" | "serieslist" => Ok(InspectType::SeriesList),
            "chrsysparam" | "chrsys" | "csyspm" => Ok(InspectType::ChrSysParam),
            "nusktb" | "skel" | "ssbh_skel" => Ok(InspectType::Nusktb),
            "numshb" | "mesh" | "ssbh_mesh" => Ok(InspectType::Numshb),
            "numdlb" | "modl" | "ssbh_modl" => Ok(InspectType::Numdlb),
            "nuanmb" | "anim" | "ssbh_anim" => Ok(InspectType::Nuanmb),
            "vot" | "voice_order_table" => Ok(InspectType::Vot),
            "param_table" | "paramtable" | "param" => Ok(InspectType::ParamTable),
            other => Err(format!(
                "Unsupported --type '{other}'. Supported types: {}",
                supported_type_list()
            )),
        }
    }

    pub(crate) fn supports_lossless_edit(self) -> bool {
        matches!(
            self,
            InspectType::Jnttbl
                | InspectType::CharacterIdTable
                | InspectType::VernierTable
                | InspectType::ArmsParam
                | InspectType::BulletParam
                | InspectType::SpeedParam
                | InspectType::CharacterParam
                | InspectType::ProjectileDepictionTable
                | InspectType::HitGroupIdDef
                | InspectType::InteractionId
                | InspectType::GrapParam
                | InspectType::NaviList
                | InspectType::PilotList
                | InspectType::SeriesList
                | InspectType::ChrSysParam
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct InspectOptions {
    pub inspect_type: Option<InspectType>,
    pub pretty: bool,
    pub summary: bool,
    pub raw_fields: bool,
    pub roundtrip_check: bool,
    pub msc_dir: Option<String>,
}
