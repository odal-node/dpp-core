package io.odalnode.oracle;

import java.util.SortedSet;

import tools.jackson.databind.node.ObjectNode;

/**
 * One judgement of one input by one gate.
 *
 * @param id         stable name, {@code gate/kind/subject/...}: what the expected file is keyed by
 * @param gate       {@code v1} (JSON Schema), {@code v2} (Commission shapes) or {@code v3} (CIRPASS-2 shapes)
 * @param kind       {@code positive}, {@code negative}, {@code vacuous} or {@code baseline}
 * @param control    the planted defect's name for negative and vacuous controls, else {@code ""}
 * @param verdict    {@code VALID}/{@code INVALID} (JSON Schema), {@code CONFORMS}/{@code VIOLATIONS}/
 *                   {@code NOT_APPLICABLE} (shapes), {@code TEMPLATE_ASSUMPTIONS_ONLY} (V3), or {@code ERROR}
 * @param focusNodes the number of distinct nodes of the submitted data that some shape targeted; -1 for a
 *                   gate with no focus nodes
 * @param results    how many violations the judge reported
 * @param messages   the distinct message ids those violations carry
 * @param detail     what a reader needs to follow the verdict (never compared)
 */
record Observation(String id, String gate, String kind, String control, String verdict, int focusNodes,
        int results, SortedSet<String> messages, String detail) {

    ObjectNode toJson() {
        ObjectNode o = Commission.JSON.createObjectNode();
        o.put("verdict", verdict);
        if (focusNodes >= 0) o.put("focusNodes", focusNodes);
        // How many results a baseline run reports grows with every field core adds; the verdict,
        // the focus nodes and which message ids appear are what the recorded baseline holds it to.
        if (!"baseline".equals(kind)) o.put("results", results);
        // One line each: a baseline names dozens of ids, and the file is read by people.
        o.put("messages", String.join(" ", messages));
        return o;
    }

    /** The part the expected file records: everything but the free-text detail. */
    String signature() {
        return verdict + " focus=" + focusNodes + " results=" + results + " messages=" + messages;
    }
}
