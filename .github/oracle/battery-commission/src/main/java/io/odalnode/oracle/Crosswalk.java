package io.odalnode.oracle;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.SortedMap;
import java.util.TreeSet;

import tools.jackson.databind.JsonNode;

/**
 * The committed crosswalk from each property path of CIRPASS-2's battery and carbon-footprint shapes to the
 * core path that carries it, checked both ways. It makes no claim that a passport conforms to anything.
 *
 * <p>An entry of {@code crosswalk.json} has exactly one outcome:
 *
 * <ul>
 *   <li>{@code carried}: {@code core} lists the core paths that hold the data point, each prefixed
 *       {@code battery:} or {@code envelope:} (see {@link CoreDeclarations});
 *   <li>{@code not-carried}: {@code reason} says why no core path does, and {@code issue}, optional, is the issue
 *       that tracks it;
 *   <li>{@code out-of-core}: {@code reason} says why the data point is not one a product passport holds.
 * </ul>
 *
 * <p>{@code cirpass2Requires} states whether the shapes require the path ({@link ShapePaths}). The check
 * holds that statement to the shapes, so the note beside it cannot go stale. {@code disagreement}, optional
 * and only on a path the shapes require, records where core's requirement table does not owe the point as
 * CIRPASS-2 does. The table is a Rust constant and this check does not read it: the note is the author's
 * statement, with the table's rows named in it.
 *
 * <p>A failure is one of {@code missing-entry}, {@code stale-entry}, {@code unknown-core-path},
 * {@code wrong-requires-flag} and {@code malformed-entry}, and names the path.
 */
final class Crosswalk {
    static final String MISSING = "missing-entry", STALE = "stale-entry", UNKNOWN = "unknown-core-path",
        FLAG = "wrong-requires-flag", MALFORMED = "malformed-entry";

    private static final Set<String> OUTCOMES = Set.of("carried", "not-carried", "out-of-core");
    private static final Set<String> FIELDS = Set.of("path", "cirpass2Requires", "outcome", "core", "reason",
        "issue", "disagreement", "note");

    /** One thing wrong, as {@code kind: text}. */
    record Failure(String kind, String text) {
        @Override
        public String toString() {
            return kind + ": " + text;
        }
    }

    record Result(int paths, int carried, int notCarried, int outOfCore, int disagreements,
            List<Failure> failures) {
        TreeSet<String> kinds() {
            TreeSet<String> kinds = new TreeSet<>();
            failures.forEach(f -> kinds.add(f.kind()));
            return kinds;
        }
    }

    static Result check(JsonNode crosswalk, SortedMap<String, ShapePaths.Fact> shapes, CoreDeclarations core) {
        List<Failure> failures = new ArrayList<>();
        Set<String> entered = new HashSet<>();
        int carried = 0, notCarried = 0, outOfCore = 0, disagreements = 0;

        for (JsonNode entry : crosswalk.path("entries")) {
            String path = entry.path("path").asString("");
            if (path.isEmpty()) {
                failures.add(new Failure(MALFORMED, "an entry has no path: " + entry));
                continue;
            }
            if (!entered.add(path)) failures.add(new Failure(MALFORMED, "two entries for " + path));
            malformed(path, entry, failures);

            ShapePaths.Fact fact = shapes.get(path);
            if (fact == null) {
                failures.add(new Failure(STALE, path + " is not a path of the pinned shapes"));
            } else if (entry.path("cirpass2Requires").isBoolean()
                    && entry.path("cirpass2Requires").asBoolean() != fact.requires()) {
                failures.add(new Failure(FLAG, path + " says CIRPASS-2 " + (fact.requires() ? "does not require"
                    : "requires") + " it, and the shapes " + (fact.requires() ? "do" : "do not")));
            }

            switch (entry.path("outcome").asString("")) {
                case "carried" -> {
                    carried++;
                    for (JsonNode corePath : entry.path("core")) {
                        String why = core.undeclared(corePath.asString(""));
                        if (why != null) failures.add(new Failure(UNKNOWN, path + " names " + corePath.asString("")
                            + ", and " + why));
                    }
                }
                case "not-carried" -> notCarried++;
                case "out-of-core" -> outOfCore++;
                default -> {}
            }
            if (entry.has("disagreement")) disagreements++;
        }
        for (String path : shapes.keySet()) {
            if (!entered.contains(path)) failures.add(new Failure(MISSING, path + " has no crosswalk entry"));
        }
        return new Result(shapes.size(), carried, notCarried, outOfCore, disagreements, failures);
    }

    /** The entry's own shape: one outcome, what that outcome needs, nothing else. */
    private static void malformed(String path, JsonNode entry, List<Failure> failures) {
        for (String field : entry.propertyNames()) {
            if (!FIELDS.contains(field)) failures.add(new Failure(MALFORMED, path + " has the unknown field " + field));
        }
        if (!entry.path("cirpass2Requires").isBoolean()) {
            failures.add(new Failure(MALFORMED, path + " does not state cirpass2Requires as true or false"));
        }
        String outcome = entry.path("outcome").asString("");
        if (!OUTCOMES.contains(outcome)) {
            failures.add(new Failure(MALFORMED, path + " has the outcome \"" + outcome + "\", which is none of "
                + OUTCOMES));
            return;
        }
        boolean carried = outcome.equals("carried");
        boolean hasCore = entry.path("core").isArray() && !entry.path("core").isEmpty();
        boolean hasReason = !entry.path("reason").asString("").isBlank();
        if (carried && !hasCore) failures.add(new Failure(MALFORMED, path + " is carried and names no core path"));
        if (!carried && entry.has("core")) failures.add(new Failure(MALFORMED, path + " is " + outcome
            + " and names core paths"));
        if (carried && entry.has("reason")) failures.add(new Failure(MALFORMED, path
            + " is carried and gives a reason: say it in note"));
        if (!carried && !hasReason) failures.add(new Failure(MALFORMED, path + " is " + outcome + " and gives no reason"));
        if (entry.has("issue") && !outcome.equals("not-carried")) failures.add(new Failure(MALFORMED, path
            + " names an issue and is not not-carried"));
        if (entry.has("issue") && !entry.path("issue").asString("").matches("#[0-9]+")) {
            failures.add(new Failure(MALFORMED, path + " names the issue \"" + entry.path("issue").asString("")
                + "\", which is not #number"));
        }
        if (entry.has("disagreement") && (!entry.path("cirpass2Requires").asBoolean(false)
                || entry.path("disagreement").asString("").isBlank())) {
            failures.add(new Failure(MALFORMED, path + " records a disagreement and is not a path CIRPASS-2 requires,"
                + " or the note is empty"));
        }
    }

    private Crosswalk() {}
}
