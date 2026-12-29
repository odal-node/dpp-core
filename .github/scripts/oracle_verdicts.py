"""What a judge says about each document, kept in a file.

`scripts/oracle-verdicts.sh` describes the form and checks it.
"""

import json
import pathlib

FOLDER = pathlib.Path(__file__).resolve().parents[2] / "target" / "oracle-verdicts"


class Verdicts:
    """The rows of one judge. Used as a context: what fails inside it keeps them too."""

    def __init__(self, file: str, name: str, version: str):
        self.file = FOLDER / f"{file}.json"
        self.judge = {"name": name, "version": version}
        self.rows = []

    def row(self, kind: str, what: str, expected: bool, problems: list[str], actual=None):
        """One document. Without `actual`, it got what it should if there is no problem."""
        accepts = expected == (not problems) if actual is None else actual
        self.rows.append(
            {
                "id": what,
                "kind": kind,
                "expected": "accept" if expected else "refuse",
                "actual": "accept" if accepts else "refuse",
                "problems": problems,
            }
        )

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.file.parent.mkdir(parents=True, exist_ok=True)
        text = json.dumps({"judge": self.judge, "rows": self.rows}, indent=2, ensure_ascii=False)
        self.file.write_text(text + "\n", encoding="utf-8")
