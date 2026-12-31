//! The facts the publish gate reads about one battery, from what a caller holds
//! before a `Passport` exists.
//!
//! A `Passport` builds these facts for its own gate, and a caller that checks a
//! battery before it is a passport asks the same question through the same rule.
//! Neither restates the other, so the two cannot drift apart.

use chrono::{Datelike, NaiveDate};
use dpp_rules::batteries::battery_facts::BatteryFacts;
use dpp_rules::batteries::battery_use::{BatteryUse, SIGNS_OF_USE};
use dpp_rules::batteries::due_diligence::DueDiligenceSecondLife;
use dpp_rules::common::date::CalendarDate;
use serde_json::Value;

use super::{BatteryData, BatteryStatus};
use crate::field_error::FieldError;

impl BatteryData {
    /// The facts about this battery that the publish gate reads.
    ///
    /// `placed_on_market` is the placing date the caller holds outside the
    /// battery data: on a passport, the envelope's `placedOnMarketDate`. The
    /// battery's own `placedOnMarketDate` is read as well, and the two must
    /// agree, because the date selects the law that governs the battery. A
    /// caller holding no date outside the battery passes `None`.
    ///
    /// The second-life limb is read from `batteryStatus`. A battery that is
    /// repurposed, re-used or remanufactured is taken to have been on the market
    /// before that operation, which is the condition Art. 47's second paragraph
    /// sets. Every other status, and an unstated one, takes no limb.
    ///
    /// The battery is new when its status is `original` and nothing in its data shows a use.
    ///
    /// # Errors
    ///
    /// The refusal for two placing dates that differ, which the gate gives too.
    pub fn content_facts(
        &self,
        placed_on_market: Option<NaiveDate>,
    ) -> Result<BatteryFacts, FieldError> {
        let placed = self.declared_placing_date(placed_on_market)?;
        let used = !self.signs_of_use(placed).is_empty();
        let second_life = match self.battery_status.map(|status| status.value()) {
            Some(
                BatteryStatus::Repurposed | BatteryStatus::ReUsed | BatteryStatus::Remanufactured,
            ) => DueDiligenceSecondLife::PlacedBeforeOperations,
            _ => DueDiligenceSecondLife::None,
        };
        Ok(BatteryFacts {
            placed_on_market: placed
                .map(|d| CalendarDate::new(d.year(), d.month() as u8, d.day() as u8)),
            second_life,
            operator_scope: self.due_diligence_operator_scope.map(Into::into),
            battery_use: BatteryUse::shown(self.battery_status.is_some(), used),
        })
    }

    /// The fields that show this battery has been used: a status only a used battery gets, a
    /// recorded use, or a date of putting into service that is not the placing date.
    pub(super) fn signs_of_use(&self, placed: Option<NaiveDate>) -> Vec<&'static str> {
        let mut signs = Vec::new();
        let status = self.battery_status.map(|status| status.value());
        if status.is_some_and(|status| status != BatteryStatus::Original) {
            signs.push("batteryStatus");
        }
        let data = serde_json::to_value(self).unwrap_or_default();
        signs.extend(SIGNS_OF_USE.iter().filter(|path| {
            let path: Vec<&str> = path.split('.').collect();
            states_something(&data, &path)
        }));
        let put_into_service = self
            .expected_lifetime
            .as_ref()
            .and_then(|lifetime| lifetime.put_into_service_date);
        if let (Some(service), Some(placed)) = (put_into_service, placed)
            && service != placed
        {
            signs.push("expectedLifetime.putIntoServiceDate");
        }
        signs
    }

    /// The placing date a determination may use: whichever of `placed_on_market`
    /// and the battery's own was given, or the disagreement when both were given
    /// and differ, since neither can then be trusted to be the one meant.
    pub(crate) fn declared_placing_date(
        &self,
        placed_on_market: Option<NaiveDate>,
    ) -> Result<Option<NaiveDate>, FieldError> {
        match (placed_on_market, self.placed_on_market_date) {
            (Some(envelope), Some(product_group)) if envelope != product_group => {
                Err(placing_date_disagreement(envelope, product_group))
            }
            (envelope, product_group) => Ok(envelope.or(product_group)),
        }
    }
}

/// Whether `path` leads to a count above zero, or to a text. A list on the way is searched whole.
fn states_something(at: &Value, path: &[&str]) -> bool {
    match (at, path) {
        (Value::Array(items), _) => items.iter().any(|item| states_something(item, path)),
        (_, [key, rest @ ..]) => at
            .get(key)
            .is_some_and(|member| states_something(member, rest)),
        (Value::Object(members), []) => members.values().any(|value| states_something(value, &[])),
        (Value::Number(count), []) => count.as_f64().is_some_and(|count| count > 0.0),
        (Value::String(text), []) => !text.trim().is_empty(),
        _ => false,
    }
}

/// The refusal for a record carrying two different placing dates: one home for
/// the sentence, because the validation and the publish gate both give it.
fn placing_date_disagreement(envelope: NaiveDate, product_group: NaiveDate) -> FieldError {
    FieldError {
        field: "/productGroupData/placedOnMarketDate".to_owned(),
        message: format!(
            "placed_on_market_date disagrees with the passport's own \
             ({product_group} vs {envelope}); the date fixes which law governs \
             this battery, so it cannot have two values"
        ),
    }
}
