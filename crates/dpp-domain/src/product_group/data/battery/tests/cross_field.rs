//! Recycled content declared for a metal the chemistry does not hold.

use super::super::{BatteryChemistries, BatteryChemistry, BatteryData};
use crate::product_group::ProductGroupData;

/// A share of one metal, set on a battery.
type Declare = fn(&mut BatteryData, f64);

const METALS: [(&str, Declare); 4] = [
    ("/recycledContentCobaltPct", |b, pct| {
        b.recycled_content_cobalt_pct = Some(pct);
    }),
    ("/recycledContentLithiumPct", |b, pct| {
        b.recycled_content_lithium_pct = Some(pct);
    }),
    ("/recycledContentNickelPct", |b, pct| {
        b.recycled_content_nickel_pct = Some(pct);
    }),
    ("/recycledContentLeadPct", |b, pct| {
        b.recycled_content_lead_pct = Some(pct);
    }),
];

#[test]
fn each_metal_the_chemistry_does_not_hold_is_refused_at_its_own_field() {
    for (chemistry, held) in [
        (BatteryChemistry::Lfp, "/recycledContentLithiumPct"),
        (BatteryChemistry::LeadAcid, "/recycledContentLeadPct"),
    ] {
        for (field, declare) in METALS {
            let mut battery = BatteryData {
                battery_chemistry: BatteryChemistries::new(vec![chemistry.clone()])
                    .expect("one chemistry"),
                ..crate::test_support::sample_battery_data()
            };
            declare(&mut battery, 5.0);
            let refused: Vec<String> = ProductGroupData::Battery(Box::new(battery))
                .cross_field_errors()
                .into_iter()
                .map(|e| e.field)
                .collect();
            let expected: &[&str] = if field == held { &[] } else { &[field] };
            assert_eq!(refused, expected, "{chemistry:?}");
        }
    }
}
