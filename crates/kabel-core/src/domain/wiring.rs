//! Shared conductor, cable, raceway, installation status, and NEC ampacity models.

use serde::{Deserialize, Serialize};
use strum::{Display as StrDisplay, EnumString};

/// Physical conductor and raceway specification shared by branch circuits and subpanel feeders.
#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq, Eq)]
pub struct WiringSpec {
    pub wire_gauge: Option<WireGauge>,
    pub cable_type: Option<CableType>,
    pub conductor_material: Option<ConductorMaterial>,
    pub conductor_count: Option<u32>,
    pub raceway: Option<String>,
}

impl WiringSpec {
    /// Returns the maximum permitted standard OCPD rating in amps using NEC
    /// 240.4(D) small-conductor rules first, then NEC Table 310.16.
    ///
    /// Falls back conservatively to [`TempRating::C60`] when `cable_type` is
    /// omitted and [`ConductorMaterial::Copper`] when `conductor_material` is omitted.
    pub fn max_breaker_amps(&self) -> Option<u32> {
        let gauge = self.wire_gauge?;
        let material = self.conductor_material.unwrap_or_default();
        let temp = self
            .cable_type
            .map_or(TempRating::C60, |cable| cable.effective_temp_rating());

        table_240_4_d_ampacity(gauge, material)
            .or_else(|| table_310_16_ampacity(gauge, material, temp))
    }

    /// Returns `Some(max_amps)` if `breaker_amps` exceeds the conductor's
    /// maximum rating from [`WiringSpec::max_breaker_amps`].
    pub fn exceeds_ampacity(&self, breaker_amps: u32) -> Option<u32> {
        let max_amps = self.max_breaker_amps()?;
        (breaker_amps > max_amps).then_some(max_amps)
    }
}

/// Installation lifecycle status for a branch circuit or subpanel feeder.
#[derive(
    EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case", ascii_case_insensitive)]
pub enum InstallStatus {
    #[default]
    Planned,
    RoughedIn,
    Terminated,
    Energized,
}

/// American Wire Gauge (AWG) conductor size.
#[derive(EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireGauge {
    #[serde(rename = "18")]
    #[strum(serialize = "18")]
    Awg18,
    #[serde(rename = "16")]
    #[strum(serialize = "16")]
    Awg16,
    #[serde(rename = "14")]
    #[strum(serialize = "14")]
    Awg14,
    #[serde(rename = "12")]
    #[strum(serialize = "12")]
    Awg12,
    #[serde(rename = "10")]
    #[strum(serialize = "10")]
    Awg10,
    #[serde(rename = "8")]
    #[strum(serialize = "8")]
    Awg8,
    #[serde(rename = "6")]
    #[strum(serialize = "6")]
    Awg6,
    #[serde(rename = "4")]
    #[strum(serialize = "4")]
    Awg4,
    #[serde(rename = "3")]
    #[strum(serialize = "3")]
    Awg3,
    #[serde(rename = "2")]
    #[strum(serialize = "2")]
    Awg2,
    #[serde(rename = "1")]
    #[strum(serialize = "1")]
    Awg1,
    #[serde(rename = "1/0")]
    #[strum(serialize = "1/0")]
    Awg1_0,
    #[serde(rename = "2/0")]
    #[strum(serialize = "2/0")]
    Awg2_0,
    #[serde(rename = "3/0")]
    #[strum(serialize = "3/0")]
    Awg3_0,
    #[serde(rename = "4/0")]
    #[strum(serialize = "4/0")]
    Awg4_0,
    // TODO: Support kcmil
}

/// Cable or conductor wiring method.
#[derive(EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(ascii_case_insensitive)]
pub enum CableType {
    #[serde(rename = "AC")]
    #[strum(serialize = "AC")]
    Ac,
    #[serde(rename = "MC")]
    #[strum(serialize = "MC")]
    Mc,
    #[serde(rename = "NM-B")]
    #[strum(serialize = "NM-B")]
    NmB,
    #[serde(rename = "UF-B")]
    #[strum(serialize = "UF-B")]
    UfB,
    #[serde(rename = "SER", alias = "SE")]
    #[strum(serialize = "SER", serialize = "SE")]
    Se,
    #[serde(rename = "THHN")]
    #[strum(serialize = "THHN")]
    Thhn,
}

impl CableType {
    /// Returns the governing NEC Table 310.16 temperature column considering
    /// cable-specific rules and standard 75°C equipment termination limits.
    pub const fn effective_temp_rating(self) -> TempRating {
        match self {
            Self::NmB | Self::UfB => TempRating::C60,
            Self::Ac | Self::Mc | Self::Se | Self::Thhn => TempRating::C75,
        }
    }
}

/// Conductor metal type.
#[derive(
    EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq,
)]
#[serde(rename_all = "snake_case")]
#[strum(ascii_case_insensitive)]
pub enum ConductorMaterial {
    #[default]
    #[strum(serialize = "copper")]
    Copper,
    #[strum(serialize = "aluminum")]
    Aluminum,
}

/// NEC Table 310.16 insulation/termination temperature rating column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempRating {
    C60,
    C75,
    C90,
}

/// Looks up allowable ampacity from NEC 2023 Table 310.16 (at most three
/// current-carrying conductors in raceway/cable/earth at 30°C ambient).
pub const fn table_310_16_ampacity(
    gauge: WireGauge,
    material: ConductorMaterial,
    temp: TempRating,
) -> Option<u32> {
    match material {
        ConductorMaterial::Copper => match gauge {
            WireGauge::Awg18 => match temp {
                TempRating::C60 => None,
                TempRating::C75 => None,
                TempRating::C90 => Some(14),
            },
            WireGauge::Awg16 => match temp {
                TempRating::C60 => None,
                TempRating::C75 => None,
                TempRating::C90 => Some(18),
            },
            WireGauge::Awg14 => match temp {
                TempRating::C60 => Some(15),
                TempRating::C75 => Some(20),
                TempRating::C90 => Some(25),
            },
            WireGauge::Awg12 => match temp {
                TempRating::C60 => Some(20),
                TempRating::C75 => Some(25),
                TempRating::C90 => Some(30),
            },
            WireGauge::Awg10 => match temp {
                TempRating::C60 => Some(30),
                TempRating::C75 => Some(35),
                TempRating::C90 => Some(40),
            },
            WireGauge::Awg8 => match temp {
                TempRating::C60 => Some(40),
                TempRating::C75 => Some(50),
                TempRating::C90 => Some(55),
            },
            WireGauge::Awg6 => match temp {
                TempRating::C60 => Some(55),
                TempRating::C75 => Some(65),
                TempRating::C90 => Some(75),
            },
            WireGauge::Awg4 => match temp {
                TempRating::C60 => Some(70),
                TempRating::C75 => Some(85),
                TempRating::C90 => Some(95),
            },
            WireGauge::Awg3 => match temp {
                TempRating::C60 => Some(85),
                TempRating::C75 => Some(100),
                TempRating::C90 => Some(115),
            },
            WireGauge::Awg2 => match temp {
                TempRating::C60 => Some(95),
                TempRating::C75 => Some(115),
                TempRating::C90 => Some(130),
            },
            WireGauge::Awg1 => match temp {
                TempRating::C60 => Some(110),
                TempRating::C75 => Some(130),
                TempRating::C90 => Some(145),
            },
            WireGauge::Awg1_0 => match temp {
                TempRating::C60 => Some(125),
                TempRating::C75 => Some(150),
                TempRating::C90 => Some(170),
            },
            WireGauge::Awg2_0 => match temp {
                TempRating::C60 => Some(145),
                TempRating::C75 => Some(175),
                TempRating::C90 => Some(195),
            },
            WireGauge::Awg3_0 => match temp {
                TempRating::C60 => Some(165),
                TempRating::C75 => Some(200),
                TempRating::C90 => Some(225),
            },
            WireGauge::Awg4_0 => match temp {
                TempRating::C60 => Some(195),
                TempRating::C75 => Some(230),
                TempRating::C90 => Some(260),
            },
        },
        ConductorMaterial::Aluminum => match gauge {
            WireGauge::Awg18 | WireGauge::Awg16 | WireGauge::Awg14 => None,
            WireGauge::Awg12 => match temp {
                TempRating::C60 => Some(15),
                TempRating::C75 => Some(20),
                TempRating::C90 => Some(25),
            },
            WireGauge::Awg10 => match temp {
                TempRating::C60 => Some(25),
                TempRating::C75 => Some(30),
                TempRating::C90 => Some(35),
            },
            WireGauge::Awg8 => match temp {
                TempRating::C60 => Some(35),
                TempRating::C75 => Some(40),
                TempRating::C90 => Some(45),
            },
            WireGauge::Awg6 => match temp {
                TempRating::C60 => Some(40),
                TempRating::C75 => Some(50),
                TempRating::C90 => Some(55),
            },
            WireGauge::Awg4 => match temp {
                TempRating::C60 => Some(55),
                TempRating::C75 => Some(65),
                TempRating::C90 => Some(75),
            },
            WireGauge::Awg3 => match temp {
                TempRating::C60 => Some(65),
                TempRating::C75 => Some(75),
                TempRating::C90 => Some(85),
            },
            WireGauge::Awg2 => match temp {
                TempRating::C60 => Some(75),
                TempRating::C75 => Some(90),
                TempRating::C90 => Some(100),
            },
            WireGauge::Awg1 => match temp {
                TempRating::C60 => Some(85),
                TempRating::C75 => Some(100),
                TempRating::C90 => Some(115),
            },
            WireGauge::Awg1_0 => match temp {
                TempRating::C60 => Some(100),
                TempRating::C75 => Some(120),
                TempRating::C90 => Some(135),
            },
            WireGauge::Awg2_0 => match temp {
                TempRating::C60 => Some(115),
                TempRating::C75 => Some(135),
                TempRating::C90 => Some(150),
            },
            WireGauge::Awg3_0 => match temp {
                TempRating::C60 => Some(130),
                TempRating::C75 => Some(155),
                TempRating::C90 => Some(175),
            },
            WireGauge::Awg4_0 => match temp {
                TempRating::C60 => Some(150),
                TempRating::C75 => Some(180),
                TempRating::C90 => Some(205),
            },
        },
    }
}

/// Looks up NEC 240.4(D) small-conductor overcurrent protection limits.
pub const fn table_240_4_d_ampacity(gauge: WireGauge, material: ConductorMaterial) -> Option<u32> {
    match material {
        ConductorMaterial::Copper => match gauge {
            WireGauge::Awg18 => Some(7),
            WireGauge::Awg16 => Some(10),
            WireGauge::Awg14 => Some(15),
            WireGauge::Awg12 => Some(20),
            WireGauge::Awg10 => Some(30),
            _ => None,
        },
        ConductorMaterial::Aluminum => match gauge {
            WireGauge::Awg12 => Some(15),
            WireGauge::Awg10 => Some(25),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    #[test]
    fn wiring_spec_max_breaker_amps_respects_cable_material_and_240_4_d() {
        let nm_12_cu = WiringSpec {
            wire_gauge: Some(WireGauge::Awg12),
            cable_type: Some(CableType::NmB),
            conductor_material: Some(ConductorMaterial::Copper),
            ..Default::default()
        };
        assert_eq!(nm_12_cu.max_breaker_amps(), Some(20));
        assert_eq!(nm_12_cu.exceeds_ampacity(20), None);
        assert_eq!(nm_12_cu.exceeds_ampacity(30), Some(20));

        let ser_2_al = WiringSpec {
            wire_gauge: Some(WireGauge::Awg2),
            cable_type: Some(CableType::Se),
            conductor_material: Some(ConductorMaterial::Aluminum),
            ..Default::default()
        };
        assert_eq!(ser_2_al.max_breaker_amps(), Some(90));
        assert_eq!(ser_2_al.exceeds_ampacity(100), Some(90));

        let missing_cable_type_4_cu = WiringSpec {
            wire_gauge: Some(WireGauge::Awg4),
            cable_type: None,
            conductor_material: None,
            ..Default::default()
        };
        assert_eq!(missing_cable_type_4_cu.max_breaker_amps(), Some(70));

        let invalid_14_al = WiringSpec {
            wire_gauge: Some(WireGauge::Awg14),
            cable_type: Some(CableType::NmB),
            conductor_material: Some(ConductorMaterial::Aluminum),
            ..Default::default()
        };
        assert_eq!(invalid_14_al.max_breaker_amps(), None);
    }

    #[test]
    fn table_310_16_has_expected_values_including_4_awg_90c_copper() {
        assert_eq!(
            table_310_16_ampacity(WireGauge::Awg4, ConductorMaterial::Copper, TempRating::C90),
            Some(95)
        );
        assert_eq!(
            table_310_16_ampacity(WireGauge::Awg2, ConductorMaterial::Aluminum, TempRating::C75),
            Some(90)
        );
    }

    #[test]
    fn wiring_enums_parse_and_display_consistently() {
        assert_eq!(WireGauge::from_str("1/0").unwrap(), WireGauge::Awg1_0);
        assert_eq!(WireGauge::Awg1_0.to_string(), "1/0");

        assert_eq!(CableType::from_str("nm-b").unwrap(), CableType::NmB);
        assert_eq!(CableType::from_str("se").unwrap(), CableType::Se);
        assert_eq!(CableType::Se.to_string(), "SER");

        assert_eq!(
            ConductorMaterial::from_str("ALUMINUM").unwrap(),
            ConductorMaterial::Aluminum
        );
        assert_eq!(ConductorMaterial::Aluminum.to_string(), "aluminum");
    }
}
