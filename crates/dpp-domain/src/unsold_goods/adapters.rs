//! The rules of `dpp-rules` that a caller asks about one commodity code.

/// The ESPR Annex VII heading a commodity code falls under, if any
/// (apparel & clothing accessories, or footwear). `None` means the code is
/// out of Annex VII's destruction-ban scope entirely. Delegates to
/// [`dpp_rules`].
#[must_use]
pub fn unsold_goods_annex_vii_heading(
    commodity_code: &str,
) -> Option<dpp_rules::unsold_goods::annex_vii::AnnexViiHeading> {
    dpp_rules::unsold_goods::annex_vii::annex_vii_heading(commodity_code)
}

/// Whether a disclosure line's CN category is filed at the depth Impl. Reg.
/// (EU) 2026/2 Art. 3 requires for it. Delegates to [`dpp_rules`].
#[must_use]
pub fn unsold_goods_cn_depth_is_correct(cn_category: &str) -> bool {
    dpp_rules::unsold_goods::disclosure::cn_depth_is_correct(cn_category)
}
