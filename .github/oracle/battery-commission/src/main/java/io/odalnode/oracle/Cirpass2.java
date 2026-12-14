package io.odalnode.oracle;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

import org.apache.jena.rdf.model.Model;
import org.apache.jena.rdf.model.ModelFactory;
import org.apache.jena.rdf.model.Property;
import org.apache.jena.shacl.validation.ReportEntry;
import tools.jackson.databind.JsonNode;

/**
 * The third gate: CIRPASS-2's battery shapes 0.4.1 and carbon-footprint shapes (repository
 * {@code CIRPASS-2/ontologies-battery}, at the commit in {@code cirpass2-pins.txt}).
 *
 * <p>The shapes only load beside CIRPASS-2's ontology modules and its CORE ontology (the shapes
 * name classes those define); the CORE ontology comes from {@code CIRPASS-2/ontologies-docs}.
 * CIRPASS-2's own validator judges the same way, with the shapes, the ontologies and the data
 * under RDFS, so this gate does.
 *
 * <p>CIRPASS-2's model is a different one from the Commission's, with its own namespace
 * ({@code w3id.org/eudpp}) and its own root class. A passport in the Commission's model finds no focus
 * node here, and says so as {@code NOT_APPLICABLE}.
 *
 * <p>The CIRPASS-2 template asks for the recycled share of each metal and a carbon footprint, which
 * the Commission's battery model does not carry. A result about either is a template assumption and
 * not a defect of the data: it is reported, counted apart, and a judgement made only of such results
 * is {@code TEMPLATE_ASSUMPTIONS_ONLY}.
 */
final class Cirpass2 {
    private static final Pattern ATTRIBUTE = Pattern.compile("attribute (\\d+)");
    private static final Pattern ASSUMED = Pattern.compile("(?i)carbon footprint|\\brecycled\\b");
    private static final String EUDPP = "https://w3id.org/eudpp#";
    private static final List<String> EXAMPLES = List.of("ev", "industrial", "lmt");

    /** The three CIRPASS-2 planted defects: name, kind, the predicate whose every triple is removed. */
    private record Planted(String name, String kind, String predicate) {}

    private static final List<Planted> PLANTED = List.of(
        new Planted("no-unique-product-identifier", "negative", EUDPP + "hasUniqueProductIdentifier"),
        new Planted("no-recycled-content", "assumption", EUDPP + "materialRecycledContent"));

    private final Path inputs;
    private final ShaclGate shacl;
    private ShaclGate.Prepared prepared;

    Cirpass2(Path inputs, ShaclGate shacl) {
        this.inputs = inputs;
        this.shacl = shacl;
    }

    private ShaclGate.Prepared template() {
        if (prepared == null) {
            Path battery = inputs.resolve("cirpass-battery");
            List<Path> files = new ArrayList<>();
            files.add(battery.resolve("SHACL Shapes/battery-shapes.ttl"));
            files.add(battery.resolve("SHACL Shapes/battery-cf-shapes.ttl"));
            try (Stream<Path> ontology = Files.list(battery.resolve("Ontology"))) {
                ontology.filter(p -> p.toString().endsWith(".ttl")).sorted().forEach(files::add);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
            files.add(inputs.resolve("cirpass-docs/CORE/core-complete/ontology.ttl"));
            prepared = shacl.prepare(files);
        }
        return prepared;
    }

    void run(Commission commission, Consumer<Observation> sink) {
        Path examples = inputs.resolve("cirpass-battery/Examples");
        for (String name : EXAMPLES) {
            Path file = examples.resolve("example-" + name + "-battery.ttl");
            sink.accept(observe("positive", "", name, "", ShaclGate.turtle(file, ModelFactory.createDefaultModel())));
        }
        Path industrial = examples.resolve("example-industrial-battery.ttl");
        for (Planted defect : PLANTED) {
            Model data = ShaclGate.turtle(industrial, ModelFactory.createDefaultModel());
            Property predicate = data.createProperty(defect.predicate());
            if (!data.contains(null, predicate)) throw new IllegalStateException("the example has no " + predicate);
            data.removeAll(null, predicate, null);
            sink.accept(observe(defect.kind(), defect.name(), "industrial", "", data));
        }
        // The Commission's own conformant passports, in the Commission's model: nothing here targets them.
        for (String sub : Commission.SUBGROUPS) {
            JsonNode full = Commission.read(commission.testPassport(sub, "full"));
            Model data = ShaclGate.jsonLd(commission.frame(sub, full, null).toString());
            sink.accept(observe("vacuous", "commission-model", sub, "", data));
        }
    }

    /** Core's passport as core emits it, against the CIRPASS-2 shapes. */
    void baseline(String slug, JsonNode doc, Consumer<Observation> sink) {
        try {
            sink.accept(observe("baseline", "", slug, "", ShaclGate.jsonLd(doc.toString())));
        } catch (RuntimeException e) {
            sink.accept(BatteryCommissionOracle.error("v3/baseline/" + slug, "v3", e));
        }
    }

    private Observation observe(String kind, String control, String subject, String input, Model data) {
        ShaclGate.Prepared template = template();
        ShaclGate.Verdict v = shacl.judge(data, template, true, Cirpass2::idOf, e -> ASSUMED.matcher(text(e)).find());
        String id = "v3/" + kind + "/" + (control.isEmpty() ? "" : control + "/") + (kind.equals("positive") || kind.equals("negative")
            || kind.equals("assumption") ? "cirpass2/" : "") + subject;
        return new Observation(id, "v3", kind, control, v.verdict(), v.focusNodes(), v.results(), v.messages(),
            v.detail());
    }

    private static String text(ReportEntry e) {
        return e.message() == null ? "" : e.message();
    }

    /** A CIRPASS-2 shape's message names its attribute in the long list; that number is the id. */
    private static String idOf(ReportEntry e) {
        Matcher m = ATTRIBUTE.matcher(text(e));
        if (m.find()) return "attribute-" + m.group(1);
        String t = text(e);
        return t.isEmpty() ? "no-id:" + e.sourceConstraintComponent().getLocalName()
            : t.substring(0, Math.min(60, t.length()));
    }

}
