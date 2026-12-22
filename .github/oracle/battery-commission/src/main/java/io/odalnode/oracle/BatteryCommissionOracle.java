package io.odalnode.oracle;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;

import org.apache.jena.rdf.model.Model;
import org.apache.jena.shacl.validation.ReportEntry;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * Judges battery passports against the European Commission's published battery model, and against
 * CIRPASS-2's battery shapes, with three gates:
 *
 * <ul>
 *   <li>{@code v1}: the Commission's JSON Schemas, per subgroup and level;
 *   <li>{@code v2}: the Commission's SHACL shapes with its vocabularies, over the same JSON turned
 *       into RDF by the Commission's own JSON-LD contexts;
 *   <li>{@code v3}: CIRPASS-2's battery and carbon-footprint shapes.
 * </ul>
 *
 * <p>What it runs, and in what order, is {@link #run}. What each outcome has to be is in
 * {@code expected.json}, and the program exits 1 when a control misbehaves, when a recorded
 * outcome differs, or when an outcome is recorded that was not made. It states results and never a
 * conformance claim: see the README beside it.
 *
 * <pre>
 * java -cp classes:lib/* io.odalnode.oracle.BatteryCommissionOracle \
 *     --inputs DIR --corpus corpus.json --expected expected.json --crosswalk crosswalk.json \
 *     --battery-schemas DIR --out DIR [--record]
 * </pre>
 */
public final class BatteryCommissionOracle {
    /** How the corpus labels this workspace's battery passports, one per embedded schema and the fixture. */
    private static final String BATTERY_LABEL = "a framed battery passport";

    private final Commission commission;
    private final SchemaGate schemas;
    private final ShaclGate shacl = new ShaclGate();
    private final Cirpass2 cirpass2;
    private final Path inputs;
    private final Path crosswalk;
    private final Path batterySchemas;
    private final List<Observation> observations = new ArrayList<>();

    private BatteryCommissionOracle(Path inputs, Path crosswalk, Path batterySchemas) {
        this.inputs = inputs;
        this.crosswalk = crosswalk;
        this.batterySchemas = batterySchemas;
        this.commission = new Commission(inputs.resolve("commission"));
        this.schemas = new SchemaGate(commission);
        this.cirpass2 = new Cirpass2(inputs, shacl);
    }

    public static void main(String[] args) throws IOException {
        // Jena warns once per odd literal in core's passports, hundreds of lines that bury the result.
        System.setProperty("org.slf4j.simpleLogger.defaultLogLevel", "error");
        Path inputs = null, corpus = null, expected = null, out = null, crosswalk = null, schemas = null;
        boolean record = false;
        for (int i = 0; i < args.length; i++) {
            switch (args[i]) {
                case "--inputs" -> inputs = Path.of(args[++i]);
                case "--corpus" -> corpus = Path.of(args[++i]);
                case "--expected" -> expected = Path.of(args[++i]);
                case "--crosswalk" -> crosswalk = Path.of(args[++i]);
                case "--battery-schemas" -> schemas = Path.of(args[++i]);
                case "--out" -> out = Path.of(args[++i]);
                case "--record" -> record = true;
                default -> usage();
            }
        }
        if (inputs == null || corpus == null || expected == null || out == null || crosswalk == null
                || schemas == null) {
            usage();
        }

        BatteryCommissionOracle oracle = new BatteryCommissionOracle(inputs, crosswalk, schemas);
        oracle.run(corpus);
        Files.createDirectories(out);
        oracle.write(out.resolve("results.json"));
        System.exit(oracle.finish(expected, record) ? 0 : 1);
    }

    private static void usage() {
        System.err.println("usage: BatteryCommissionOracle --inputs DIR --corpus FILE --expected FILE"
            + " --crosswalk FILE --battery-schemas DIR --out DIR [--record]");
        System.exit(2);
    }

    // -- what is run -------------------------------------------------------------------------

    private void run(Path corpus) throws IOException {
        positiveControls();
        plantedDefects();
        cirpass2.run(commission, this::add);
        cirpass2.enumerate(this::add);
        crosswalk(corpus);
        baseline(corpus);
        projected(corpus);
    }

    /** The committed crosswalk of CIRPASS-2's paths to core's, against what core declares today. */
    private void crosswalk(Path corpus) {
        CoreDeclarations core = CoreDeclarations.read(batterySchemas, Commission.read(corpus));
        CrosswalkGate.run(Commission.read(crosswalk), cirpass2.paths(), core, this::add);
    }

    void add(Observation o) {
        observations.add(o);
    }

    private void positiveControls() {
        judgeBoth("positive", "", "core", "core", "core", "fragment",
            Commission.read(commission.testPassport("core", "pub")), null);
        for (String level : Commission.LEVELS) {
            judgeBoth("positive", "", "batteries", level, "batteries/" + level, "fragment",
                Commission.read(commission.testPassport("batteries", level)), null);
        }
        for (String sub : Commission.SUBGROUPS) {
            for (String level : Commission.LEVELS) {
                judgeBoth("positive", "", sub, level, sub + "/" + level, "fragment",
                    Commission.read(commission.testPassport(sub, level)), null);
            }
            // The whole passport, judged at every level and, for the shapes, by all of them together.
            JsonNode full = Commission.read(commission.testPassport(sub, "full"));
            for (String level : Commission.LEVELS) {
                judgeBoth("positive", "", sub, level, sub + "/" + level, "full", full, null);
            }
            shapes("positive", "", sub, "all", sub + "/all", "full", full, null);
        }
    }

    private void plantedDefects() {
        for (Defects.Defect defect : Defects.all()) {
            JsonNode base = Commission.read(commission.testPassport(defect.scope(), defect.base()));
            ObjectNode planted = defect.apply(base);
            String kind = defect.type() != null ? "vacuous" : "negative";
            String subject = defect.scope() + "-" + defect.base();
            // A passport of no matching type has no schema to fail: JSON Schema does not look at a type.
            if (defect.type() == null) {
                schema(kind, defect.name(), defect.scope(), defect.level(), subject, "", planted);
            }
            shapes(kind, defect.name(), defect.scope(), defect.level(), subject, "", planted, defect.type());
        }
    }

    private void judgeBoth(String kind, String control, String scope, String level, String subject, String input,
            JsonNode passport, String type) {
        schema(kind, control, scope, level, subject, input, passport);
        shapes(kind, control, scope, level, subject, input, passport, type);
    }

    private static String id(String gate, String kind, String control, String subject, String input) {
        return gate + "/" + kind + "/" + (control.isEmpty() ? "" : control + "/") + subject
            + (input.isEmpty() ? "" : "/" + input);
    }

    private void schema(String kind, String control, String scope, String level, String subject, String input,
            JsonNode passport) {
        SchemaGate.Verdict v = schemas.validate(scope, level, passport);
        add(new Observation(id("v1", kind, control, subject, input), "v1", kind, control,
            v.valid() ? "VALID" : "INVALID", -1, v.errors(), v.messages(), v.detail()));
    }

    private void shapes(String kind, String control, String scope, String level, String subject, String input,
            JsonNode passport, String type) {
        List<Path> files = new ArrayList<>("all".equals(level) ? commission.allShapes(scope) : commission.shapes(scope, level));
        files.addAll(commission.vocabularies());
        ShaclGate.Prepared prepared = shacl.prepare(files);
        Model data = ShaclGate.jsonLd(commission.frame(scope, passport, type).toString());
        ShaclGate.Verdict v = shacl.judge(data, prepared, false, e -> ShaclGate.messageOf(e, prepared.graph()),
            e -> false);
        add(new Observation(id("v2", kind, control, subject, input), "v2", kind, control, v.verdict(),
            v.focusNodes(), v.results(), v.messages(), v.detail()));
    }

    // -- core's own passports ----------------------------------------------------------------

    private void baseline(Path corpus) {
        JsonNode documents = Commission.read(corpus).get("documents");
        int found = 0;
        for (JsonNode entry : documents) {
            String label = entry.get("label").asString();
            if (!label.startsWith(BATTERY_LABEL)) continue;
            found++;
            String slug = label.toLowerCase().replaceAll("[^a-z0-9.]+", "-").replaceAll("^-|-$", "");
            JsonNode doc = entry.get("document");
            baselineV1(slug, doc);
            baselineV2(slug, doc);
            cirpass2.baseline(slug, doc, this::add);
        }
        // Without this, a renamed label would select nothing, and `--record` would then write an
        // empty baseline as if it were the truth.
        if (found == 0) {
            throw new IllegalStateException("no document in " + corpus + " is labelled \"" + BATTERY_LABEL
                + "…\": the corpus has changed how it names battery passports");
        }
    }

    /**
     * The Commission projection of each subgroup's battery passport, one document per access level. Each
     * document is judged as the subgroup and level it was projected for: by that level's JSON Schema (V1),
     * and by that level's shapes, framed through the subgroup's context chain (V2).
     */
    private void projected(Path corpus) {
        JsonNode projections = Commission.read(corpus).get("projections");
        int found = 0;
        if (projections != null) {
            for (JsonNode entry : projections) {
                found++;
                String sub = entry.get("subgroup").asString();
                String level = entry.get("level").asString();
                String subject = sub + "/" + level;
                JsonNode doc = entry.get("document");
                schema("projection", "", sub, level, subject, "", doc);
                shapes("projection", "", sub, level, subject, "", doc, null);
            }
        }
        // As with the baseline: a corpus that holds no projection must not let the run pass without them.
        if (found == 0) {
            throw new IllegalStateException("the corpus in " + corpus + " holds no \"projections\": the corpus"
                + " has changed how it carries the Commission projection");
        }
    }

    /** The passport as core emits it, against every subgroup's schema at every level. */
    private void baselineV1(String slug, JsonNode doc) {
        TreeSet<String> verdicts = new TreeSet<>(), messages = new TreeSet<>();
        int errors = 0;
        StringBuilder detail = new StringBuilder();
        for (String sub : Commission.SUBGROUPS) {
            for (String level : Commission.LEVELS) {
                SchemaGate.Verdict v = schemas.validate(sub, level, doc);
                verdicts.add(v.valid() ? "VALID" : "INVALID");
                messages.addAll(v.messages());
                errors += v.errors();
                detail.append(sub).append('/').append(level).append(": ").append(v.errors()).append(" errors; ");
            }
        }
        add(new Observation("v1/baseline/" + slug, "v1", "baseline", "", String.join("|", verdicts), -1, errors,
            messages, detail.toString()));
    }

    /**
     * Twice. {@code as-emitted}: core's JSON-LD with its own context, the way core publishes it.
     * {@code commission-context}: the same keys read through the Commission's context, which is
     * what a consumer holding the Commission's model and nothing else would do with them.
     */
    private void baselineV2(String slug, JsonNode doc) {
        Model emitted;
        try {
            emitted = ShaclGate.jsonLd(doc.toString());
        } catch (RuntimeException e) {
            add(error("v2/baseline/" + slug + "/as-emitted", "v2", e));
            emitted = null;
        }
        for (String form : List.of("as-emitted", "commission-context")) {
            TreeSet<String> verdicts = new TreeSet<>(), messages = new TreeSet<>();
            int focus = 0, results = 0;
            StringBuilder detail = new StringBuilder();
            for (String sub : Commission.SUBGROUPS) {
                for (String level : Commission.LEVELS) {
                    List<Path> files = new ArrayList<>(commission.shapes(sub, level));
                    files.addAll(commission.vocabularies());
                    ShaclGate.Prepared prepared = shacl.prepare(files);
                    Model data;
                    if ("as-emitted".equals(form)) {
                        if (emitted == null) continue;
                        data = emitted;
                    } else {
                        try {
                            data = ShaclGate.jsonLd(commission.frame(sub, withoutJsonLd(doc), null).toString());
                        } catch (RuntimeException e) {
                            verdicts.add("ERROR");
                            detail.append(sub).append('/').append(level).append(": ").append(e.getClass().getSimpleName())
                                .append("; ");
                            continue;
                        }
                    }
                    ShaclGate.Verdict v = shacl.judge(data, prepared, false,
                        e -> ShaclGate.messageOf(e, prepared.graph()), e -> false);
                    verdicts.add(v.verdict());
                    focus += v.focusNodes();
                    results += v.results();
                    messages.addAll(v.messages());
                    detail.append(sub).append('/').append(level).append(": ").append(v.verdict()).append(" focus=")
                        .append(v.focusNodes()).append("; ");
                }
            }
            if (!verdicts.isEmpty()) {
                add(new Observation("v2/baseline/" + slug + "/" + form, "v2", "baseline", "",
                    String.join("|", verdicts), focus, results, messages, detail.toString()));
            }
        }
    }

    /** The passport's own keys, without the JSON-LD framing core adds. */
    private static ObjectNode withoutJsonLd(JsonNode doc) {
        ObjectNode copy = ((ObjectNode) doc).deepCopy();
        copy.remove("@context");
        copy.remove("@type");
        copy.remove("@id");
        return copy;
    }

    static Observation error(String id, String gate, RuntimeException e) {
        TreeSet<String> messages = new TreeSet<>();
        messages.add(e.getClass().getSimpleName());
        return new Observation(id, gate, "baseline", "", "ERROR", -1, 0, messages, String.valueOf(e.getMessage()));
    }

    // -- reporting and the expected file -----------------------------------------------------

    private void write(Path file) throws IOException {
        ObjectNode root = Commission.JSON.createObjectNode();
        ObjectNode all = root.putObject("observations");
        for (Observation o : sorted().values()) {
            ObjectNode n = o.toJson();
            n.put("detail", o.detail());
            all.set(o.id(), n);
        }
        Files.writeString(file, Commission.JSON.writerWithDefaultPrettyPrinter().writeValueAsString(root) + "\n");
    }

    private Map<String, Observation> sorted() {
        Map<String, Observation> byId = new TreeMap<>();
        for (Observation o : observations) {
            if (byId.put(o.id(), o) != null) throw new IllegalStateException("two observations are named " + o.id());
        }
        return byId;
    }

    /** Check the controls, compare with the expected file, and print what happened. Returns success. */
    private boolean finish(Path expectedFile, boolean record) throws IOException {
        Map<String, Observation> byId = sorted();
        ObjectNode expected = (ObjectNode) Commission.read(expectedFile);

        List<String> failures = new ArrayList<>(Controls.check(byId.values(), expected.get("controls")));

        ObjectNode recorded = (ObjectNode) expected.get("observations");
        if (record) {
            ObjectNode fresh = Commission.JSON.createObjectNode();
            byId.values().forEach(o -> fresh.set(o.id(), o.toJson()));
            expected.set("observations", fresh);
            Files.writeString(expectedFile,
                Commission.JSON.writerWithDefaultPrettyPrinter().writeValueAsString(expected) + "\n");
            System.out.println("recorded " + byId.size() + " observations in " + expectedFile);
        } else {
            for (Observation o : byId.values()) {
                JsonNode want = recorded.get(o.id());
                if (want == null) {
                    failures.add("not in the expected file: " + o.id() + " = " + o.signature());
                } else if (!want.equals(o.toJson())) {
                    failures.add("differs from the expected file: " + o.id() + "\n    expected " + want
                        + "\n    observed " + o.toJson());
                }
            }
            for (String id : recorded.propertyNames()) {
                if (!byId.containsKey(id)) failures.add("expected but not observed: " + id);
            }
        }

        summary(byId.values());
        if (!failures.isEmpty()) {
            System.out.println();
            failures.forEach(f -> System.out.println("FAIL " + f));
            System.out.println("\n" + failures.size() + " failure(s)");
        }
        return failures.isEmpty();
    }

    private static void summary(Iterable<Observation> all) {
        Map<String, Integer> counts = new TreeMap<>();
        for (Observation o : all) counts.merge(o.gate() + " " + o.kind() + " " + o.verdict(), 1, Integer::sum);
        System.out.println("gate kind verdict: observations");
        counts.forEach((k, n) -> System.out.println("  " + k + ": " + n));
    }
}
