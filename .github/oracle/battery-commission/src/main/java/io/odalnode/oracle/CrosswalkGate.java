package io.odalnode.oracle;

import java.util.ArrayList;
import java.util.List;
import java.util.SortedMap;
import java.util.TreeSet;
import java.util.function.Consumer;
import java.util.function.UnaryOperator;

import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * Runs the {@link Crosswalk} check over the committed crosswalk, and over copies of it with one defect
 * planted each, which must fail with the failure that defect is.
 *
 * <p>Reported as the gate reports everything else: {@code v3/crosswalk/cirpass2} is {@code CONSISTENT} or
 * {@code INCONSISTENT} (the controls in {@code expected.json} require the first, whatever is recorded),
 * the counts are observations of their own, and each planted defect is a negative control.
 */
final class CrosswalkGate {
    /** A planted defect: the control's name, the failure it must produce, and what it does to a copy. */
    private record Planted(String name, String expects, UnaryOperator<ObjectNode> mutate) {}

    private static final String ABSENT_PATH = "bat:Battery/dpp:aPropertyTheShapesDoNotHave";

    private static final List<Planted> PLANTED = List.of(
        new Planted("crosswalk-missing-entry", Crosswalk.MISSING, c -> {
            entries(c).remove(0);
            return c;
        }),
        new Planted("crosswalk-stale-entry", Crosswalk.STALE, c -> {
            entries(c).addObject().put("path", ABSENT_PATH).put("cirpass2Requires", false)
                .put("outcome", "not-carried").put("reason", "planted");
            return c;
        }),
        new Planted("crosswalk-unknown-battery-path", Crosswalk.UNKNOWN,
            c -> replaceCore(c, "battery:", "battery:aKeyTheSchemaDoesNotDeclare")),
        new Planted("crosswalk-unknown-envelope-path", Crosswalk.UNKNOWN,
            c -> replaceCore(c, "envelope:", "envelope:aKeyTheContextDoesNotDeclare")),
        new Planted("crosswalk-unknown-prefix", Crosswalk.UNKNOWN, c -> replaceCore(c, "battery:", "elsewhere:x")),
        new Planted("crosswalk-wrong-requires-flag", Crosswalk.FLAG, c -> {
            ObjectNode first = (ObjectNode) entries(c).get(0);
            first.put("cirpass2Requires", !first.path("cirpass2Requires").asBoolean());
            return c;
        }),
        new Planted("crosswalk-two-outcomes", Crosswalk.MALFORMED, c -> {
            for (JsonNode entry : entries(c)) {
                if ("carried".equals(entry.path("outcome").asString())) {
                    ((ObjectNode) entry).put("reason", "a carried entry that also says it is not");
                    return c;
                }
            }
            throw new IllegalStateException("the crosswalk has no carried entry to plant a defect in");
        }));

    static void run(JsonNode crosswalk, SortedMap<String, ShapePaths.Fact> shapes, CoreDeclarations core,
            Consumer<Observation> sink) {
        Crosswalk.Result real = Crosswalk.check(crosswalk, shapes, core);
        StringBuilder detail = new StringBuilder("against " + core.schemaFile + " (" + core.batteryPaths()
            + " paths) and the passport context (" + core.envelopePaths() + " paths): " + real.paths() + " paths, "
            + real.carried() + " carried, " + real.notCarried() + " not carried, " + real.outOfCore()
            + " out of core, " + real.disagreements() + " disagreements");
        real.failures().forEach(f -> detail.append("\n    ").append(f));
        sink.accept(new Observation("v3/crosswalk/cirpass2", "v3", "crosswalk", "",
            real.failures().isEmpty() ? "CONSISTENT" : "INCONSISTENT", -1, real.failures().size(), real.kinds(),
            detail.toString()));

        count(sink, "paths", real.paths());
        count(sink, "carried", real.carried());
        count(sink, "not-carried", real.notCarried());
        count(sink, "out-of-core", real.outOfCore());
        count(sink, "disagreements", real.disagreements());

        for (Planted planted : PLANTED) {
            ObjectNode copy = ((ObjectNode) crosswalk).deepCopy();
            // Only what the planted defect adds: were the committed crosswalk itself wrong, its failures
            // would otherwise be blamed on every control.
            List<Crosswalk.Failure> added = new ArrayList<>(
                Crosswalk.check(planted.mutate().apply(copy), shapes, core).failures());
            added.removeAll(real.failures());
            TreeSet<String> kinds = new TreeSet<>();
            added.forEach(f -> kinds.add(f.kind()));
            StringBuilder text = new StringBuilder("expected " + planted.expects());
            added.forEach(f -> text.append("\n    ").append(f));
            sink.accept(new Observation("v3/negative/" + planted.name() + "/crosswalk", "v3", "negative",
                planted.name(), added.isEmpty() ? "CONSISTENT" : "VIOLATIONS", -1, added.size(), kinds,
                text.toString()));
        }
    }

    private static void count(Consumer<Observation> sink, String what, int n) {
        sink.accept(new Observation("v3/crosswalk/count/" + what, "v3", "count", "", "COUNTED", -1, n,
            new TreeSet<>(), ""));
    }

    private static ArrayNode entries(ObjectNode crosswalk) {
        return (ArrayNode) crosswalk.get("entries");
    }

    /** Replace the first core path that starts with {@code prefix}, in the first entry that has one. */
    private static ObjectNode replaceCore(ObjectNode crosswalk, String prefix, String with) {
        for (JsonNode entry : entries(crosswalk)) {
            // A not-carried or out-of-core entry has no core paths to replace.
            if (!(entry.path("core") instanceof ArrayNode core)) continue;
            for (int i = 0; i < core.size(); i++) {
                if (core.get(i).asString().startsWith(prefix)) {
                    core.set(i, with);
                    return crosswalk;
                }
            }
        }
        throw new IllegalStateException("the crosswalk names no core path that starts with " + prefix);
    }

    private CrosswalkGate() {}
}
