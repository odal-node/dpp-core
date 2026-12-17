package io.odalnode.oracle;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

import tools.jackson.databind.JsonNode;

/**
 * What this workspace itself declares, read from two files it produces, never from a list kept here.
 *
 * <ul>
 *   <li>{@code battery:} The product data of a battery passport, against the highest version of the
 *       battery JSON Schema under the schemas directory. A path is dotted from the root of
 *       {@code productGroupData}, with {@code []} for each array item, as {@code
 *       usageHistory.stateOfCharge[].stateOfChargePct}. A path through a {@code oneOf} or a
 *       {@code $ref} definition is declared when any alternative declares it. A {@code $ref} is followed
 *       by its whole JSON Pointer into the same schema, and any other form is refused. What this proves: the
 *       schema names that member at that position. It does not prove the member is required, nor that
 *       it has the CIRPASS-2 meaning.
 *   <li>{@code envelope:} The passport's own members, against the JSON-LD context the corpus carries as
 *       "the passport context". Core has no JSON Schema for the envelope. It has this context, whose
 *       nested terms core's own tests hold, in both directions, to what the serialiser writes for a
 *       passport with every member set; the context's top-level terms are the passport's own keys. A path is
 *       dotted from the passport root. The context does not say which members are arrays, so
 *       {@code []} is not written in an envelope path. What this proves: core's published context
 *       declares that key at that position. It does not prove a passport validates, or that its value means
 *       what CIRPASS-2's does. The members of {@code productGroupData} are the schema's, not the
 *       envelope's, and are left out.
 * </ul>
 */
final class CoreDeclarations {
    private static final Pattern VERSION = Pattern.compile("v(\\d+)\\.(\\d+)\\.(\\d+)\\.json");
    private static final String CONTEXT_LABEL = "the passport context";
    private static final String PRODUCT_DATA = "productGroupData";

    /** Schema keywords whose subschemas the walk reads. Anything that declares members differently is refused. */
    private static final Set<String> REFUSED = Set.of("anyOf", "allOf", "not", "if", "then", "else",
        "patternProperties", "dependencies", "dependentSchemas", "propertyNames", "unevaluatedProperties");

    final String schemaFile;
    private final Set<String> battery;
    private final Set<String> envelope;

    private CoreDeclarations(String schemaFile, Set<String> battery, Set<String> envelope) {
        this.schemaFile = schemaFile;
        this.battery = battery;
        this.envelope = envelope;
    }

    /** The highest battery schema version in {@code schemas}, and the passport context of {@code corpus}. */
    static CoreDeclarations read(Path schemas, JsonNode corpus) {
        Path latest = latest(schemas);
        JsonNode schema = Commission.read(latest);
        Set<String> battery = new TreeSet<>();
        schemaPaths(schema, schema, "", new ArrayList<>(), battery);
        if (battery.isEmpty()) throw new IllegalStateException(latest + " declares no member");
        return new CoreDeclarations(latest.getFileName().toString(), battery, contextPaths(corpus));
    }

    /** {@code null} when {@code path} is declared, else why not. */
    String undeclared(String path) {
        int colon = path.indexOf(':');
        if (colon < 0) return "it has no prefix, battery: or envelope:";
        String prefix = path.substring(0, colon), rest = path.substring(colon + 1);
        return switch (prefix) {
            case "battery" -> battery.contains(rest) ? null : schemaFile + " does not declare " + rest;
            case "envelope" -> envelope.contains(rest.replace("[]", "")) ? null
                : "the passport context does not declare " + rest;
            default -> "the prefix " + prefix + ": is neither battery: nor envelope:";
        };
    }

    int batteryPaths() {
        return battery.size();
    }

    int envelopePaths() {
        return envelope.size();
    }

    private static Path latest(Path schemas) {
        try (Stream<Path> files = Files.list(schemas)) {
            return files.filter(p -> VERSION.matcher(p.getFileName().toString()).matches())
                .max(Comparator.comparingInt((Path p) -> version(p)[0]).thenComparingInt(p -> version(p)[1])
                    .thenComparingInt(p -> version(p)[2]))
                .orElseThrow(() -> new IllegalStateException("no vMAJOR.MINOR.PATCH.json under " + schemas));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /** Major, minor and patch as numbers, so that v2.12.0 is above v2.9.0. */
    private static int[] version(Path file) {
        Matcher m = VERSION.matcher(file.getFileName().toString());
        m.matches();
        return new int[] {Integer.parseInt(m.group(1)), Integer.parseInt(m.group(2)), Integer.parseInt(m.group(3))};
    }

    // -- the battery schema ------------------------------------------------------------------

    /** Collect the dotted paths a (sub)schema declares beneath {@code prefix}; {@code refs} breaks a cycle. */
    private static void schemaPaths(JsonNode node, JsonNode root, String prefix, List<String> refs,
            Set<String> into) {
        // A property marked x-multilingual is a language map: an object whose keys are language tags the
        // document chooses, described by propertyNames and additionalProperties. It declares no member
        // of its own, and the path that names it was added by the property that holds it.
        if (node.path("x-multilingual").asBoolean(false)) return;
        for (String keyword : node.propertyNames()) {
            if (REFUSED.contains(keyword)) {
                throw new ShapePaths.Unhandled("the JSON Schema keyword " + keyword, "at " + (prefix.isEmpty() ? "the root" : prefix));
            }
        }
        if (node.path("additionalProperties").isObject()) {
            throw new ShapePaths.Unhandled("an additionalProperties schema", "at " + prefix);
        }
        JsonNode ref = node.path("$ref");
        if (ref.isString()) {
            // The whole pointer names the target, not its last segment: "#/$defs/x" and
            // "#/definitions/x" are different schemas. Only a pointer into this document is read.
            String pointer = ref.asString();
            if (!pointer.startsWith("#/")) {
                throw new ShapePaths.Unhandled("a $ref that is not a JSON Pointer into this schema (" + pointer + ")",
                    "at " + (prefix.isEmpty() ? "the root" : prefix));
            }
            if (refs.contains(pointer)) return;
            JsonNode target = root.at(pointer.substring(1));
            if (target.isMissingNode()) throw new IllegalStateException("a $ref to a location that is not there: " + pointer);
            refs.add(pointer);
            schemaPaths(target, root, prefix, refs, into);
            refs.removeLast();
        }
        for (JsonNode alternative : node.path("oneOf")) schemaPaths(alternative, root, prefix, refs, into);
        for (var member : node.path("properties").properties()) {
            String path = prefix.isEmpty() ? member.getKey() : prefix + "." + member.getKey();
            into.add(path);
            schemaPaths(member.getValue(), root, path, refs, into);
        }
        JsonNode items = node.path("items");
        if (items.isObject()) schemaPaths(items, root, prefix + "[]", refs, into);
    }

    // -- the passport context ------------------------------------------------------------------

    private static Set<String> contextPaths(JsonNode corpus) {
        Set<String> paths = new TreeSet<>();
        for (var term : passportTerms(corpus).properties()) {
            String key = term.getKey();
            // Keywords and the prefix declarations ("dpp": "https://...#") are not members.
            if (key.startsWith("@") || isNamespace(term.getValue()) || PRODUCT_DATA.equals(key)) continue;
            paths.add(key);
            scope(term.getValue().path("@context"), key, paths);
        }
        if (paths.isEmpty()) throw new IllegalStateException("the passport context declares no member");
        return paths;
    }

    /** The inline term map of the context labelled {@link #CONTEXT_LABEL}: its first object with "@version". */
    private static JsonNode passportTerms(JsonNode corpus) {
        for (JsonNode entry : corpus.path("contexts")) {
            if (!CONTEXT_LABEL.equals(entry.path("label").asString(""))) continue;
            for (JsonNode terms : entry.path("context")) {
                if (terms.isObject() && terms.has("@version")) return terms;
            }
        }
        throw new IllegalStateException("the corpus has no context labelled \"" + CONTEXT_LABEL + "\" with an inline term map");
    }

    private static boolean isNamespace(JsonNode definition) {
        return definition.isString() && definition.asString().startsWith("http")
            && (definition.asString().endsWith("#") || definition.asString().endsWith("/"));
    }

    private static void scope(JsonNode scope, String path, Set<String> into) {
        if (!scope.isObject()) return;
        for (var term : scope.properties()) {
            if (term.getKey().startsWith("@")) continue;
            String member = path + "." + term.getKey();
            into.add(member);
            scope(term.getValue().path("@context"), member, into);
        }
    }
}
