#!/usr/bin/env python3
"""Build GitHub Job Summary + PR comment from cargo-llvm-cov JSON."""

from __future__ import annotations

import json
import os
from pathlib import Path

ROOT = Path(".")
JSON_PATH = ROOT / "coverage.json"
GATE = 90.0


def metric(node: dict, name: str) -> tuple[int, int, float]:
    data = node.get(name) or {}
    return (
        int(data.get("covered") or 0),
        int(data.get("count") or 0),
        float(data.get("percent") or 0.0),
    )


def relpath(filename: str) -> str:
    path = filename.replace("\\", "/")
    for marker in ("/src/", "/rof-macros/"):
        idx = path.find(marker)
        if idx >= 0:
            return path[idx + 1 :]
    return Path(path).name


def load_export() -> dict:
    payload = json.loads(JSON_PATH.read_text(encoding="utf-8"))
    data = payload.get("data") or []
    if not data:
        raise SystemExit("coverage.json has no data[]")
    return data[0]


def main() -> None:
    export = load_export()
    totals = export.get("totals") or {}
    lines_c, lines_n, lines_p = metric(totals, "lines")
    fn_c, fn_n, fn_p = metric(totals, "functions")
    rg_c, rg_n, rg_p = metric(totals, "regions")

    files: list[tuple[float, int, int, str]] = []
    for item in export.get("files") or []:
        name = relpath(str(item.get("filename") or ""))
        if not name.startswith(("src/", "rof-macros/")):
            continue
        covered, count, percent = metric(item.get("summary") or {}, "lines")
        if count == 0:
            continue
        files.append((percent, covered, count, name))
    files.sort(key=lambda row: (row[0], -row[2], row[3]))
    worst = files[:12]

    status = "pass" if lines_p + 1e-9 >= GATE else "fail"
    run_id = os.environ.get("GITHUB_RUN_ID", "")
    server = os.environ.get("GITHUB_SERVER_URL", "https://github.com")
    repo = os.environ.get("GITHUB_REPOSITORY", "")
    run_url = f"{server}/{repo}/actions/runs/{run_id}" if run_id and repo else ""

    lines: list[str] = [
        "<!-- rof-coverage -->",
        "## ROF line coverage",
        "",
        f"**{lines_p:.2f}%** lines ({lines_c}/{lines_n}) · gate **≥ {GATE:.0f}%** · `{status}`",
        "",
        "| Metric | Covered | Total | % |",
        "| --- | ---: | ---: | ---: |",
        f"| Lines | {lines_c} | {lines_n} | {lines_p:.2f} |",
        f"| Functions | {fn_c} | {fn_n} | {fn_p:.2f} |",
        f"| Regions | {rg_c} | {rg_n} | {rg_p:.2f} |",
        "",
    ]
    if worst:
        lines.extend(
            [
                "Lowest files:",
                "",
                "| File | Covered | Total | % |",
                "| --- | ---: | ---: | ---: |",
            ]
        )
        for percent, covered, count, name in worst:
            lines.append(f"| `{name}` | {covered} | {count} | {percent:.2f} |")
        lines.append("")
    if run_url:
        lines.append(f"HTML report: download the `coverage-report` artifact on [this run]({run_url}).")
        lines.append("")
    else:
        lines.append("HTML report: `coverage-html/index.html` (CI artifact `coverage-report`).")
        lines.append("")

    body = "\n".join(lines)
    (ROOT / "coverage-comment.md").write_text(body, encoding="utf-8")

    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_path:
        with open(summary_path, "a", encoding="utf-8") as handle:
            handle.write(body)
            handle.write("\n")
    else:
        print(body)


if __name__ == "__main__":
    main()
