package io.odalnode.oracle;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;

import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;
import tools.jackson.databind.node.ObjectNode;

/**
 * Where everything sits inside the European Commission's "DPP Registry - Semantic
 * Data Artifacts" ZIP (core 1.0.0 and batteries 1.0.0 with the evb, ind and lmt
 * subgroups), and how a plain-JSON passport becomes RDF with the ZIP's own JSON-LD
 * contexts.
 *
 * <p>A scope is one of {@code core}, {@code batteries} (the battery model without a
 * subgroup) or a subgroup key. A level is {@code pub}, {@code res1}, {@code res2} or
 * {@code res3}. The Commission publishes one schema and one shapes file per scope and
 * level, and no combined one.
 */
final class Commission {
    static final ObjectMapper JSON = JsonMapper.builder().build();
    static final List<String> SUBGROUPS = List.of("evb", "ind", "lmt");
    static final List<String> LEVELS = List.of("pub", "res1", "res2", "res3");

    private final Path root;

    Commission(Path root) {
        this.root = root;
    }

    private Path batteries() {
        return root.resolve("product/batteries/1.0.0");
    }

    private Path subgroup(String sub) {
        return root.resolve("product/batteries/subgroup/" + sub + "/1.0.0");
    }

    /** Every JSON Schema in the ZIP, for the local schema registry. */
    List<Path> allSchemas() {
        return find(".schema.json");
    }

    Path schema(String scope, String level) {
        return switch (scope) {
            case "core" -> root.resolve("core/1.0.0/schemas/core.schema.json");
            case "batteries" -> batteries().resolve("schemas/" + level + "-batteries.schema.json");
            default -> subgroup(scope).resolve("schemas/" + level + "-" + scope + ".schema.json");
        };
    }

    Path testPassport(String scope, String level) {
        return switch (scope) {
            case "core" -> root.resolve("core/1.0.0/tests/conforms/core.json");
            case "batteries" -> batteries().resolve("tests/conforms/" + level + "-batteries.json");
            default -> subgroup(scope).resolve("tests/conforms/"
                + ("full".equals(level) ? "" : level + "-") + "batteries-" + scope + ".json");
        };
    }

    private Path coreShapes() {
        return root.resolve("core/1.0.0/shapes/core-shapes.ttl");
    }

    private Path commonShapes() {
        return root.resolve("core/1.0.0/shapes/common-shapes.ttl");
    }

    /**
     * The shapes that judge one level of one scope.
     *
     * <p>The public level is a whole passport, so it carries the core shapes. A restricted
     * level is a fragment (the Commission's own restricted-level test passports hold the
     * content specification identifiers and that level's data points, and not the core
     * data points), so it does not. The common shapes are helpers that the others refer
     * to, and one of them rejects keys the contexts do not define.
     */
    List<Path> shapes(String scope, String level) {
        List<Path> out = new ArrayList<>();
        boolean pub = "pub".equals(level);
        if ("core".equals(scope)) {
            out.add(coreShapes());
        } else {
            if (pub) out.add(coreShapes());
            out.add(batteries().resolve("shapes/" + level + "-batteries-shapes.ttl"));
            if (!"batteries".equals(scope)) {
                out.add(subgroup(scope).resolve("shapes/" + level + "-" + scope + "-shapes.ttl"));
            }
        }
        out.add(commonShapes());
        return out;
    }

    /** Every shapes file that applies to a scope, all levels together. */
    List<Path> allShapes(String scope) {
        List<Path> out = new ArrayList<>();
        out.add(coreShapes());
        out.add(commonShapes());
        for (String level : LEVELS) {
            out.add(batteries().resolve("shapes/" + level + "-batteries-shapes.ttl"));
            if (!"batteries".equals(scope)) {
                out.add(subgroup(scope).resolve("shapes/" + level + "-" + scope + "-shapes.ttl"));
            }
        }
        return out;
    }

    /** The core and battery vocabularies: SKOS code lists, the error-code concepts, the terms. */
    List<Path> vocabularies() {
        List<Path> out = new ArrayList<>();
        for (Path dir : List.of(root.resolve("core/1.0.0/vocabs"), batteries().resolve("vocabs"))) {
            try (Stream<Path> files = Files.list(dir)) {
                files.filter(p -> p.toString().endsWith(".ttl")).sorted().forEach(out::add);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
        return out;
    }

    private Path context(String scope) {
        return switch (scope) {
            case "core" -> root.resolve("core/1.0.0/contexts/core-context.jsonld");
            case "batteries" -> batteries().resolve("contexts/batteries-context.jsonld");
            default -> subgroup(scope).resolve("contexts/" + scope + "-context.jsonld");
        };
    }

    /**
     * A plain-JSON passport as a JSON-LD document, framed by the scope's own context.
     *
     * <p>Each context file is {@code {"@context": {...}, "@type": "dpp:DigitalProductPassport"}}
     * and {@code @import}s its parent (subgroup, then batteries, then core). The import chain
     * is resolved here as JSON-LD 1.1 defines {@code @import}: the importing context's own
     * terms win, and the imported ones fill in the rest. The root {@code @type} is the one the
     * context file carries, or {@code typeOverride} when a control needs a different one.
     */
    ObjectNode frame(String scope, JsonNode passport, String typeOverride) {
        Path ctx = context(scope);
        ObjectNode doc = JSON.createObjectNode();
        doc.set("@context", flatContext(ctx));
        doc.put("@type", typeOverride != null ? typeOverride : read(ctx).get("@type").asString());
        passport.properties().forEach(e -> {
            if (!"@context".equals(e.getKey())) doc.set(e.getKey(), e.getValue());
        });
        return doc;
    }

    private ObjectNode flatContext(Path file) {
        ObjectNode own = ((ObjectNode) read(file).get("@context")).deepCopy();
        JsonNode imported = own.remove("@import");
        if (imported == null) return own;
        ObjectNode merged = flatContext(file.getParent().resolve(imported.asString()).normalize());
        merged.setAll(own);
        return merged;
    }

    static JsonNode read(Path file) {
        return JSON.readTree(file.toFile());
    }

    private List<Path> find(String suffix) {
        try (Stream<Path> files = Files.walk(root)) {
            return files.filter(p -> p.toString().endsWith(suffix)).sorted().toList();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
