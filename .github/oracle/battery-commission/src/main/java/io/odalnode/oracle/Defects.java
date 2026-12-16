package io.odalnode.oracle;

import java.util.List;
import java.util.function.UnaryOperator;

import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * The planted defects: each is a small, named transformation of a passport the Commission
 * itself publishes as conformant. They are derived at run time from the fetched files, because
 * those files cannot be committed (EUPL-1.2 beside this repository's Apache-2.0).
 *
 * <p>A defect is only a control if its source passes first, so every base below is also a
 * positive control of the same gate. What each defect must be reported as is in
 * {@code expected.json}.
 */
final class Defects {
    /** The JSON-LD type a passport carries when it has to match no shape. */
    static final String UNRELATED_TYPE = "https://example.org/vocab#NotAPassport";

    /**
     * @param name     the control's name in {@code expected.json}
     * @param scope    the Commission scope whose passport is the base (a subgroup key)
     * @param base     {@code full} for the whole passport, or the level of the fragment
     * @param level    the level the defective passport is judged at
     * @param mutate   the transformation; never changes its argument
     * @param type     the JSON-LD root type, or null for the context's own
     */
    record Defect(String name, String scope, String base, String level, UnaryOperator<ObjectNode> mutate,
            String type) {
        ObjectNode apply(JsonNode passport) {
            return mutate.apply(((ObjectNode) passport).deepCopy());
        }
    }

    private static UnaryOperator<ObjectNode> remove(String key) {
        return o -> {
            if (o.remove(key) == null) throw new IllegalStateException("the base has no " + key);
            return o;
        };
    }

    /** Keep the first of the ten items of the waste information and drop the other nine. */
    private static ObjectNode wasteSingleItem(ObjectNode o) {
        ObjectNode waste = (ObjectNode) o.get("wasteBatteryPreventionManagementInfo");
        String keep = waste.propertyNames().iterator().next();
        for (String name : List.copyOf(waste.propertyNames())) if (!name.equals(keep)) waste.remove(name);
        return o;
    }

    /** The shape core stores today: one text where the Commission wants ten items. */
    private static ObjectNode wasteAsText(ObjectNode o) {
        o.put("wasteBatteryPreventionManagementInfo", "Return spent batteries to a collection point.");
        return o;
    }

    static List<Defect> all() {
        return List.of(
            // The content specification identifiers: SEM-MSG-009.
            new Defect("no-content-specification-ids", "evb", "pub", "pub", remove("contentSpecificationIds"), null),
            new Defect("no-content-specification-ids", "ind", "pub", "pub", remove("contentSpecificationIds"), null),
            new Defect("no-content-specification-ids", "lmt", "pub", "pub", remove("contentSpecificationIds"), null),
            new Defect("no-content-specification-ids-restricted", "ind", "res1", "res1", remove("contentSpecificationIds"), null),
            // Ten required end-user items of waste information.
            new Defect("waste-information-one-item", "evb", "pub", "pub", Defects::wasteSingleItem, null),
            new Defect("waste-information-one-item", "ind", "pub", "pub", Defects::wasteSingleItem, null),
            new Defect("waste-information-one-item", "lmt", "pub", "pub", Defects::wasteSingleItem, null),
            new Defect("waste-information-as-text", "ind", "pub", "pub", Defects::wasteAsText, null),
            // Self-discharge, required for LMT batteries: SEM-BAT-MSG-078.
            new Defect("no-self-discharging-rate", "lmt", "res3", "res3", remove("selfDischargingRateSet"), null),
            new Defect("no-self-discharging-rate", "lmt", "full", "res3", remove("selfDischargingRateSet"), null),
            // A passport of a type no shape targets: a shapes graph that finds nothing to judge.
            new Defect("no-matching-type", "ind", "pub", "pub", o -> o, UNRELATED_TYPE));
    }

    private Defects() {}
}
