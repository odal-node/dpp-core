//! [`PassportView`] — a filtered, serialisable view of a passport.

/// A filtered, serialisable view of a
/// [`Passport`](crate::passport::Passport).
///
/// Produced by [`redact_passport`](crate::access::redact_passport).
/// Serialises transparently to JSON — use this type wherever a consumer
/// should only see the fields of the classes they may read, a
/// [`DisclosureSet`](crate::disclosure::DisclosureSet).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(transparent)]
pub struct PassportView(pub serde_json::Value);

impl PassportView {
    /// Consume the view and return the underlying JSON value.
    pub fn into_value(self) -> serde_json::Value {
        self.0
    }
}
