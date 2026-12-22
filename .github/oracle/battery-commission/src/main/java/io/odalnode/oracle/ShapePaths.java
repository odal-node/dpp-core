package io.odalnode.oracle;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.SortedMap;
import java.util.TreeMap;
import java.util.regex.Pattern;

import org.apache.jena.rdf.model.Model;
import org.apache.jena.rdf.model.ModelFactory;
import org.apache.jena.rdf.model.RDFList;
import org.apache.jena.rdf.model.RDFNode;
import org.apache.jena.rdf.model.Resource;
import org.apache.jena.rdf.model.Statement;
import org.apache.jena.shacl.Shapes;
import org.apache.jena.shacl.parser.Shape;
import org.apache.jena.vocabulary.RDF;

/**
 * The property paths of a SHACL shapes graph, computed from the graph and never from a list.
 *
 * <p>This class is the one definition of the algorithm. {@code README.md} states it in words;
 * the two must agree.
 *
 * <ol>
 *   <li><b>Roots.</b> Each active (not {@code sh:deactivated}) node shape that Jena reports as a
 *       target shape, which is what the third gate judges with, is a root once for each of its
 *       targets. A root is named by its target: {@code bat:Battery} for {@code sh:targetClass},
 *       {@code objectsOf(dpp:p)} for {@code sh:targetObjectsOf}, and likewise {@code subjectsOf(...)}
 *       and {@code node(...)}. A root that another root reaches by step 3, and that does not reach that
 *       root back, is not a path of its own: the path that reached it is. Roots that reach each other
 *       are all kept.
 *   <li><b>Paths.</b> Each {@code sh:property} of a shape is one path: the root's name, then the
 *       {@code sh:path} IRIs in order, compacted with the prefixes the shapes declare and joined
 *       by {@code /}. A sequence path contributes its IRIs in order. An {@code sh:alternativePath}
 *       is one step, written {@code (a|b)} with its IRIs sorted: the data point is the union of
 *       the alternatives, and no single alternative is the point. When the property's
 *       {@code sh:qualifiedValueShape} names a {@code sh:class}, the last step carries it as
 *       {@code step[class]}, because shapes distinguish the items one property holds by that class.
 *       Paths that come out the same are one path.
 *   <li><b>Recursion.</b> From a path, the walk continues into the property's {@code sh:node}
 *       shapes, its {@code sh:qualifiedValueShape}, its nested {@code sh:property}, and every
 *       active node shape whose {@code sh:targetClass} is the property's {@code sh:class} (or the
 *       qualified shape's), exactly, with no subclass reasoning. It also continues into every
 *       active shape that has {@code sh:targetObjectsOf} an IRI of the path, at the node that
 *       step reaches. A shape already being walked on the current chain is not entered again,
 *       so a cycle ends.
 *   <li><b>Branches.</b> The members of {@code sh:or} are walked as further shapes of the same
 *       node. The shape under {@code sh:not} is walked too, but is negated: what it names is a
 *       path of the shapes and a requirement of none.
 *   <li><b>Requires.</b> A path is required when some property shape that names it, outside
 *       {@code sh:not}, has {@code sh:minCount} or {@code sh:qualifiedMinCount} of 1 or more. That
 *       is the whole definition: it is the shapes' own cardinality, read as written. It does not say
 *       for which battery category, or under which condition the member of an {@code sh:or} applies.
 *   <li><b>Refusals.</b> The walk fails, naming the construct and where it was found, on anything
 *       it does not handle: an {@code sh:} term on a shape that is not listed here, a path that is
 *       an inverse, a repeated one, or anything but an IRI, a sequence of them or an alternative of
 *       them, and a target the walk cannot name. Nothing is skipped silently.
 * </ol>
 */
final class ShapePaths {
    static final String SH = "http://www.w3.org/ns/shacl#";

    /** SHACL terms the walk reads. */
    private static final Set<String> WALKED = Set.of("property", "path", "or", "not", "node", "class",
        "qualifiedValueShape", "minCount", "qualifiedMinCount", "deactivated", "targetClass", "targetObjectsOf",
        "targetNode", "targetSubjectsOf");

    /** SHACL terms that constrain a value or annotate, and open no path of their own. */
    private static final Set<String> NO_PATH = Set.of("maxCount", "qualifiedMaxCount", "datatype", "in",
        "hasValue", "pattern", "minInclusive", "message", "severity");

    /** The SHACL terms that make a path something other than an IRI or a plain sequence and alternative of IRIs. */
    private static final Set<String> PATH_OPERATORS = Set.of("inversePath", "zeroOrMorePath", "oneOrMorePath",
        "zeroOrOnePath");

    private static final Pattern LOCAL = Pattern.compile("[A-Za-z0-9_][A-Za-z0-9_.-]*");

    /** The walk met something it does not handle. {@link #construct} names it, as {@code sh:inversePath}. */
    static final class Unhandled extends IllegalStateException {
        final String construct;

        Unhandled(String construct, String where) {
            super("unhandled construct: " + construct + " " + where);
            this.construct = construct;
        }
    }

    /** What the shapes say about one path. */
    record Fact(boolean requires) {}

    /** A shape with the name of one of its targets. */
    private record Root(Resource shape, String name) {}

    /** One step of a path: its text, and the IRIs it stands for. */
    private record Step(String text, List<String> iris) {}

    private final Model graph;
    private final Map<String, String> prefixes;
    private final Map<Resource, List<Root>> targetedByClass = new HashMap<>();
    private final Map<String, List<Resource>> targetedByObjectsOf = new HashMap<>();
    private final Set<Resource> rootShapes = new LinkedHashSet<>();
    /** For each root shape, the other root shapes its walk entered. */
    private final Map<Resource, Set<Resource>> reaches = new HashMap<>();

    private ShapePaths(Model graph, Map<String, String> prefixes) {
        this.graph = graph;
        this.prefixes = prefixes;
    }

    /**
     * The paths of the shapes in {@code files}, with whether each is required.
     *
     * <p>The files are read together, as the third gate reads them, and their prefixes are the ones
     * they declare: two files that give one prefix two namespaces are refused.
     */
    static SortedMap<String, Fact> enumerate(List<Path> files) {
        Model graph = ModelFactory.createDefaultModel();
        Map<String, String> prefixes = new HashMap<>();
        for (Path file : files) {
            Model one = ShaclGate.turtle(file, ModelFactory.createDefaultModel());
            one.getNsPrefixMap().forEach((prefix, namespace) -> {
                String earlier = prefixes.put(prefix, namespace);
                if (earlier != null && !earlier.equals(namespace)) {
                    throw new IllegalStateException("the shapes give the prefix " + prefix + ": two namespaces, "
                        + earlier + " and " + namespace);
                }
            });
            graph.add(one);
        }
        return new ShapePaths(graph, prefixes).enumerate(Shapes.parse(graph.getGraph()));
    }

    /** The same walk over a shapes graph given as Turtle; for the controls that plant a construct. */
    static SortedMap<String, Fact> enumerateTurtle(String turtle) {
        Model graph = ModelFactory.createDefaultModel();
        graph.read(new java.io.StringReader(turtle), null, "TURTLE");
        return new ShapePaths(graph, new HashMap<>(graph.getNsPrefixMap())).enumerate(Shapes.parse(graph.getGraph()));
    }

    private SortedMap<String, Fact> enumerate(Shapes shapes) {
        List<Root> roots = new ArrayList<>();
        for (Shape shape : shapes.getTargetShapes()) {
            if (shape.deactivated()) continue;
            Resource node = graph.wrapAsResource(shape.getShapeNode());
            int before = roots.size();
            roots.addAll(rootsOf(node));
            if (roots.size() == before) {
                throw new Unhandled("a target other than sh:targetClass, sh:targetObjectsOf, sh:targetSubjectsOf or"
                    + " sh:targetNode", "on " + describe(node));
            }
            rootShapes.add(node);
        }
        // Every active shape a path can enter by its target, found once, so the walk is a lookup.
        for (Statement s : graph.listStatements(null, graph.createProperty(SH, "targetClass"), (RDFNode) null).toList()) {
            if (isActive(s.getSubject()) && rootShapes.contains(s.getSubject())) {
                targetedByClass.computeIfAbsent(s.getObject().asResource(), k -> new ArrayList<>())
                    .add(new Root(s.getSubject(), compact(s.getObject().asResource().getURI())));
            }
        }
        for (Statement s : graph.listStatements(null, graph.createProperty(SH, "targetObjectsOf"), (RDFNode) null).toList()) {
            if (isActive(s.getSubject()) && rootShapes.contains(s.getSubject())) {
                targetedByObjectsOf.computeIfAbsent(s.getObject().asResource().getURI(), k -> new ArrayList<>())
                    .add(s.getSubject());
            }
        }

        Map<Root, SortedMap<String, Fact>> perRoot = new java.util.LinkedHashMap<>();
        for (Root root : roots) {
            SortedMap<String, Fact> found = new TreeMap<>();
            walk(root.shape(), root.name(), false, new ArrayList<>(List.of(root.shape())), found, root.shape());
            perRoot.put(root, found);
        }
        SortedMap<String, Fact> all = new TreeMap<>();
        for (Map.Entry<Root, SortedMap<String, Fact>> e : perRoot.entrySet()) {
            if (coveredByAnother(e.getKey().shape())) continue;
            e.getValue().forEach((path, fact) -> all.merge(path, fact, (a, b) -> new Fact(a.requires() || b.requires())));
        }
        if (all.isEmpty()) throw new IllegalStateException("the shapes graph has no path");
        return all;
    }

    /** Whether a root above this one reaches it, and it does not reach back: a cycle of roots keeps all of them. */
    private boolean coveredByAnother(Resource shape) {
        for (Map.Entry<Resource, Set<Resource>> other : reaches.entrySet()) {
            if (!other.getKey().equals(shape) && other.getValue().contains(shape)
                    && !reaches.getOrDefault(shape, Set.of()).contains(other.getKey())) {
                return true;
            }
        }
        return false;
    }

    private boolean isActive(Resource shape) {
        return !graph.contains(shape, graph.createProperty(SH, "deactivated"), graph.createTypedLiteral(true));
    }

    private List<Root> rootsOf(Resource node) {
        List<Root> roots = new ArrayList<>();
        for (Statement s : node.listProperties().toList()) {
            String p = s.getPredicate().getURI();
            if (!p.startsWith(SH)) continue;
            switch (p.substring(SH.length())) {
                case "targetClass" -> roots.add(new Root(node, compact(s.getObject().asResource().getURI())));
                case "targetObjectsOf" -> roots.add(new Root(node,
                    "objectsOf(" + compact(s.getObject().asResource().getURI()) + ")"));
                case "targetSubjectsOf" -> roots.add(new Root(node,
                    "subjectsOf(" + compact(s.getObject().asResource().getURI()) + ")"));
                case "targetNode" -> roots.add(new Root(node, "node(" + (s.getObject().isURIResource()
                    ? compact(s.getObject().asResource().getURI()) : s.getObject().toString()) + ")"));
                default -> {}
            }
        }
        return roots;
    }

    /**
     * Walk one shape at {@code prefix}. {@code chain} holds the shapes being walked, so a cycle ends,
     * and {@code origin} is the root the walk began at.
     */
    private void walk(Resource shape, String prefix, boolean negated, List<Resource> chain,
            SortedMap<String, Fact> found, Resource origin) {
        for (Statement s : shape.listProperties().toList()) {
            String p = s.getPredicate().getURI();
            if (!p.startsWith(SH)) continue;
            String term = p.substring(SH.length());
            if (!WALKED.contains(term) && !NO_PATH.contains(term)) {
                throw new Unhandled("sh:" + term, "on " + describe(shape) + " at " + prefix);
            }
        }
        if (!isActive(shape)) return;

        // A node shape's own sh:property members, sh:or branches, sh:not shape and sh:node shapes.
        if (!shape.hasProperty(graph.createProperty(SH, "path"))) {
            members(shape, prefix, negated, chain, found, origin);
            return;
        }

        List<Step> steps = steps(shape.getPropertyResourceValue(graph.createProperty(SH, "path")), shape, prefix);
        Resource qualified = shape.getPropertyResourceValue(graph.createProperty(SH, "qualifiedValueShape"));
        List<String> classes = new ArrayList<>();
        classOf(shape, classes);
        if (qualified != null) classOf(qualified, classes);

        // The class a qualified value shape names is part of the last step's name.
        String qualifier = qualified == null ? null : single(qualified, "class");
        List<String> texts = new ArrayList<>();
        for (Step step : steps) texts.add(step.text());
        if (qualifier != null) texts.set(texts.size() - 1, texts.getLast() + "[" + compact(qualifier) + "]");
        String full = prefix + "/" + String.join("/", texts);

        boolean requires = !negated && (count(shape, "minCount") >= 1 || count(shape, "qualifiedMinCount") >= 1);
        found.merge(full, new Fact(requires), (a, b) -> new Fact(a.requires() || b.requires()));

        // The shapes that apply at the node each step reaches.
        String reachedAt = prefix;
        for (int i = 0; i < steps.size(); i++) {
            reachedAt = reachedAt + "/" + (i == steps.size() - 1 ? texts.get(i) : steps.get(i).text());
            for (String iri : steps.get(i).iris()) {
                for (Resource target : targetedByObjectsOf.getOrDefault(iri, List.of())) {
                    enter(target, reachedAt, negated, chain, found, origin);
                }
            }
        }

        // The shapes that apply to the value: by node, by qualified shape, by nested property, by class.
        members(shape, full, negated, chain, found, origin);
        if (qualified != null) enter(qualified, full, negated, chain, found, origin);
        for (String cls : classes) {
            for (Root target : targetedByClass.getOrDefault(graph.createResource(cls), List.of())) {
                enter(target.shape(), full, negated, chain, found, origin);
            }
        }
    }

    /** The sh:property, sh:or, sh:not and sh:node members of a shape. */
    private void members(Resource shape, String prefix, boolean negated, List<Resource> chain,
            SortedMap<String, Fact> found, Resource origin) {
        for (RDFNode o : objects(shape, "property")) enter(o.asResource(), prefix, negated, chain, found, origin);
        for (RDFNode o : objects(shape, "node")) enter(o.asResource(), prefix, negated, chain, found, origin);
        for (RDFNode o : objects(shape, "not")) enter(o.asResource(), prefix, true, chain, found, origin);
        for (RDFNode o : objects(shape, "or")) {
            for (RDFNode branch : o.as(RDFList.class).asJavaList()) {
                enter(branch.asResource(), prefix, negated, chain, found, origin);
            }
        }
    }

    private void enter(Resource shape, String prefix, boolean negated, List<Resource> chain,
            SortedMap<String, Fact> found, Resource origin) {
        if (chain.contains(shape)) return;
        if (rootShapes.contains(shape) && !shape.equals(origin) && isActive(shape)) {
            reaches.computeIfAbsent(origin, k -> new HashSet<>()).add(shape);
        }
        chain.add(shape);
        try {
            walk(shape, prefix, negated, chain, found, origin);
        } finally {
            chain.removeLast();
        }
    }

    private List<Step> steps(Resource path, Resource shape, String prefix) {
        List<Step> steps = new ArrayList<>();
        addSteps(path, steps, shape, prefix);
        return steps;
    }

    private void addSteps(RDFNode path, List<Step> steps, Resource shape, String prefix) {
        if (path.isURIResource()) {
            steps.add(new Step(compact(path.asResource().getURI()), List.of(path.asResource().getURI())));
            return;
        }
        Resource r = path.asResource();
        if (r.hasProperty(RDF.first)) {
            for (RDFNode element : r.as(RDFList.class).asJavaList()) addSteps(element, steps, shape, prefix);
            return;
        }
        for (String operator : PATH_OPERATORS) {
            if (r.hasProperty(graph.createProperty(SH, operator))) {
                throw new Unhandled("sh:" + operator, "in the path of " + describe(shape) + " at " + prefix);
            }
        }
        if (r.hasProperty(graph.createProperty(SH, "alternativePath"))) {
            List<String> iris = new ArrayList<>();
            for (RDFNode alternative : r.getPropertyResourceValue(graph.createProperty(SH, "alternativePath"))
                    .as(RDFList.class).asJavaList()) {
                if (!alternative.isURIResource()) {
                    throw new Unhandled("an sh:alternativePath member that is not an IRI",
                        "in the path of " + describe(shape) + " at " + prefix);
                }
                iris.add(alternative.asResource().getURI());
            }
            List<String> texts = new ArrayList<>(iris.stream().map(this::compact).toList());
            texts.sort(null);
            steps.add(new Step("(" + String.join("|", texts) + ")", iris));
            return;
        }
        throw new Unhandled("a path that is not an IRI, a sequence or an alternative",
            "in " + describe(shape) + " at " + prefix);
    }

    private int count(Resource shape, String term) {
        Statement s = shape.getProperty(graph.createProperty(SH, term));
        return s == null ? 0 : s.getObject().asLiteral().getInt();
    }

    private List<RDFNode> objects(Resource shape, String term) {
        return graph.listObjectsOfProperty(shape, graph.createProperty(SH, term)).toList();
    }

    /** The sh:class values of a shape; the walk enters the shapes that target them. */
    private void classOf(Resource shape, List<String> into) {
        for (RDFNode o : objects(shape, "class")) {
            if (!o.isURIResource()) throw new Unhandled("an sh:class that is not an IRI", "on " + describe(shape));
            into.add(o.asResource().getURI());
        }
    }

    private String single(Resource shape, String term) {
        List<RDFNode> values = objects(shape, term);
        if (values.size() > 1) throw new Unhandled(values.size() + " values of sh:" + term, "on " + describe(shape));
        return values.isEmpty() ? null : values.get(0).asResource().getURI();
    }

    /** {@code prefix:local} with the longest namespace the shapes declare, else {@code <iri>}. */
    String compact(String iri) {
        String best = null;
        for (Map.Entry<String, String> e : prefixes.entrySet()) {
            if (iri.startsWith(e.getValue()) && LOCAL.matcher(iri.substring(e.getValue().length())).matches()
                    && (best == null || e.getValue().length() > prefixes.get(best).length())) {
                best = e.getKey();
            }
        }
        return best == null ? "<" + iri + ">" : best + ":" + iri.substring(prefixes.get(best).length());
    }

    private String describe(Resource shape) {
        return shape.isURIResource() ? compact(shape.getURI()) : "a blank-node shape (" + shape + ")";
    }
}
