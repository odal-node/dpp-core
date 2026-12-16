package io.odalnode.oracle;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;

import com.networknt.schema.Error;
import com.networknt.schema.Schema;
import com.networknt.schema.SchemaLocation;
import com.networknt.schema.SchemaRegistry;
import com.networknt.schema.SpecificationVersion;
import com.networknt.schema.path.NodePath;
import tools.jackson.databind.JsonNode;

/**
 * The first gate: the Commission's JSON Schemas (draft 2020-12), one per scope and level.
 *
 * <p>The schemas {@code $ref} each other by absolute IRIs on a host that has no DNS record,
 * so every one is registered under its own {@code $id} from the fetched files, and the
 * registry is given nothing else to load. A reference the files do not satisfy fails the
 * run; nothing is ever fetched.
 *
 * <p>{@code format} is left to the draft's default, an annotation. The Commission's schemas
 * carry no assertion vocabulary of their own.
 *
 * <p>The schemas attach their message ids as a non-standard {@code "message": {"type":
 * "SEM-..."}} beside the keyword's subschema. A failure is given the id of the nearest such
 * annotation along its evaluation path, following {@code $ref}s; a {@code required} failure
 * takes the id of the missing property's own definition.
 */
final class SchemaGate {
    private final SchemaRegistry registry;
    private final Map<String, JsonNode> byId = new HashMap<>();
    private final Commission commission;

    SchemaGate(Commission commission) {
        this.commission = commission;
        Map<String, String> sources = new TreeMap<>();
        for (Path file : commission.allSchemas()) {
            try {
                String text = Files.readString(file);
                JsonNode schema = Commission.JSON.readTree(text);
                String id = schema.get("$id").asString();
                if (sources.put(id, text) != null) throw new IllegalStateException("two schemas carry the id " + id);
                byId.put(id, schema);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
        this.registry = SchemaRegistry.withDefaultDialect(SpecificationVersion.DRAFT_2020_12,
            builder -> builder.schemas(sources));
    }

    /** Judge {@code instance} against the schema of one scope and level. */
    Verdict validate(String scope, String level, JsonNode instance) {
        String id = Commission.read(commission.schema(scope, level)).get("$id").asString();
        Schema schema = registry.getSchema(SchemaLocation.of(id));
        List<Error> errors = schema.validate(instance);
        TreeSet<String> messages = new TreeSet<>();
        List<String> lines = new ArrayList<>();
        for (Error e : errors) {
            String message = messageId(id, e);
            messages.add(message);
            lines.add(e.getInstanceLocation() + " " + e.getKeyword() + " -> " + message);
        }
        return new Verdict(errors.isEmpty(), errors.size(), messages, String.join("; ", lines));
    }

    record Verdict(boolean valid, int errors, TreeSet<String> messages, String detail) {}

    private String messageId(String rootId, Error e) {
        // `required`: the id lives on the missing property's definition, beside the keyword.
        if ("required".equals(e.getKeyword()) && e.getProperty() != null && e.getSchemaNode() != null) {
            JsonNode holder = holderOf(rootId, e.getEvaluationPath());
            String own = idOf(holder == null ? null : holder.path("properties").path(e.getProperty()));
            if (own != null) return own;
        }
        String nearest = null;
        for (JsonNode node : visited(rootId, e.getEvaluationPath())) {
            String id = idOf(node);
            if (id != null) nearest = id;
        }
        return nearest != null ? nearest : "no-id:" + e.getKeyword();
    }

    private static String idOf(JsonNode node) {
        if (node == null || !node.isObject()) return null;
        JsonNode type = node.path("message").path("type");
        return type.isString() ? type.asString() : null;
    }

    /** The schema object that holds the failing keyword, found by walking the evaluation path. */
    private JsonNode holderOf(String rootId, NodePath path) {
        List<JsonNode> nodes = visited(rootId, path);
        return nodes.isEmpty() ? null : nodes.get(nodes.size() - 1);
    }

    /**
     * The schema objects an evaluation path passes through, outermost first. A path is
     * a chain of keywords and names ({@code /allOf/0/$ref/properties/x/required}), and
     * {@code $ref} hops to the referenced schema, so it can leave the document it began in.
     */
    private List<JsonNode> visited(String rootId, NodePath path) {
        List<JsonNode> out = new ArrayList<>();
        String docId = rootId;
        JsonNode node = byId.get(rootId);
        out.add(node);
        for (int i = 0; i < path.getNameCount() && node != null; i++) {
            String token = path.getName(i);
            if ("$ref".equals(token)) {
                String ref = node.path("$ref").asString("");
                int hash = ref.indexOf('#');
                String doc = hash < 0 ? ref : ref.substring(0, hash);
                if (!doc.isEmpty()) docId = doc;
                JsonNode target = byId.get(docId);
                if (target == null) return out;
                node = hash < 0 || hash == ref.length() - 1 ? target : target.at(ref.substring(hash + 1));
            } else if (node.isArray() && token.chars().allMatch(Character::isDigit)) {
                node = node.get(Integer.parseInt(token));
            } else {
                node = node.get(token);
            }
            if (node != null && node.isObject()) out.add(node);
        }
        return out;
    }
}
