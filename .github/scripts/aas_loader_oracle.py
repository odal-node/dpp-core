"""Load every committed AAS Environment through an external AAS implementation.

The JSON Schema gate in `dpp-tests` establishes that our documents are *shaped*
the way the metamodel says. It cannot establish that another implementation can
ingest them, and the difference is not academic: IDTA sets `additionalProperties`
nowhere in 3.0, 3.1 or 3.2, so a member that is not part of a class validates in
silence against all three. Two shipped that way — `kind` on the shell, and `unit`
on `Property`, which made every Environment unloadable while every schema passed.

This runs the documents through `aas-core3.0` and `aas-core3.1`, the Python
members of aas-core-works' SDK family for those two metamodels. All of those SDKs
are generated from one machine-readable metamodel definition, so they agree with
the specification by construction rather than by discipline. Every document must
pass both, because an integrator's tool may implement either.

Three checks, each catching something the others do not:

  deserialise   members not in the class, wrong JSON types, bad enum values
  verify        the specification's own constraints (idShort patterns,
                cardinality, identifier uniqueness)
  round-trip    information dropped or invented on the way back out

**Passing this is not IDTA conformance.** It says a reference implementation
accepts the document. IDTA's own test tooling judges the same files in
`aas_test_engines_oracle.py`, and neither says anything about whether a submodel
matches a published submodel template.

Note that a lenient implementation is worth nothing here: Eclipse BaSyx accepts
unknown members and would have reported success on the `unit` defect. An oracle
has to be strict to be an oracle.

The two differ in what name an element may have, in both directions, so each is
first given a name that only the other allows. A judge that let it through would be
checking the wrong metamodel, or none.

Exits non-zero, reporting every failing document rather than the first.
"""

import copy
import json
import pathlib
import sys
from importlib.metadata import version

import aas_core3.jsonization
import aas_core3.verification
import aas_core3_1.jsonization
import aas_core3_1.verification

from oracle_verdicts import Verdicts

ENVIRONMENTS = (
    pathlib.Path(__file__).resolve().parents[2]
    / "crates"
    / "dpp-tests"
    / "fixtures"
    / "aas"
    / "environments"
)

# Every product group must be covered, plus the scenario fixtures. A glob that
# silently matched nothing, or a fixture directory that moved, would otherwise
# make this pass having checked nothing at all.
#
# Twelve product groups and one scenario Environment. The scenario exists
# because two branches the projection can take are reachable by no product
# group on its own -- assetKind "Type" (granularity is optional and every
# per-group fixture leaves it unset) and a globalAssetId that is a bare DID
# rather than a urn:odal-node: string. Without it those two values would reach
# an integrator having been checked only against our own vendored schema copy,
# never against the reference implementation.
MINIMUM_EXPECTED = 13


# Each judge: its package, and an `idShort` that its own metamodel refuses and the
# other's allows.
JUDGES = {
    "aas-core3.0": (aas_core3, "state-of-health"),
    "aas-core3.1": (aas_core3_1, "a"),
}


def check(package, raw: dict) -> list[str]:
    """Return the failures of one Environment under one judge; empty means it passed."""
    jsonization, verification = package.jsonization, package.verification
    try:
        environment = jsonization.environment_from_jsonable(raw)
    except Exception as error:  # noqa: BLE001 - any rejection is a failure
        return [f"rejected by the loader: {type(error).__name__}: {error}"]

    failures = [
        f"constraint violation at {error.path}: {error.cause}"
        for error in verification.verify(environment)
    ]

    if jsonization.to_jsonable(environment) != raw:
        failures.append(
            "does not round-trip: serialising the parsed document back does not "
            "reproduce the input, so the loader read something other than what we wrote"
        )

    return failures


def renamed(environment: dict, id_short: str) -> dict:
    """The Environment, with its first submodel element called `id_short`."""
    changed = copy.deepcopy(environment)
    elements = next(s for s in changed["submodels"] if s.get("submodelElements"))
    elements["submodelElements"][0]["idShort"] = id_short
    return changed


def controls(verdicts: dict[str, Verdicts], sample: dict) -> list[str]:
    """Return what a judge let through, or refused, against its own metamodel."""
    wrong = []
    for judge, (package, _) in JUDGES.items():
        for owner, (_, name) in JUDGES.items():
            accepts = not check(package, renamed(sample, name))
            expected = judge != owner
            problem = f"{judge} {'accepts' if accepts else 'refuses'} the name {name!r}"
            problems = [problem] if accepts != expected else []
            verdicts[judge].row("control", f"an element called {name}", expected, problems)
            wrong += problems
    return wrong


def main() -> int:
    with (
        Verdicts("aas-core3.0", "aas-core3.0", version("aas-core3.0")) as first,
        Verdicts("aas-core3.1", "aas-core3.1", version("aas-core3.1")) as second,
    ):
        return judge({"aas-core3.0": first, "aas-core3.1": second})


def judge(verdicts: dict[str, Verdicts]) -> int:
    if not ENVIRONMENTS.is_dir():
        print(f"error: no Environment fixtures at {ENVIRONMENTS}", file=sys.stderr)
        return 1

    documents = sorted(ENVIRONMENTS.glob("*.json"))
    failed = 0

    for path in documents:
        raw = json.loads(path.read_text(encoding="utf-8"))
        if path == documents[0]:
            wrong = controls(verdicts, raw)
            if wrong:
                print(f"error: control failed: {'; '.join(wrong)}", file=sys.stderr)
                return 1
            print("controls: each judge refuses the name that only the other allows\n")
        failures = []
        for name, (package, _) in JUDGES.items():
            found = check(package, raw)
            verdicts[name].row("document", path.name, True, found)
            failures += [f"{name}: {failure}" for failure in found]
        if failures:
            failed += 1
            print(f"FAIL  {path.name}")
            for failure in failures:
                print(f"        {failure}")
        else:
            print(f"ok    {path.name}")

    print()
    if len(documents) < MINIMUM_EXPECTED:
        print(
            f"error: only {len(documents)} Environment(s) found, expected at least "
            f"{MINIMUM_EXPECTED} — this gate is not covering what it claims to",
            file=sys.stderr,
        )
        return 1

    if failed:
        print(
            f"error: {failed} of {len(documents)} Environments are not loadable by an "
            "AAS implementation. Regenerate with `UPDATE_AAS_FIXTURES=1 cargo test -p "
            "dpp-tests` if the mappers changed; otherwise this is a metamodel defect "
            "no JSON Schema can see.",
            file=sys.stderr,
        )
        return 1

    print(f"{len(documents)} Environments load, verify and round-trip in {' and '.join(JUDGES)}.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
