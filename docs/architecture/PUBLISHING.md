# Publish a passport, step by step

The order in which a host takes product data to a signed passport, which call does each
step, and what that step refuses. The example below is compiled and run by the test suite.
`just demo` shows the same steps for every product group through the compiled plugins, and
`just demo battery` for one.

"The host" is your application: the library stores nothing, serves nothing and makes no
network call.

---

## 1. The steps

| | Step | Call | What it refuses or leaves open |
|---|---|---|---|
| 1 | Read the data | `serde_json` for new data, `Passport::from_stored` for a stored document | A field in a shape the type does not accept. `from_stored` also upcasts older product data ([PERSISTED-SHAPES.md](PERSISTED-SHAPES.md)) |
| 2 | Check it, on every write | `validate_passport` | Every failure at once: the record's own rules, the schema of the product group, cross-field rules, and a field able to hold personal data without a statement about it |
| 3 | Assess it | `ComplianceRegistry::compute`, `gate_determination`, `Passport::attach_compliance_result` | A verdict where no act in force allows one: the gate makes it `NotAssessed`. Attaching binds the result to the data it was computed over |
| 4 | Say how long it is kept | `InstrumentCatalog::retention_for`, then `Passport::retention_until` | **The library does not set this field.** The call returns the years and whether the figure is read from an adopted act or assumed |
| 5 | Build the label | `build_qr_url`, then `Passport::qr_code_url` | A value GS1 would reject. `None` for a product with no GTIN: an identification link or a DID is a carrier of its own |
| 6 | Publish | `Passport::transition_to(PassportStatus::Published)` | See §3. **It does not sign** |
| 7 | Make the views | `redact_passport`, once per set of classes your readers have (`ProductGroup::classes_for`) | Every field outside the set, what the compliance result says about such a field, the lints, and every signature |
| 8 | Sign each view | `IdentityPort::sign_passport`, or `jws::signer::sign` | A revoked or replaced key |
| 9 | Seal, if you have a provider | `SealPort` | The shipped `GhostSeal` returns a placeholder and says so |
| 10 | Register | `RegistrationRequest::from_published_passport`, `RegistrySyncPort::register` | Missing identifiers, all at once. The registry accepts first and judges later, so an acknowledgement is not a registration |
| 11 | Lodge the back-up copy | `BackupCopyPort` | The shipped `GhostBackup` stores nothing and says so |

Steps 4 and 5 come before step 6 because publishing fixes the content, and the signatures
cover it. For the same reason, a host that hands passports out as an Asset Administration Shell
builds one before step 6: a passport can hold a text that
[no AAS document can](../../crates/dpp-aas/README.md#when-an-export-is-refused).

---

## 2. Steps 1 to 8 in code

```rust
use dpp_crypto::jws::{canonicalize, signer, verifier::verify_jws_with_payload};
use dpp_crypto::keystore::KeyBackend;
use dpp_digital_link::build_qr_url;
use dpp_domain::access::redact_passport;
use dpp_domain::compliance::gate_determination;
use dpp_domain::passthrough::PassthroughRegistry;
use dpp_domain::ports::compliance::ComplianceRegistry;
use dpp_domain::{DisclosureSet, InstrumentCatalog, Passport, PassportStatus, validate_passport};
use serde_json::json;

fn publish(keys: &dyn KeyBackend, key_id: &str) -> Result<Passport, Box<dyn std::error::Error>> {
    // 1. Read. A new passport is a draft.
    let mut passport: Passport = serde_json::from_value(json!({
        "id": "0190a000-0000-7000-8000-000000000001",
        "productName": "Linen shirt",
        "productGroup": "textile",
        "schemaVersion": "1.4.0",
        "manufacturer": { "name": "Example GmbH", "address": "Example Str. 1, 10115 Berlin", "country": "DE" },
        "materials": [],
        "status": "draft",
        "createdAt": "2026-12-24T08:00:00Z",
        "updatedAt": "2026-12-24T08:00:00Z",
        "productGroupData": {
            "productGroup": "textile",
            "productIdentifier": { "scheme": "gs1", "gtin": "09506000134352" },
            "fibreComposition": [{ "fibre": "linen", "pct": 100.0 }],
            "countryOfOrigin": "PT",
            "careInstructions": "Wash at 40 degrees",
            "chemicalComplianceStandard": "REACH"
        }
    }))?;

    // 2. Check, here and on every later write.
    validate_passport(&passport)?;

    // 3. Assess. The registry shipped with the library computes nothing. A host puts one
    //    here that runs the product group plugins.
    let acts = InstrumentCatalog::new();
    let group = passport.product_group.catalog_key().to_owned();
    let data = passport.product_group_data.clone().ok_or("no product data")?;
    let mut result =
        PassthroughRegistry::new().compute(&group, &data, passport.placed_on_market_date)?;
    let in_force = !acts.determinable_for(&group).is_empty();
    result.compliance_status = gate_determination(in_force, result.compliance_status);
    passport.attach_compliance_result(result)?;

    // 4. Say how long it is kept: the longest period of the acts that reach the group.
    if let Some((years, _basis)) = acts.retention_for(&group) {
        let days = chrono::Duration::days(365 * i64::from(years) + i64::from(years.div_ceil(4)));
        passport.retention_until = Some(chrono::Utc::now() + days);
    }

    // 5. Build the label.
    passport.qr_code_url = build_qr_url("https://dpp.example.com", &passport)?;

    // 6. Publish. The content is fixed from here on.
    passport.transition_to(PassportStatus::Published)?;

    // 7. and 8. Make the public view and sign it. Repeat for each set you serve, and
    //    for the whole passport.
    let kid = keys.public_key(key_id).ok_or("no key")?.thumbprint_uri()?;
    let view = serde_json::to_value(redact_passport(&passport, DisclosureSet::PUBLIC))?;
    let signature = signer::sign(keys, key_id, &view, &kid)?;
    passport.public_jws_signature = Some(signature.clone());

    // What a reader does: the signature has to be good, and has to cover this view.
    let signed = verify_jws_with_payload(&signature, &keys.load_key(key_id)?.public_key())?;
    assert_eq!(signed, canonicalize(&view)?);
    Ok(passport)
}
# fn main() -> Result<(), Box<dyn std::error::Error>> {
#     let keys = dpp_crypto::keystore::MemoryKeyStore::new();
#     keys.generate_key("issuer")?;
#     let passport = publish(&keys, "issuer")?;
#     assert_eq!(passport.status, PassportStatus::Published);
#     assert!(passport.public_jws_signature.is_some() && passport.retention_until.is_some());
#     Ok(())
# }
```

`keys` is a `KeyStore`, the encrypted file, or a backend of your own. A `kid` in a published passport is the DID URL of the key, so that a reader finds it in the
issuer's `did:web` document. `LocalIdentityService` in `dpp-vc` writes it. The example uses
the thumbprint alone to stay short. [IDENTITY.md](IDENTITY.md) has both.

---

## 3. What the first publish checks

`transition_to` runs these on the first `draft` to `active` transition, and nothing skips
them. Each can be asked before, without changing the passport.

| Check | Ask it before with |
|---|---|
| This build read the whole document | `check_nothing_left_out` |
| `productGroup` is the group of `productGroupData` | `Passport::validate` |
| The data conforms to the schema version the passport declares | `check_declared_schema` |
| The content its act requires is stated, and nothing the act says not to fill. Batteries only today: no other act in force lists its content | `check_mandatory_content` |
| The assessment, if there is one, was computed over this data | `check_compliance_binding` |

It then sets `retentionLocked`, `publishedAt`, `updatedAt` and the status.

A suspended passport that is published again is not judged on its content a second time, so a
later change of the requirements cannot strand it.

---

## 4. Serve the bytes you signed

A signature covers one exact view. Keep each view as it was signed, and serve that with its
signature. Do not build the view again from the stored record: some fields may change after
publication (`RETENTION_MUTABLE_FIELDS` lists them), and a view with one new value in it no
longer matches its signature. The same goes for a view with something less in it, and a newer
version of this library may leave out more than the one that made the signed view.

| Signature | Covers | For |
|---|---|---|
| `publicJwsSignature` | The public view | Everybody |
| `disclosureSignatures` | One view for each set of disclosure classes | The reader with that right |
| `jwsSignature` | The whole passport | The host's own proof, and the seal. It verifies against no redacted view |

`redact_passport` removes all of them, because each embeds the whole text it covers. The host
attaches the one that belongs to the view it serves.

---

## 5. After publication

| What happens | What to do |
|---|---|
| The content changes | Issue a new passport whose `supersedes_id` names this one, with the next `version`, and move this one to `superseded`. Set its `carrier_serial` to what `effective_carrier_serial` gives for this one, or the printed label does not find it. Keep the replaced version through `ArchivedVersionPort` |
| A recall or a dispute | `suspended`, and `active` again when it is over |
| The product changes hands | `TransferChain` for the record, `RegistrySyncPort::notify_transfer` for the registry. A passport that names its `responsible_operator` goes on naming the old one: issue a new version, as above |
| A battery gets a second life | A new passport that names its predecessors in `derived_from` ([PRODUCT-LINEAGE.md](PRODUCT-LINEAGE.md)) |
| The product is recycled, destroyed or lost | `deactivated`, with the reason in an end-of-life event (`dpp_domain::eol`) |
| The signing key is changed | Nothing: a rotated key stays in the DID document |
| The signing key is stolen | `KeyStore::revoke_and_rotate`. Every passport the key signed stops verifying until it is published again as a new version ([IDENTITY.md §2](IDENTITY.md#the-fetch-contract)) |
