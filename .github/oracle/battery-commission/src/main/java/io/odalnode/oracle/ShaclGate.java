package io.odalnode.oracle;

import java.io.StringReader;
import java.nio.file.Path;
import java.util.Collection;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.function.Predicate;

import org.apache.jena.graph.Graph;
import org.apache.jena.graph.Node;
import org.apache.jena.rdf.model.Model;
import org.apache.jena.rdf.model.ModelFactory;
import org.apache.jena.rdf.model.RDFNode;
import org.apache.jena.riot.Lang;
import org.apache.jena.riot.RDFDataMgr;
import org.apache.jena.riot.RDFParser;
import org.apache.jena.shacl.ShaclValidator;
import org.apache.jena.shacl.Shapes;
import org.apache.jena.shacl.ValidationReport;
import org.apache.jena.shacl.parser.Shape;
import org.apache.jena.shacl.validation.ReportEntry;
import org.apache.jena.shacl.validation.VLib;

/**
 * The second and third gates: SHACL, judged by Jena.
 *
 * <p>Two things here exist because a shapes graph that finds nothing to judge reports
 * success, and a report that says "conforms" is then worth nothing.
 *
 * <ul>
 *   <li>A <b>focus node</b> counts only if the submitted data says something about it, so a
 *       shape that targets a fixed IRI of its own graph is not counted as having found data.
 *   <li>With no focus node, a conforming report is {@code NOT_APPLICABLE}, never valid.
 * </ul>
 *
 * <p>The data graph a shape is judged on is the submitted data together with the shapes and
 * vocabularies, because the shapes check values against the SKOS concept schemes (SPARQL
 * constraints over the vocabulary). With {@code inference} on, that union is closed under RDFS
 * first, which is how CIRPASS-2's own validator judges.
 */
final class ShaclGate {
    record Verdict(String verdict, int focusNodes, int results, int templateAssumptions,
            TreeSet<String> messages, String detail) {}

    /** A shapes graph, parsed once for every judgement made with it. */
    record Prepared(Model graph, Shapes shapes) {}

    private final Map<String, Prepared> cache = new HashMap<>();

    static Model jsonLd(String json) {
        Model model = ModelFactory.createDefaultModel();
        RDFParser.create().source(new StringReader(json)).lang(Lang.JSONLD11).parse(model);
        return model;
    }

    static Model turtle(Path file, Model into) {
        RDFDataMgr.read(into, file.toUri().toString(), Lang.TURTLE);
        return into;
    }

    Prepared prepare(List<Path> shapeAndVocabularyFiles) {
        return cache.computeIfAbsent(shapeAndVocabularyFiles.toString(), k -> {
            Model graph = ModelFactory.createDefaultModel();
            for (Path file : shapeAndVocabularyFiles) turtle(file, graph);
            return new Prepared(graph, Shapes.parse(graph.getGraph()));
        });
    }

    /**
     * @param ids     the id a report entry is known by (a message, or whatever stands in for one)
     * @param assumed which entries are a template's assumption and not a defect of the data
     */
    Verdict judge(Model data, Prepared prepared, boolean inference,
            java.util.function.Function<ReportEntry, String> ids, Predicate<ReportEntry> assumed) {
        Model union = ModelFactory.createUnion(data, prepared.graph());
        Graph graph = inference ? ModelFactory.createRDFSModel(union).getGraph() : union.getGraph();

        ValidationReport report = ShaclValidator.get().validate(prepared.shapes(), graph);

        Set<Node> focus = new HashSet<>();
        for (Shape shape : prepared.shapes().getTargetShapes()) {
            Collection<Node> nodes = VLib.focusNodes(graph, shape);
            for (Node n : nodes) if (data.getGraph().contains(n, Node.ANY, Node.ANY)) focus.add(n);
        }

        TreeSet<String> messages = new TreeSet<>();
        StringBuilder detail = new StringBuilder();
        int assumptions = 0;
        for (ReportEntry e : report.getEntries()) {
            boolean assumption = assumed.test(e);
            if (assumption) assumptions++;
            messages.add(ids.apply(e));
            detail.append(assumption ? "[assumption] " : "").append(ids.apply(e)).append(" path=")
                .append(e.resultPath()).append(" focus=").append(e.focusNode()).append("; ");
        }
        int results = report.getEntries().size();
        String verdict;
        if (results == 0) verdict = focus.isEmpty() ? "NOT_APPLICABLE" : "CONFORMS";
        else verdict = results == assumptions ? "TEMPLATE_ASSUMPTIONS_ONLY" : "VIOLATIONS";
        return new Verdict(verdict, focus.size(), results, assumptions, messages, detail.toString());
    }

    /** The {@code sh:message} of the entry, or of the shape it came from when the entry has none. */
    static String messageOf(ReportEntry e, Model shapes) {
        if (e.message() != null) return e.message();
        for (RDFNode m : shapes.listObjectsOfProperty(shapes.wrapAsResource(e.source()),
                shapes.createProperty("http://www.w3.org/ns/shacl#message")).toList()) {
            return m.asLiteral().getString();
        }
        return "no-id:" + e.sourceConstraintComponent().getLocalName();
    }
}
