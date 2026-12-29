package io.odalnode.oracle

import com.nimbusds.jose.JWSVerifier
import com.nimbusds.jose.crypto.ECDSAVerifier
import com.nimbusds.jose.crypto.Ed25519Verifier
import com.nimbusds.jose.jwk.Curve
import com.nimbusds.jose.jwk.ECKey
import com.nimbusds.jose.jwk.OctetKeyPair
import com.nimbusds.jose.jwk.gen.OctetKeyPairGenerator
import com.nimbusds.jwt.SignedJWT
import eu.europa.ec.eudi.sdjwt.ChallengePredicate
import eu.europa.ec.eudi.sdjwt.KeyBindingVerifier
import eu.europa.ec.eudi.sdjwt.NimbusSdJwtOps
import eu.europa.ec.eudi.sdjwt.SdJwt
import eu.europa.ec.eudi.sdjwt.SdJwtRecreateClaimsOps
import eu.europa.ec.eudi.sdjwt.SdJwtVerificationException
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import java.io.File
import java.math.BigDecimal
import kotlin.system.exitProcess
import kotlin.time.Duration.Companion.seconds
import kotlin.time.ExperimentalTime
import kotlin.time.Instant

/**
 * Judge the SD-JWTs this workspace emits with the EU digital identity wallet's
 * Kotlin SD-JWT library, which shares no code, author or crypto stack with this
 * crate or with the TypeScript library the first oracle uses.
 *
 * Reads the same `corpus.json` as `.github/oracle/sdjwt/judge.mjs`. Every check is
 * the library's or Nimbus's own; the judge holds no cryptography. Ed25519 is
 * verified by Nimbus's `Ed25519Verifier`, which runs on Tink: a third
 * implementation of the signature, besides OpenSSL and `ed25519-dalek`.
 */

/** What the library made of a token. */
sealed interface Outcome {
    data class Accepted(val claims: JsonObject) : Outcome
    data class Refused(val why: String) : Outcome
}

/** Nimbus's Ed25519 verifier for the public key in `jwk`. */
fun ed25519(jwk: OctetKeyPair): JWSVerifier = Ed25519Verifier(jwk.toPublicJWK())

private val json = Json { isLenient = false }

/** RFC 9901 Appendix A.5, verbatim: the key that validates the Issuer signatures. */
private const val RFC_ISSUER_KEY =
    """{"kty":"EC","crv":"P-256","x":"b28d4MwZMjw8-00CG4xfnn9SLMVMM19SlqZpVb_uNtQ","y":"Xv5zWwuoaTgdS6hV43yI6gBwTnjukmFQQnJ_kCxzqk8"}"""

private fun describe(e: Throwable): String = when (e) {
    is SdJwtVerificationException -> e.reason.let { it::class.simpleName ?: it.toString() }
    else -> "${e::class.simpleName}: ${e.message}".take(160)
}

/** The claims clause 7.1 step 3 recreates from a verified SD-JWT. */
private fun recreate(sdJwt: SdJwt<SignedJWT>): Outcome {
    val payload = json.parseToJsonElement(sdJwt.jwt.payload.toString()).jsonObject
    return SdJwtRecreateClaimsOps.recreateClaimsAndDisclosuresPerClaim(payload, sdJwt.disclosures).fold(
        onSuccess = { (claims, _) -> Outcome.Accepted(claims) },
        onFailure = { Outcome.Refused(describe(it)) },
    )
}

/**
 * Verify with `verifier`, then recreate the claims the way clause 7.1 describes.
 *
 * This library has two modes and no third: a Key Binding JWT must be absent, or it
 * must be present and valid. So a token that carries one is verified in the second,
 * with the holder key from the `cnf` claim. Its nonce and audience are not compared
 * with anything: these cases name no Verifier to compare them with.
 *
 * Never throws. This judge exists to be handed tokens built to break a reader, and
 * what a library does with one may be anything, a stack overflow on deep nesting
 * included. Whatever it is, it is a refusal to report, not a reason to stop the run
 * and lose the verdicts after it. That is why the catch below is as wide as it is.
 */
@Suppress("TooGenericExceptionCaught")
fun judge(token: String, verifier: JWSVerifier): Outcome = runBlocking {
    try {
        with(NimbusSdJwtOps) {
            val signature = verifier.asJwtVerifier()
            val keyBinding = token.substringAfterLast('~')
            if (keyBinding.isEmpty()) {
                verify(signature, token).fold(
                    onSuccess = { recreate(it) },
                    onFailure = { Outcome.Refused(describe(it)) },
                )
            } else {
                verify(signature, KeyBindingVerifier.mustBePresentAndValid(), null, token).fold(
                    onSuccess = { recreate(it.sdJwt) },
                    onFailure = { Outcome.Refused(describe(it)) },
                )
            }
        }
    } catch (e: Throwable) {
        Outcome.Refused(describe(e))
    }
}

/** What a bound case is held to: the Verifier's nonce and audience, and `iat` within `window` seconds of `now`. */
data class Challenge(val nonce: String, val aud: String, val now: Long, val window: Long)

private fun challengeOf(case: JsonObject): Challenge {
    val ch = case.getValue("challenge").jsonObject
    return Challenge(
        ch.getValue("nonce").jsonPrimitive.content,
        ch.getValue("aud").jsonPrimitive.content,
        ch.getValue("now").jsonPrimitive.long,
        ch.getValue("window").jsonPrimitive.long,
    )
}

/**
 * [judge], for a Verifier whose policy requires Key Binding, held to `ch`.
 *
 * The library's own default throughout: `mustBePresentAndValid` takes the Holder
 * key from `cnf` and checks the signature through Nimbus, and `verify` checks `typ`,
 * `sd_hash`, and what the predicate sets: the `iat` window, the nonce and the audience.
 */
@OptIn(ExperimentalTime::class)
@Suppress("TooGenericExceptionCaught")
fun judgeBound(token: String, verifier: JWSVerifier, ch: Challenge): Outcome = runBlocking {
    try {
        with(NimbusSdJwtOps) {
            val holderBinding = KeyBindingVerifier.mustBePresentAndValid()
            val predicate = ChallengePredicate(Instant.fromEpochSeconds(ch.now), ch.aud, ch.nonce, ch.window.seconds)
            verify(verifier.asJwtVerifier(), holderBinding, predicate, token).fold(
                onSuccess = { recreate(it.sdJwt) },
                onFailure = { Outcome.Refused(describe(it)) },
            )
        }
    } catch (e: Throwable) {
        Outcome.Refused(describe(e))
    }
}

/**
 * [judge], for a Verifier that asks for no Key Binding: the library's
 * `MustNotBePresent` mode, which refuses a token that carries a Key Binding JWT.
 */
@Suppress("TooGenericExceptionCaught")
fun judgeExpectingNone(token: String, verifier: JWSVerifier): Outcome = runBlocking {
    try {
        with(NimbusSdJwtOps) {
            verify(verifier.asJwtVerifier(), token).fold(
                onSuccess = { recreate(it) },
                onFailure = { Outcome.Refused(describe(it)) },
            )
        }
    } catch (e: Throwable) {
        Outcome.Refused(describe(e))
    }
}

/** Key order is not meaning in JSON, and `12.0` is `12`. */
fun same(a: JsonElement, b: JsonElement): Boolean = when {
    a is JsonObject && b is JsonObject -> a.keys == b.keys && a.keys.all { same(a.getValue(it), b.getValue(it)) }
    a is JsonArray && b is JsonArray -> a.size == b.size && a.indices.all { same(a[it], b[it]) }
    a is JsonNull && b is JsonNull -> true
    a is JsonPrimitive && b is JsonPrimitive -> when {
        a.isString || b.isString -> a.isString && b.isString && a.content == b.content
        else -> {
            val x = a.content.toBigDecimalOrNull()
            val y = b.content.toBigDecimalOrNull()
            if (x != null && y != null) x.compareTo(y) == 0 else a.content == b.content
        }
    }
    else -> false
}

private fun String.toBigDecimalOrNull(): BigDecimal? = try { BigDecimal(this) } catch (_: NumberFormatException) { null }

fun main(args: Array<String>) {
    val path = args.firstOrNull() ?: error("usage: SdJwtJvmOracleKt <corpus.json>")
    val corpus = json.parseToJsonElement(File(path).readText()).jsonObject
    val cases = corpus.getValue("cases").jsonArray.map { it.jsonObject }
    val ed25519 = ed25519(OctetKeyPair.parse(corpus.getValue("issuerJwk").toString()))
    val es256 = ECDSAVerifier(ECKey.parse(RFC_ISSUER_KEY))
    val verdicts = Verdicts(path)

    println("independent implementation: eudi-lib-jvm-sdjwt-kt (Nimbus JOSE), signature: Nimbus Ed25519 (Tink) / Nimbus ES256")
    println("java ${System.getProperty("java.version")} (${System.getProperty("java.vendor")}), ${cases.size} cases in $path")

    // Negative controls first: a judge that cannot refuse proves nothing.
    // Any compact token this judge accepts will do: the corpus has a control for it,
    // a credentials file has issued credentials.
    val valid = cases.filter { it["group"]?.jsonPrimitive?.content != "rfc" }
        .map { it.getValue("token").jsonPrimitive.content }
        .first { it.substringAfterLast('~').isEmpty() && judge(it, ed25519) is Outcome.Accepted }
    val problems = mutableListOf<String>()
    problems += verdicts.control("a sound token", true, judge(valid, ed25519))
    val (jwt, rest) = valid.substringBefore('~') to valid.substringAfter('~')
    val parts = jwt.split('.')
    val flipped = listOf(parts[0], parts[1], (if (parts[2][0] == 'A') "B" else "A") + parts[2].drop(1)).joinToString(".") + "~" + rest
    problems += verdicts.control("a changed signature", false, judge(flipped, ed25519))
    // A real key that did not sign it: arbitrary bytes need not be a point on the curve.
    val stranger = ed25519(OctetKeyPairGenerator(Curve.Ed25519).generate())
    problems += verdicts.control("a stranger's key", false, judge(valid, stranger))
    // Key Binding has to be able to fail too: a bound token this crate accepts, another nonce.
    cases.firstOrNull {
        it["challenge"] != null && it.getValue("ours").jsonObject.getValue("accepts").jsonPrimitive.boolean
    }?.let { case ->
        val token = case.getValue("token").jsonPrimitive.content
        val ch = challengeOf(case)
        problems += verdicts.control("a sound bound token", true, judgeBound(token, ed25519, ch))
        val replayed = judgeBound(token, ed25519, ch.copy(nonce = "another nonce"))
        problems += verdicts.control("a bound token for a nonce it does not carry", false, replayed)
    }
    if (problems.isNotEmpty()) {
        System.err.println("NEGATIVE CONTROLS FAILED: $problems")
        exitProcess(2)
    }
    println("negative controls: the judge refuses what it must")

    val failures = mutableListOf<String>()
    val counts = linkedMapOf<String, Int>()
    val disagreements = mutableListOf<String>()
    val listed = linkedSetOf<String>()

    for (case in cases) {
        val id = case.getValue("id").jsonPrimitive.content
        // `credentials.json` has no groups: every case in it is a credential.
        val group = case["group"]?.jsonPrimitive?.content ?: "credential"
        val token = case.getValue("token").jsonPrimitive.content
        counts.merge(group, 1, Int::plus)
        val (failuresBefore, disagreementsBefore) = failures.size to disagreements.size
        // A credential meant to be refused is a bound token handed to a reader that
        // asks for no Key Binding.
        val expectingNone = case["intended"]?.jsonPrimitive?.content == "refuse"
        val outcome = when {
            group == "rfc" -> judge(token, es256)
            case["challenge"] != null -> judgeBound(token, ed25519, challengeOf(case))
            expectingNone -> judgeExpectingNone(token, ed25519)
            else -> judge(token, ed25519)
        }
        when (group) {
            "issued", "presented" -> {
                val expected = case.getValue("expected")
                when (outcome) {
                    is Outcome.Refused -> failures += "$id: refused (${outcome.why})"
                    is Outcome.Accepted -> if (!same(outcome.claims, expected)) failures += "$id: read different claims"
                }
            }
            "adversarial", "bound" -> {
                val ours = case.getValue("ours").jsonObject
                val oursAccepts = ours.getValue("accepts").jsonPrimitive.boolean
                val line = when (outcome) {
                    is Outcome.Accepted ->
                        if (!oursAccepts) "$id: this crate refuses, the library accepts and reads ${outcome.claims.toString().take(150)}"
                        else if (!same(outcome.claims, ours.getValue("payload"))) "$id: both accept, different claims"
                        else null
                    is Outcome.Refused ->
                        if (oursAccepts) "$id: this crate accepts, the library refuses (${outcome.why})" else null
                }
                val known = KNOWN[id]
                when {
                    line != null && known == null -> disagreements += line
                    line != null && known != null -> {
                        listed += id
                        if (known.oursAccepts != oursAccepts) failures += "$id: the listed difference is the other way round now"
                    }
                    line == null && known != null -> failures += "$id: listed as a difference, but the two now agree: remove the entry"
                }
            }
            "credential" -> when (outcome) {
                is Outcome.Refused ->
                    if (!expectingNone) {
                        failures += "$id: refused (${outcome.why})"
                    } else if (case.getValue("ours").jsonObject.getValue("accepts").jsonPrimitive.boolean) {
                        failures += "$id: this crate accepts a token it is meant to refuse"
                    }
                is Outcome.Accepted -> if (expectingNone) {
                    failures += "$id: the library accepts a Key Binding JWT it was not asked to check"
                } else {
                    val ours = case.getValue("ours").jsonObject
                    val expected = case["expected"]
                    if (expected != null && !same(outcome.claims, expected)) {
                        failures += "$id: does not read the passport it was issued from"
                    } else if (ours.getValue("accepts").jsonPrimitive.boolean && !same(outcome.claims, ours.getValue("payload"))) {
                        failures += "$id: this crate and the library read different claims"
                    }
                }
            }
            "rfc" -> when (outcome) {
                is Outcome.Refused -> failures += "$id: the library does not verify the RFC's own token (${outcome.why})"
                is Outcome.Accepted -> {
                    val printed = case["printed"]
                    val ours = case.getValue("ours").jsonObject
                    if (printed != null && printed !is JsonNull && !same(outcome.claims, printed)) {
                        failures += "$id: differs from the payload the RFC prints"
                    }
                    // Two of the seven are printed issued and never processed, so the
                    // RFC gives nothing to compare with; this crate's reading is.
                    if (!ours.getValue("accepts").jsonPrimitive.boolean) {
                        failures += "$id: this crate refuses it (${ours["error"]})"
                    } else if (!same(outcome.claims, ours.getValue("payload"))) {
                        failures += "$id: this crate and the library read different claims"
                    }
                }
            }
        }
        val expected = when (group) {
            "adversarial", "bound" -> case.getValue("ours").jsonObject.getValue("accepts").jsonPrimitive.boolean
            else -> !expectingNone
        }
        val problemsHere = failures.drop(failuresBefore) + disagreements.drop(disagreementsBefore)
        verdicts.row("document", id, expected, outcome is Outcome.Accepted, KNOWN[id]?.reason, problemsHere)
    }

    for (id in KNOWN.keys) {
        if (cases.none { it.getValue("id").jsonPrimitive.content == id } && cases.any { it["group"] != null }) {
            failures += "$id: listed as a difference, but the corpus has no such case"
        }
    }

    println(counts.entries.joinToString(", ") { "${it.key}: ${it.value}" })
    println("\nknown differences, each argued in the source: ${listed.size}")
    for (id in listed) {
        val k = KNOWN.getValue(id)
        println("  $id\n    this crate ${if (k.oursAccepts) "accepts" else "refuses"}; RFC supports ${k.supports}. ${k.reason}")
    }
    println("\nunexplained differences from this crate: ${disagreements.size}")
    disagreements.forEach { println("  $it") }
    println("\nfailures: ${failures.size}")
    failures.take(40).forEach { println("  $it") }
    if (failures.size > 40) println("  ... and ${failures.size - 40} more")
    if (failures.isNotEmpty() || disagreements.isNotEmpty()) exitProcess(1)
    println("every case agrees, or is a listed difference")
}

/** A difference from this crate that is not a defect in it, with the clause and the side the RFC supports. */
private data class Known(val oursAccepts: Boolean, val supports: String, val reason: String)

private val KNOWN = mapOf(
    "adversarial/control/key-binding-segment-present" to Known(
        true,
        "both",
        "The RFC reads two ways for a Verifier that does not require Key Binding and is handed an SD-JWT+KB. Clause 4: " +
            "a Verifier that expects an SD-JWT MUST verify that the last segment is empty, which is the library's " +
            "refusal (it has two modes, a Key Binding JWT absent, or present and valid). Clause 7.3 step 3 parses an " +
            "SD-JWT+KB whatever the policy and step 5 checks it only when required, which is how this crate and the " +
            "first oracle read it. This crate cannot know which its caller is, so it carries the segment and leaves " +
            "the refusal to a caller that expects none (`has_key_binding`). The control's Key Binding JWT is signed " +
            "by the issuer's key and names no `cnf`, so there is nothing to check it against.",
    ),
    "adversarial/reject/sd-alg-nested-inside-an-object" to Known(
        false,
        "neither",
        "Clause 4.1.1 forbids an Issuer to put `_sd_alg` below the top level, and clause 7.1 gives a Verifier no " +
            "rejection step for it. The library reads it as an ordinary claim and keeps it. This crate and the first " +
            "oracle refuse it, which is stricter than the clause requires.",
    ),
    "bound/reject/aud-is-an-array" to Known(
        false,
        "this crate",
        "Clause 4.3: `aud` MUST be a single string. The library hands the claims to Nimbus, which reads `aud` as " +
            "a list whether it is one or not, so an array naming this Verifier matches. This crate and the first " +
            "oracle refuse it.",
    ),
    "bound/reject/expired" to Known(
        false,
        "this crate",
        "The Key Binding JWT has an `exp` an hour in the past, beside an `iat` that is now. Clause 7.3 step 5.h: check " +
            "that it is a valid JWT in all other respects, per RFC 7519, whose clause 4.1.4 forbids accepting a JWT on " +
            "or after its `exp`. The library checks the `exp` of the SD-JWT and not that of the Key Binding JWT, and " +
            "has nothing a caller could ask for it with. It did up to 0.21.0, through Nimbus.",
    ),
    "bound/reject/not-yet-valid" to Known(
        false,
        "this crate",
        "The same with an `nbf` an hour ahead, which RFC 7519 clause 4.1.5 forbids accepting.",
    ),
    "bound/edge/typ-with-the-application-prefix" to Known(
        true,
        "both",
        "Clause 4.3 says `typ` MUST be kb+jwt. RFC 7515 clause 4.1.9 says a recipient reads a `typ` with no '/' as " +
            "if application/ came before it, which makes application/kb+jwt the same media type; this crate compares " +
            "media types, the library compares the spelling. The first oracle compares media types from 0.25.0.",
    ),
    "bound/edge/typ-in-capitals" to Known(
        true,
        "this crate",
        "Clause 4.3 says `typ` MUST be kb+jwt. RFC 7515 clause 4.1.9 says that, per RFC 2045, media type and subtype " +
            "values are case insensitive, and RFC 2045 clause 5.1 says matching of them is always case-insensitive, so " +
            "Application/KB+JWT is the same media type. This crate lowercases before it compares; the library " +
            "compares the spelling. The first oracle compares media types from 0.25.0.",
    ),
    "adversarial/edge/hash-algorithm-sha-512" to Known(
        false,
        "both",
        "Clause 4.1.1 allows any IANA hash and clause 7.1 step 2.d leaves the choice to the verifier's policy. " +
            "This crate implements SHA-256 only, on purpose.",
    ),
    "adversarial/edge/nested-200-deep" to Known(
        false,
        "both",
        "No clause limits nesting. serde_json refuses a document nested more than 127 deep, and a receiver sets " +
            "its own limit.",
    ),
)
