//! What Regulation (EU) 2023/1542 has a battery's passport state before its first publish.

use chrono::{Datelike, NaiveDate};
use dpp_rules::batteries::battery_facts::BatteryFacts;
use dpp_rules::batteries::degradation::{Annex7ParameterSet, annex_vii_parameter_set_for};
use dpp_rules::batteries::passport_content::{
    EMPTY_SAYS_NONE, MissingFact, NEVER_FALSE, awaits_use, fields_not_applicable,
    mandatory_alternatives, mandatory_fields, undetermined_fields,
};
use dpp_rules::batteries::passport_scope::shown_to_owe_no_passport;
use dpp_rules::common::date::CalendarDate;

use super::{BatteryData, StateOfHealth};
use crate::field_error::FieldError;
use crate::product_group::content_rules::MandatoryContent;

/// # A field the guidance bars is refused too
///
/// The table also marks fields *not to be filled or displayed*: a data point
/// whose format an implementing act has not set, one that repeats another,
/// or one a category does not owe. A battery that states such a field, with
/// a value that is not `null` and not blank, is refused with one error at
/// the field, because a first publish fixes the content for good and a value
/// filed today cannot be the one the table will ask for. The answer is the
/// table's for this battery's category and facts, so `dueDiligenceUrl` is
/// refused only while its scheduled rule says it is not to be filled, and
/// is accepted from the date it is owed. Remove the field from the draft.
///
/// This too is asked only where a passport is owed. The guidance describes the passports
/// Art. 77(1) asks for, and no later list will ask a battery outside the article for the
/// field in another form, so a voluntary passport may state it.
///
/// # Scope
///
/// The three categories the source covers. A portable or SLI battery is **ungated** — the
/// Commission's guidance says nothing about them. That is a real hole and it is
/// deliberate; it closes when a source covering those categories exists.
impl MandatoryContent for BatteryData {
    /// Two fields carry the placing-on-market date: the passport's own, which every
    /// product group has, and the battery's, which shipped first and is in released
    /// schemas. They must not disagree — the date selects which law binds the product,
    /// so two answers is two different sets of obligations, and nothing downstream can
    /// tell which was meant.
    ///
    /// Not a duplicated *regulated* field: `placedOnMarketDate` is absent from the
    /// Commission's battery data-point guidance. It was added to drive the Art. 8 phase
    /// determination, so the passport's own date costs no Annex XIII coverage.
    fn placing_date_conflict(&self, placed_on_market: Option<NaiveDate>) -> Option<FieldError> {
        self.declared_placing_date(placed_on_market).err()
    }

    /// Whether Art. 77(1) can be shown **not** to reach this battery.
    ///
    /// [`shown_to_owe_no_passport`] names the gaps that show nothing: an unstated
    /// capacity and an unstated placing date. The content is then checked, and a missing
    /// date is itself a refusal there, because the content depends on it.
    ///
    /// 🚨 A publish does not run `validate`, so two placing dates that disagree can reach
    /// this. Taking either one would be an exemption obtained by the record disagreeing
    /// with itself, so it is none.
    fn owes_no_passport(&self, placed_on_market: Option<NaiveDate>) -> bool {
        let Ok(placed) = self.declared_placing_date(placed_on_market) else {
            return false;
        };
        shown_to_owe_no_passport(
            self.battery_type.wire_str(),
            self.rated_capacity_kwh,
            placed.map(|d| CalendarDate::new(d.year(), d.month() as u8, d.day() as u8)),
        )
    }

    /// Some obligations turn on facts about the battery rather than on its category alone:
    /// whether `dueDiligenceUrl` is owed turns on the placing-on-market date and, from 18 August
    /// 2028, on the operator's Art. 47 declaration, and the state of health and the use history are
    /// owed once the battery is used. A fact an obligation
    /// needs and does not have is **one** refusal, naming every field waiting on it.
    ///
    /// Two placing dates that disagree are refused for that alone, because neither can be
    /// the one a determination uses.
    fn content_errors(&self, placed_on_market: Option<NaiveDate>) -> Vec<FieldError> {
        let facts = match self.content_facts(placed_on_market) {
            Ok(facts) => facts,
            Err(disagreement) => return vec![disagreement],
        };
        let placed = placed_on_market.or(self.placed_on_market_date);
        let Ok(value) = serde_json::to_value(self) else {
            return Vec::new();
        };
        let battery_type = self.battery_type.wire_str();

        // A key present but null is absent: `skip_serializing_if` means a `None`
        // never reaches the wire, so an explicit null came from somewhere else
        // and carries no value either way. A dotted name is a member of an
        // object, absent when the object or the member is. Text that is only
        // whitespace states nothing, so it is absent too, for every path, and so is an
        // empty list, but for the two that say "none" with one.
        let absent = |path: &str| {
            path.split('.')
                .try_fold(&value, |at, key| at.get(key))
                .is_none_or(|v| {
                    v.is_null()
                        || v.as_str().is_some_and(|text| text.trim().is_empty())
                        || (v.as_array().is_some_and(Vec::is_empty)
                            && !EMPTY_SAYS_NONE.contains(&path))
                })
        };
        // Why a field a new battery can leave without a value is asked of this one.
        let use_shown = |field: &str| {
            if !awaits_use(field) {
                return String::new();
            }
            let signs = self.signs_of_use(placed);
            format!(
                ". A new battery can leave it without a value, and this passport shows a use: {}",
                quoted(&signs)
            )
        };
        let waiting = waiting_fields(battery_type, facts);
        let asked_for = |field: &str| waiting.iter().any(|(fact, _)| fact.field() == field);
        let mut errors: Vec<FieldError> = mandatory_fields(battery_type, facts)
            .filter(|f| absent(f) && !asked_for(f))
            .map(|f| FieldError {
                field: format!("/productGroupData/{}", f.replace('.', "/")),
                message: format!(
                    "'{f}' is mandatory for a '{battery_type}' battery and is absent or blank; \
                     a passport omitting it does not carry the content the Battery \
                     Regulation requires of this category{}",
                    use_shown(f)
                ),
            })
            .collect();

        // A point several fields can meet is met by any one of them. The refusal names
        // every alternative and sits at the first, which is where a form would put it.
        for group in mandatory_alternatives(battery_type, facts) {
            if group.iter().all(|f| absent(f)) {
                errors.push(FieldError {
                    field: format!("/productGroupData/{}", group[0].replace('.', "/")),
                    message: format!(
                        "one of {} is mandatory for a '{battery_type}' battery and none is \
                         stated or all are blank{}",
                        quoted(group),
                        use_shown(group[0])
                    ),
                });
            }
        }

        // The other half of the table: a field the guidance bars for this battery. It is a
        // top-level key or a member of one, and a key with no value states nothing.
        let keys: Vec<String> = value
            .as_object()
            .into_iter()
            .flatten()
            .flat_map(|(key, member)| {
                let members = member.as_object().into_iter().flat_map(|map| map.keys());
                let members = members.map(move |name| format!("{key}.{name}"));
                std::iter::once(key.clone()).chain(members)
            })
            .filter(|key| !absent(key))
            .collect();
        let present: Vec<&str> = keys.iter().map(String::as_str).collect();
        errors.extend(
            fields_not_applicable(&present, battery_type, facts).map(|f| FieldError {
                field: format!("/productGroupData/{}", f.replace('.', "/")),
                message: format!(
                    "'{f}' is not to be filled for a '{battery_type}' battery on the \
                     Commission's data-point guidance, because its format is not yet set, \
                     it repeats another data point, or this category does not owe it; \
                     remove it from the draft before publishing"
                ),
            }),
        );

        // The table has a row for each value and none for the list they are in, so an empty list of
        // the other category would pass it.
        if self.has_the_health_list_of_another_category() {
            errors.push(FieldError {
                field: "/productGroupData/stateOfHealth/parameterSet".to_owned(),
                message: format!(
                    "'stateOfHealth' has the list Annex VII Part A gives another category than a \
                     '{battery_type}' battery; state the list of this category, or leave the state \
                     of health out while the battery is new"
                ),
            });
        }

        for field in NEVER_FALSE.iter().filter(|field| value[**field] == false) {
            errors.push(FieldError {
                field: format!("/productGroupData/{field}"),
                message: format!(
                    "'{field}' is false, which says that a requirement of Regulation (EU) \
                     2023/1542 is not met, and no battery is exempt from it"
                ),
            });
        }

        errors.extend(waiting.into_iter().map(|(fact, fields)| {
            let (path, what) = match fact {
                MissingFact::PlacingDate => (
                    "/placedOnMarketDate".to_owned(),
                    "the date this battery was placed on the market or put into service \
                     (on the passport, or as productGroupData.placedOnMarketDate)",
                ),
                MissingFact::OperatorScope => (
                    format!("/productGroupData/{}", fact.field()),
                    "the operator's declaration against Regulation (EU) 2023/1542 Art. 47, \
                     first paragraph ('subject' or 'belowTurnoverThreshold')",
                ),
                MissingFact::Status => (
                    format!("/productGroupData/{}", fact.field()),
                    "the status of this battery ('original' for a new one)",
                ),
            };
            FieldError {
                field: path,
                message: format!(
                    "{what} is absent, and whether a '{battery_type}' battery owes {} turns \
                     on it; a battery passport is not published until the facts its \
                     obligations depend on are stated",
                    quoted(&fields)
                ),
            }
        }));
        errors
    }
}

impl BatteryData {
    /// Whether the state of health is the list Annex VII Part A gives another category.
    fn has_the_health_list_of_another_category(&self) -> bool {
        let owed = annex_vii_parameter_set_for(self.battery_type.wire_str());
        matches!(
            (self.state_of_health.as_deref(), owed),
            (
                Some(StateOfHealth::ElectricVehicle { .. }),
                Some(Annex7ParameterSet::StationaryOrLmt)
            ) | (
                Some(StateOfHealth::StationaryOrLmt { .. }),
                Some(Annex7ParameterSet::ElectricVehicle)
            )
        )
    }
}

/// Each fact an obligation needs and does not have, with the fields that wait on it.
fn waiting_fields(
    battery_type: &str,
    facts: BatteryFacts,
) -> Vec<(MissingFact, Vec<&'static str>)> {
    let mut waiting: Vec<(MissingFact, Vec<&str>)> = Vec::new();
    for (field, fact) in undetermined_fields(battery_type, facts) {
        match waiting.iter_mut().find(|(f, _)| *f == fact) {
            Some((_, fields)) => fields.push(field),
            None => waiting.push((fact, vec![field])),
        }
    }
    waiting
}

/// The names in quotes, with commas between them.
fn quoted(names: &[&str]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("'{name}'")).collect();
    names.join(", ")
}
