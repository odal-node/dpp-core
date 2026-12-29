/**
 * What a judge says about each document, kept in a file.
 *
 * `scripts/oracle-verdicts.sh` describes the form and checks it. The file is written when
 * the process ends, however it ends, so a run that fails keeps its verdicts too.
 */

import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";

export const verdictOf = (accepts) => (accepts ? "accept" : "refuse");

/** Start `target/oracle-verdicts/<file>.json` for the judge `name` at `version`. */
export function keepVerdicts(file, name, version) {
  const rows = [];
  const problems = new Map();
  process.on("exit", () => {
    const target = path.join("target", "oracle-verdicts", `${file}.json`);
    mkdirSync(path.dirname(target), { recursive: true });
    const complete = rows.map((row) => ({ ...row, problems: problems.get(row.id) ?? [] }));
    writeFileSync(target, `${JSON.stringify({ judge: { name, version }, rows: complete }, null, 2)}\n`);
  });
  return {
    /** One document, with the verdict it should get and the one it got. */
    row(kind, id, expected, actual, difference) {
      rows.push({ id, kind, expected, actual, ...(difference ? { difference } : {}) });
    },
    /** What failed the run about the document `id`, before or after its row. */
    problem(id, why) {
      problems.set(id, [...(problems.get(id) ?? []), why]);
    },
  };
}
