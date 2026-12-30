//! The Multikey spelling of a public key, against keys that others wrote both ways.

use serde_json::{Value, json};

use super::super::algorithm::KeyAlgorithm;
use super::super::public_key::PublicKey;

/// Keys as a Multikey and as a JWK, from the test vectors of the `did:key`
/// specification (<https://github.com/w3c-ccg/did-key-spec>, `test-vectors/` at
/// `1b4f72d`), the ones that carry both.
fn vectors() -> Vec<(&'static str, KeyAlgorithm, Value)> {
    vec![
        (
            "z6MkwYMhwTvsq376YBAcJHy3vyRWzBgn5vKfVqqDCgm7XVKU",
            KeyAlgorithm::Ed25519,
            json!({"kty": "OKP", "crv": "Ed25519", "x": "_eT7oDCtAC98L31MMx9J0T-w7HR-zuvsY08f9MvKne8"}),
        ),
        (
            "zDnaerx9CtbPJ1q36T5Ln5wYt3MQYeGRG5ehnPAmxcf5mDZpv",
            KeyAlgorithm::EcdsaP256,
            json!({"kty": "EC", "crv": "P-256", "x": "igrFmi0whuihKnj9R3Om1SoMph72wUGeFaBbzG2vzns", "y": "efsX5b10x8yjyrj4ny3pGfLcY7Xby1KzgqOdqnsrJIM"}),
        ),
        (
            "zDnaerDaTF5BXEavCrfRZEk316dpbLsfPDZ3WJ5hRTPFU2169",
            KeyAlgorithm::EcdsaP256,
            json!({"kty": "EC", "crv": "P-256", "x": "fyNYMN0976ci7xqiSdag3buk-ZCwgXU4kz9XNkBlNUI", "y": "hW2ojTNfH7Jbi8--CJUo3OCbH3y5n91g-IMA9MLMbTU"}),
        ),
        (
            "z82Lm1MpAkeJcix9K8TMiLd5NMAhnwkjjCBeWHXyu3U4oT2MVJJKXkcVBgjGhnLBn2Kaau9",
            KeyAlgorithm::EcdsaP384,
            json!({"kty": "EC", "crv": "P-384", "x": "lInTxl8fjLKp_UCrxI0WDklahi-7-_6JbtiHjiRvMvhedhKVdHBfi2HCY8t_QJyc", "y": "y6N1IC-2mXxHreETBW7K3mBcw0qGr3CWHCs-yl09yCQRLcyfGv7XhqAngHOu51Zv"}),
        ),
        (
            "z82LkvCwHNreneWpsgPEbV3gu1C6NFJEBg4srfJ5gdxEsMGRJUz2sG9FE42shbn2xkZJh54",
            KeyAlgorithm::EcdsaP384,
            json!({"kty": "EC", "crv": "P-384", "x": "CA-iNoHDg1lL8pvX3d1uvExzVfCz7Rn6tW781Ub8K5MrDf2IMPyL0RTDiaLHC1JT", "y": "Kpnrn8DkXUD3ge4mFxi-DKr0DYO2KuJdwNBrhzLRtfMa3WFMZBiPKUPfJj8dYNl_"}),
        ),
        (
            "z2J9gaYxrKVpdoG9A4gRnmpnRCcxU6agDtFVVBVdn1JedouoZN7SzcyREXXzWgt3gGiwpoHq7K68X4m32D8HgzG8wv3sY5j7",
            KeyAlgorithm::EcdsaP521,
            json!({"kty": "EC", "crv": "P-521", "x": "ASUHPMyichQ0QbHZ9ofNx_l4y7luncn5feKLo3OpJ2nSbZoC7mffolj5uy7s6KSKXFmnNWxGJ42IOrjZ47qqwqyS", "y": "AW9ziIC4ZQQVSNmLlp59yYKrjRY0_VqO-GOIYQ9tYpPraBKUloEId6cI_vynCzlZWZtWpgOM3HPhYEgawQ703RjC"}),
        ),
        (
            "z2J9gcGdb2nEyMDmzQYv2QZQcM1vXktvy1Pw4MduSWxGabLZ9XESSWLQgbuPhwnXN7zP7HpTzWqrMTzaY5zWe6hpzJ2jnw4f",
            KeyAlgorithm::EcdsaP521,
            json!({"kty": "EC", "crv": "P-521", "x": "AQgyFy6EwH3_u_KXPw8aTXTY7WSVytmbuJeFpq4U6LipxtSmBJe_jjRzms9qubnwm_fGoHMQlvQ1vzS2YLusR2V0", "y": "Ab06MCcgoG7dM2I-VppdLV1k3lDoeHMvyYqHVfP05Ep2O7Zu0Qwd6IVzfZi9K0KMDud22wdnGUpUtFukZo0EeO15"}),
        ),
    ]
}

#[test]
fn both_spellings_of_a_key_are_one_key() {
    let vectors = vectors();
    for algorithm in [
        KeyAlgorithm::Ed25519,
        KeyAlgorithm::EcdsaP256,
        KeyAlgorithm::EcdsaP384,
        KeyAlgorithm::EcdsaP521,
    ] {
        assert!(vectors.iter().any(|(_, a, _)| *a == algorithm));
    }
    for (multikey, algorithm, jwk) in vectors {
        let key = PublicKey::from_multikey(multikey).expect("a published key");
        assert_eq!(key.algorithm(), algorithm, "{multikey}");
        assert_eq!(Some(&key), PublicKey::from_jwk(&jwk).as_ref(), "{multikey}");
        assert_eq!(key.multikey(), multikey);
    }
}

/// Bytes as a Multikey, whatever they are.
fn written(bytes: &[u8]) -> String {
    format!("z{}", bs58::encode(bytes).into_string())
}

#[test]
fn a_text_that_is_not_a_key_of_a_known_type_is_refused() {
    let (good, _, _) = vectors().remove(0);
    let ed25519 = bs58::decode(&good[1..]).into_vec().expect("base58");
    assert_eq!(written(&ed25519), good, "the control");

    // secp256k1, a key type with a Multikey and without an algorithm here. From the
    // `did:key` specification.
    let secp256k1 = "zQ3shokFTS3brHcDQrn82RUDfCZESWL1ZdCEJwekUDPQiYBme";
    let uncompressed = {
        let key = PublicKey::from_multikey(vectors()[1].0).expect("a P-256 key");
        written(&[&[0x80, 0x24], key.as_bytes()].concat())
    };
    for (why, text) in [
        ("empty", String::new()),
        ("no base", good[1..].to_owned()),
        ("another base", good.replacen('z', "u", 1)),
        ("not base58", good.replacen('M', "0", 1)),
        ("nothing after the base", "z".to_owned()),
        ("one byte short", written(&ed25519[..33])),
        ("one byte long", written(&[&ed25519[..], &[0]].concat())),
        ("an unknown key type", secp256k1.to_owned()),
        ("a point that is not compressed", uncompressed),
        ("too long to be a key", format!("z{}", "1".repeat(200_000))),
    ] {
        assert_eq!(PublicKey::from_multikey(&text), None, "{why}");
    }
}
