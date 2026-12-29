/**
 * Judge the SD-JWT VCs this workspace issues, one set per product group, with an
 * independent implementation of RFC 9901.
 *
 * `credentials.json` comes from
 * `EMIT_SDJWT_VC_CORPUS=1 cargo test -p dpp-tests --test sdjwt_vc_oracle_corpus`.
 * Each case is a credential, or a presentation of one, built by
 * `dpp_vc::sd_jwt_vc::issue` from a product group's schema fixture and the
 * disclosure classes of its current schema version.
 *
 *   signature and processing  The library verifies every token, with the issuer's
 *                             public key, and reads the claims. They must be the
 *                             claims this crate reads.
 *   the passport              The credential as issued must reveal exactly the
 *                             passport that went in, under the `passport` claim,
 *                             plus the `iss`, `vct`, `iat` and `exp` the issuer sets at
 *                             the root. Concealment that lost or invented a claim
 *                             shows here, and so does a passport member that
 *                             reached the root.
 *   the `kid`                 Recomputed from the public key as the RFC 7638
 *                             thumbprint in the RFC 9278 URI form, and compared
 *                             with the `kid` in every JWT header.
 *   Key Binding               A case with a `challenge` is a credential bound to a
 *                             Holder's key and presented for that challenge. The
 *                             library reads it with Key Binding required, held to
 *                             the nonce, audience and instant, and must reveal the
 *                             passport plus the `cnf` naming the Holder. A case
 *                             `intended` to be refused is a bound token handed to a
 *                             reader that asks for no Key Binding, which this crate
 *                             refuses; what the library does with it is listed below.
 *
 * **RFC 9901 level only.** The credential profile (the `dc+sd-jwt` type, `vct`) is
 * an Internet-Draft and nothing here is evidence of conformance to it; the `typ`
 * is checked only so that a change to it is noticed. As in `judge.mjs`, the
 * signature is checked by Node's `crypto` in `lib.mjs`, not by the library.
 *
 * Reports every failure and exits non-zero if there is one.
 */

import { createHash, generateKeyPairSync } from "node:crypto";
import { readFileSync } from "node:fs";
import { keepVerdicts, verdictOf } from "../../scripts/verdicts.mjs";
import {
  ascending,
  control,
  judge,
  keyBindingOptions,
  libraryVersion,
  same,
  sdArrays,
  sdShape,
  verifyingInstance,
} from "./lib.mjs";

const corpusPath = process.argv[2] ?? "target/sdjwt-oracle/credentials.json";
const corpus = JSON.parse(readFileSync(corpusPath, "utf8"));

const failures = [];
const verdicts = keepVerdicts("sd-jwt-core-credentials", "@sd-jwt/core", libraryVersion);
const fail = (id, why) => {
  failures.push(`${id}: ${why}`);
  verdicts.problem(id, why);
};

/**
 * Cases this crate refuses and the library accepts, keyed by the end of the case
 * id, with the reason it is not a defect here. A refused case not listed fails the
 * run, and so does an entry the library has stopped accepting.
 */
const KNOWN_DISAGREEMENTS = {
  "/bound-to-a-reader-expecting-none": {
    supports: "both",
    reason:
      "A reader that asks for no Key Binding is handed an SD-JWT+KB. Clause 4: a Verifier that expects an SD-JWT MUST verify that the last segment is empty, which is this crate's refusal. The library follows clause 7.3 step 3, which parses an SD-JWT+KB whatever the policy, and checks the Key Binding JWT only when asked to.",
  },
};
const knownFor = (id) => Object.entries(KNOWN_DISAGREEMENTS).find(([suffix]) => id.endsWith(suffix));

/** RFC 7638 for an OKP key, then the URI form of RFC 9278. */
function thumbprintUri(jwk) {
  // The required members, in lexicographic order, with no whitespace.
  const canonical = `{"crv":${JSON.stringify(jwk.crv)},"kty":${JSON.stringify(jwk.kty)},"x":${JSON.stringify(jwk.x)}}`;
  const digest = createHash("sha256").update(canonical).digest("base64url");
  return `urn:ietf:params:oauth:jwk-thumbprint:sha-256:${digest}`;
}

const headerOf = (token) => JSON.parse(Buffer.from(token.split(".")[0], "base64url"));

console.log(`independent implementation: @sd-jwt/core ${libraryVersion}`);
console.log(`node ${process.version}, ${corpus.cases.length} credentials in ${corpusPath}`);

// ---- Negative controls ------------------------------------------------------

const instance = verifyingInstance(corpus.issuerJwk, "EdDSA");
const options = { currentDate: corpus.currentDate };
const issued = corpus.cases.find((c) => c.id.endsWith("/issued"));

{
  const problems = [];
  const check = (what, expected, ...rest) => control(verdicts, problems, what, expected, instance, ...rest);
  if (!issued) {
    problems.push("the corpus has no issued credential");
  } else {
    await check("a sound credential", true, issued.token, options);
    const [jwt, ...rest] = issued.token.split("~");
    const [h, p, s] = jwt.split(".");
    const flipped = [[h, p, (s[0] === "A" ? "B" : "A") + s.slice(1)].join("."), ...rest].join("~");
    await check("a credential with a changed signature", false, flipped, options);
    // The shape check has to be able to fail too: the same credential with its passport's
    // _sd array cut to three digests no longer has the shape it had. Whether this crate's
    // own credentials share a shape is the loop's to report, naming the product group.
    const cut = JSON.parse(Buffer.from(p, "base64url"));
    cut.passport._sd = cut.passport._sd.slice(0, 3);
    const cutToken = [[h, Buffer.from(JSON.stringify(cut)).toString("base64url"), s].join("."), ...rest].join("~");
    if (JSON.stringify(sdShape(cutToken)) === JSON.stringify(sdShape(issued.token))) {
      problems.push("a credential whose _sd array was cut has the shape it had");
    }
  }
  // Key Binding has to be able to fail too: a bound credential, another nonce.
  const bound = corpus.cases.find((c) => c.challenge && c.ours.accepts);
  if (!bound) {
    problems.push("the corpus has no bound credential");
  } else {
    await check("a bound credential under its own challenge", true, bound.token, keyBindingOptions(bound.challenge));
    const replayed = keyBindingOptions({ ...bound.challenge, nonce: "another nonce" });
    await check("a bound credential for a nonce it does not carry", false, bound.token, replayed);
  }
  const stranger = generateKeyPairSync("ed25519").publicKey.export({ format: "jwk" });
  if (thumbprintUri(stranger) === corpus.kid) problems.push("two different keys have one thumbprint");
  if (ascending(["b", "a"]) || !ascending(["a", "b"])) problems.push("the ascending check is wrong on a plain list");
  // RFC 7638 section 3.1's own example is an RSA key; the OKP member order is
  // fixed by the same rule (crv, kty, x), checked here against RFC 8037 Appendix A.3.
  const rfc8037 = { kty: "OKP", crv: "Ed25519", x: "11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo" };
  if (thumbprintUri(rfc8037) !== "urn:ietf:params:oauth:jwk-thumbprint:sha-256:kPrK_qmxVWaYVA9wwBF6Iuo3vVzz7TxHCTwXBygrS4k") {
    problems.push("the thumbprint of the RFC 8037 Appendix A.3 key is not what that RFC prints");
  }
  if (problems.length) {
    console.error("NEGATIVE CONTROLS FAILED; the judge cannot be trusted:");
    for (const p of problems) console.error(`  ${p}`);
    process.exit(2);
  }
  console.log("negative controls: the judge refuses what it must");
}

// ---- The credentials --------------------------------------------------------

const expectedKid = thumbprintUri(corpus.issuerJwk);
if (corpus.kid !== expectedKid) fail("corpus", `the corpus says the kid is ${corpus.kid}, the key's thumbprint is ${expectedKid}`);

const groups = new Set();
const listed = [];
let orderArrays = 0;
const shapes = {};
for (const c of corpus.cases) {
  groups.add(c.productGroup);
  // Clause 4.2.5 and RFC 9901 section 10.4: the _sd arrays must not give the number of
  // restricted members a passport carries, or whether it carries one. Two credentials of a
  // group, one with every restricted member its schema names and one with none, are
  // compared below.
  const shaped = /\/shape-(full|empty)$/.exec(c.id);
  if (shaped) (shapes[c.productGroup] ??= {})[shaped[1]] = sdShape(c.token);
  // Clause 4.2.4.1: the order of an _sd array must not be the order of the claims. Sorted
  // is a function of the salted digests alone, and is the method the clause names.
  for (const digests of sdArrays(c.token)) {
    if (digests.length < 2) continue;
    orderArrays++;
    if (!ascending(digests)) fail(c.id, "an _sd array is not in ascending order");
  }
  const header = headerOf(c.token);
  if (header.kid !== expectedKid) fail(c.id, `kid ${header.kid} is not the thumbprint of the signing key`);
  if (header.alg !== "EdDSA") fail(c.id, `alg is ${header.alg}`);
  if (header.typ !== "dc+sd-jwt") fail(c.id, `typ is ${header.typ}`);

  const theirs = await judge(instance, c.token, c.challenge ? keyBindingOptions(c.challenge) : options);
  const expected = c.intended !== "refuse";
  const reason = theirs.accepts === expected ? undefined : knownFor(c.id)?.[1].reason;
  verdicts.row("document", c.id, verdictOf(expected), verdictOf(theirs.accepts), reason);
  if (c.intended === "refuse") {
    const known = knownFor(c.id);
    if (c.ours.accepts) fail(c.id, "this crate accepts a token it is meant to refuse");
    if (theirs.accepts && !known) fail(c.id, "this crate refuses it, the library accepts it, and no reason is listed");
    if (!theirs.accepts && known) fail(c.id, "listed as a difference, but the library refuses it too: remove the entry");
    if (theirs.accepts && known) listed.push([c.id, known[1]]);
    continue;
  }
  if (!c.ours.accepts) fail(c.id, `this crate refuses its own credential: ${c.ours.error}`);
  if (!theirs.accepts) {
    fail(c.id, `the library refuses it: ${theirs.error}`);
    continue;
  }
  if (c.ours.accepts && !same(c.ours.payload, theirs.payload)) {
    fail(c.id, "this crate and the library read different claims");
  }
  if (c.expected && !same(theirs.payload, c.expected)) {
    fail(c.id, "the library does not read the passport this was issued from");
  }
}

for (const suffix of Object.keys(KNOWN_DISAGREEMENTS)) {
  if (!corpus.cases.some((c) => c.id.endsWith(suffix))) fail(suffix, "listed as a difference, but no case has that id");
}

let nestedArrays = 0;
for (const [group, pair] of Object.entries(shapes)) {
  if (!pair.full || !pair.empty) {
    fail(`${group}/shape`, "the corpus lacks one of the two credentials to compare");
    continue;
  }
  if (JSON.stringify(pair.full) !== JSON.stringify(pair.empty)) {
    fail(
      `${group}/shape`,
      `the _sd arrays depend on which restricted members the passport carries, so their length gives the number hidden: ${JSON.stringify(pair.full)} against ${JSON.stringify(pair.empty)}`,
    );
  }
  // Below productGroupData: /passport/productGroupData/<object>, at least four segments with the empty first.
  nestedArrays += Object.keys(pair.full).filter((path) => path.split("/").length > 3).length;
}
if (Object.keys(shapes).length === 0) fail("corpus", "the corpus has no shape credentials");

const bound = corpus.cases.filter((c) => c.challenge).length;
console.log(`${corpus.cases.length} credentials across ${groups.size} product groups, ${bound} bound to a Holder; kid ${expectedKid}`);
console.log(`claim order (clause 4.2.4.1): ${orderArrays} _sd arrays of two or more digests; each strictly ascending`);
console.log(
  `decoy padding (clause 4.2.5): in each of ${Object.keys(shapes).length} product groups the _sd arrays are the same with every restricted member and with none, ${nestedArrays} of them below productGroupData`,
);
console.log(`known differences, each argued above: ${listed.length}`);
for (const [id, k] of listed) console.log(`  ${id}\n    this crate refuses; RFC supports ${k.supports}. ${k.reason}`);

if (failures.length) {
  console.error(`\n${failures.length} FAILURE(S):`);
  for (const f of failures) console.error(`  ${f}`);
  process.exit(1);
}
console.log("every credential agrees");
