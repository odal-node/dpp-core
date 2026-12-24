//! The submodel template of every product group that has one.

use super::{
    aluminium, battery, construction, detergent, electronics, furniture, steel, textile, toy, tyre,
};
use crate::templates::SubmodelTemplate;

// ⚠️ COMPLIANCE-PIN PENDING (watchlist 🟠): every odal-node URN of these templates is a
// placeholder of ours, to be replaced when IDTA publishes a template.
pub(crate) fn submodel_templates() -> impl Iterator<Item = &'static SubmodelTemplate> {
    const TEMPLATES: &[SubmodelTemplate] = &[
        battery::TEMPLATE,
        textile::TEMPLATE,
        electronics::TEMPLATE,
        steel::TEMPLATE,
        construction::TEMPLATE,
        tyre::TEMPLATE,
        toy::TEMPLATE,
        aluminium::TEMPLATE,
        furniture::TEMPLATE,
        detergent::TEMPLATE,
    ];
    TEMPLATES.iter()
}
