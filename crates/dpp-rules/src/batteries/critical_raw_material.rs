//! The critical raw materials a battery can state, and the Commission's code for each. The list is
//! the one of Annex II to Regulation (EU) 2024/1252.

/// One critical raw material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CriticalRawMaterialCode {
    /// The code on the European Commission's critical-raw-material list.
    pub code: &'static str,
    /// Its English name on that list.
    pub name: &'static str,
    /// Other spellings of the same name.
    pub also_written: &'static [&'static str],
}

const fn listed(code: &'static str, name: &'static str) -> CriticalRawMaterialCode {
    CriticalRawMaterialCode {
        code,
        name,
        also_written: &[],
    }
}

/// The list of release 2.0.0 of the *DPP Registry – Semantic Data Artifacts* (17 December 2026),
/// `critical-raw-material.ttl`, in its order. Its `none` is not here, because a passport says that
/// with an empty list.
///
/// A list that stored passports are checked against only grows: a code that is taken out of the
/// Commission's list stays here.
pub const CRITICAL_RAW_MATERIALS: &[CriticalRawMaterialCode] = &[
    listed("antimony", "Antimony"),
    listed("arsenic", "Arsenic"),
    listed("bauxiteAluminaAluminium", "Bauxite/alumina/aluminium"),
    CriticalRawMaterialCode {
        code: "baryte",
        name: "Baryte",
        also_written: &["barite"],
    },
    listed("beryllium", "Beryllium"),
    listed("bismuth", "Bismuth"),
    listed("boron", "Boron"),
    listed("cobalt", "Cobalt"),
    listed("cokingCoal", "Coking coal"),
    listed("copper", "Copper"),
    listed("feldspar", "Feldspar"),
    listed("fluorspar", "Fluorspar"),
    listed("gallium", "Gallium"),
    listed("germanium", "Germanium"),
    listed("hafnium", "Hafnium"),
    listed("helium", "Helium"),
    listed("heavyRareEarthElements", "Heavy rare earth elements"),
    listed("lightRareEarthElements", "Light rare earth elements"),
    listed("lithium", "Lithium"),
    listed("magnesium", "Magnesium"),
    listed("manganese", "Manganese"),
    // The list has one graphite, and the material it means is the natural one.
    CriticalRawMaterialCode {
        code: "graphite",
        name: "Graphite",
        also_written: &["natural graphite"],
    },
    CriticalRawMaterialCode {
        code: "nickelBatteryGrade",
        name: "Nickel – battery grade",
        also_written: &["nickel - battery grade", "battery-grade nickel"],
    },
    listed("niobium", "Niobium"),
    listed("phosphateRock", "Phosphate rock"),
    listed("phosphorus", "Phosphorus"),
    CriticalRawMaterialCode {
        code: "platinumGroupMetals",
        name: "Platinum group metals",
        also_written: &["platinum-group metals"],
    },
    listed("scandium", "Scandium"),
    listed("siliconMetal", "Silicon metal"),
    listed("strontium", "Strontium"),
    listed("tantalum", "Tantalum"),
    listed("titaniumMetal", "Titanium metal"),
    listed("tungsten", "Tungsten"),
    listed("vanadium", "Vanadium"),
];

/// The critical raw material `name` is the code or the English name of, letter case and
/// surrounding blanks aside.
///
/// A name is never taken for a material that means something else: plain `nickel` is not
/// battery-grade nickel, and `rare earth elements` is neither the heavy nor the light ones.
#[must_use]
pub fn critical_raw_material(name: &str) -> Option<&'static CriticalRawMaterialCode> {
    let name = name.trim();
    CRITICAL_RAW_MATERIALS.iter().find(|material| {
        [material.code, material.name]
            .iter()
            .chain(material.also_written)
            .any(|written| written.eq_ignore_ascii_case(name))
    })
}
