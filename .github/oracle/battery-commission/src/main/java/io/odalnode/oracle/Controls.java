package io.odalnode.oracle;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Set;

import tools.jackson.databind.JsonNode;

/**
 * What a control has to come out as, read from the {@code controls} section of
 * {@code expected.json}. These are rules and not recorded outcomes: a positive control that
 * stops passing, or a planted defect that stops failing, fails the run whatever the recorded
 * outcomes say, so re-recording the outcomes can never hide a control that has gone wrong.
 *
 * <ul>
 *   <li>{@code positive}: per gate, the verdict a conformant passport must get; for a gate with focus
 *       nodes, at least {@code minFocusNodes} of them, because a pass over nothing is not a pass.
 *   <li>{@code negative}: per defect and gate, the message ids the judgement must include. A gate
 *       with no entry for a defect is not asked to catch it.
 *   <li>{@code vacuous}: per control and gate, the verdict an input that matches nothing must get.
 *   <li>{@code assumption}: per control and gate, the message ids and the verdict of an input whose
 *       only differences are ones a template assumes.
 * </ul>
 */
final class Controls {
    private static final Set<String> FAILING = Set.of("INVALID", "VIOLATIONS");

    static List<String> check(Collection<Observation> observations, JsonNode rules) {
        List<String> failures = new ArrayList<>();
        int minFocus = rules.get("positive").get("minFocusNodes").asInt();
        int seen = 0;
        for (Observation o : observations) {
            switch (o.kind()) {
                case "positive" -> {
                    seen++;
                    String want = rules.get("positive").path(o.gate()).asString("");
                    if (!want.equals(o.verdict())) {
                        failures.add("positive control " + o.id() + " is " + o.verdict() + ", must be " + want
                            + " " + o.messages());
                    } else if (o.focusNodes() >= 0 && o.focusNodes() < minFocus) {
                        failures.add("positive control " + o.id() + " has " + o.focusNodes() + " focus nodes");
                    }
                }
                case "negative" -> {
                    seen++;
                    JsonNode want = rules.get("negative").path(o.control()).path(o.gate());
                    if (want.isMissingNode()) continue;
                    if (!FAILING.contains(o.verdict())) {
                        failures.add("planted defect " + o.id() + " is " + o.verdict() + ", must fail");
                    }
                    for (JsonNode id : want) {
                        if (!o.messages().contains(id.asString())) {
                            failures.add("planted defect " + o.id() + " lacks the message id " + id.asString()
                                + ", has " + o.messages());
                        }
                    }
                }
                case "vacuous" -> {
                    seen++;
                    String want = rules.get("vacuous").path(o.control()).path(o.gate()).asString("");
                    if (!want.equals(o.verdict())) {
                        failures.add("vacuous control " + o.id() + " is " + o.verdict() + ", must be " + want);
                    }
                }
                case "assumption" -> {
                    seen++;
                    JsonNode want = rules.get("assumption").path(o.control()).path(o.gate());
                    if (!"TEMPLATE_ASSUMPTIONS_ONLY".equals(o.verdict())) {
                        failures.add("template-assumption control " + o.id() + " is " + o.verdict());
                    }
                    for (JsonNode id : want) {
                        if (!o.messages().contains(id.asString())) {
                            failures.add("template-assumption control " + o.id() + " lacks " + id.asString());
                        }
                    }
                }
                default -> {}
            }
        }
        if (seen == 0) failures.add("no control was run");
        return failures;
    }

    private Controls() {}
}
