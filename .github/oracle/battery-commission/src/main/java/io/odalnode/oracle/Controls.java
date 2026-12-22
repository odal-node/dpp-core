package io.odalnode.oracle;

import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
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
 *   <li>{@code crosswalk}: per gate, the verdict the committed crosswalk must get, {@code CONSISTENT}. Like the
 *       positive controls, it holds whatever the recorded outcomes say.
 *   <li>{@code tracked}: the gaps a projected document may still fail on, one rule per gap, each naming
 *       the open GitHub issues that track it and the message ids it accounts for. A projected document
 *       that fails on an id no rule names fails the run, and so does a rule naming an id that no
 *       projected document fails on any more: the change that closes an issue deletes its rule, and the
 *       list can only shrink.
 * </ul>
 */
final class Controls {
    private static final Set<String> FAILING = Set.of("INVALID", "VIOLATIONS");

    static List<String> check(Collection<Observation> observations, JsonNode rules) {
        List<String> failures = new ArrayList<>();
        int minFocus = rules.get("positive").get("minFocusNodes").asInt();
        int seen = 0;
        Set<String> observed = new HashSet<>();
        for (Observation o : observations) {
            observed.add(key(o.kind(), o.control(), o.gate()));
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
                case "crosswalk" -> {
                    String want = rules.path("crosswalk").path(o.gate()).asString("");
                    if (!want.equals(o.verdict())) {
                        failures.add("crosswalk " + o.id() + " is " + o.verdict() + ", must be " + want + ": "
                            + o.detail());
                    }
                }
                default -> {}
            }
        }
        if (seen == 0) failures.add("no control was run");

        // The other direction: every rule must have been exercised. A rule that matches no
        // observation (a control renamed or dropped, a key misspelled) would otherwise stop
        // being checked without a word, and re-recording would not notice.
        for (String gate : rules.get("positive").propertyNames()) {
            if (gate.startsWith("v") && !observed.contains(key("positive", "", gate))) {
                failures.add("positive rule for " + gate + " has no positive control to judge");
            }
        }
        for (String gate : rules.path("crosswalk").propertyNames()) {
            if (!observed.contains(key("crosswalk", "", gate))) {
                failures.add("crosswalk rule for " + gate + " has no crosswalk to judge");
            }
        }
        for (String kind : List.of("negative", "vacuous", "assumption")) {
            JsonNode section = rules.path(kind);
            for (String control : section.propertyNames()) {
                for (String gate : section.get(control).propertyNames()) {
                    if (!observed.contains(key(kind, control, gate))) {
                        failures.add(kind + " rule " + control + "/" + gate + " matches no observation");
                    }
                }
            }
        }

        failures.addAll(checkTracked(observations, rules.path("tracked")));
        return failures;
    }

    /** The projected documents may fail only on the ids a tracked rule names, and every named id must still fail. */
    private static List<String> checkTracked(Collection<Observation> observations, JsonNode tracked) {
        List<String> failures = new ArrayList<>();
        Set<String> named = new HashSet<>();
        for (JsonNode rule : tracked) {
            if (rule.path("issues").isEmpty()) failures.add("a tracked rule names no issue: " + rule);
            if (rule.path("messages").isEmpty()) failures.add("a tracked rule names no message id: " + rule);
            rule.path("messages").forEach(id -> named.add(id.asString()));
        }
        Set<String> failing = new HashSet<>();
        for (Observation o : observations) {
            if (!"projection".equals(o.kind())) continue;
            for (String id : o.messages()) {
                failing.add(id);
                if (!named.contains(id)) {
                    failures.add("projection " + o.id() + " fails on " + id + ", which no tracked rule names");
                }
            }
        }
        for (JsonNode rule : tracked) {
            for (JsonNode id : rule.path("messages")) {
                if (!failing.contains(id.asString())) {
                    failures.add("tracked rule " + rule.path("issues") + " names " + id.asString()
                        + ", which no projected document fails on");
                }
            }
        }
        return failures;
    }

    private static String key(String kind, String control, String gate) {
        return kind + "|" + control + "|" + gate;
    }

    private Controls() {}
}
