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


def badge_color(percent: float) -> tuple[str, str]:
    if percent + 1e-9 >= GATE:
        return "#4c1", "brightgreen"
    if percent >= 80:
        return "#dfb317", "yellow"
    return "#e05d44", "red"


def text_width(text: str) -> int:
    return 10 + int(round(sum(6.6 if ch.isascii() else 11.0 for ch in text))) + 10


def write_badge(percent: float) -> None:
    label = "coverage"
    message = f"{percent:.2f}%"
    fill, named = badge_color(percent)
    left = text_width(label)
    right = text_width(message)
    total = left + right
    left_center = left * 5
    right_center = (left + total) * 5
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="{total}" height="20" role="img" aria-label="{label}: {message}">
  <title>{label}: {message}</title>
  <linearGradient id="s" x2="0" y2="100%">
    <stop offset="0" stop-color="#bbb" stop-opacity=".1"/>
    <stop offset="1" stop-opacity=".1"/>
  </linearGradient>
  <clipPath id="r"><rect width="{total}" height="20" rx="3" fill="#fff"/></clipPath>
  <g clip-path="url(#r)">
    <rect width="{left}" height="20" fill="#555"/>
    <rect x="{left}" width="{right}" height="20" fill="{fill}"/>
    <rect width="{total}" height="20" fill="url(#s)"/>
  </g>
  <g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" font-size="110">
    <text aria-hidden="true" x="{left_center}" y="150" fill="#010101" fill-opacity=".3" transform="scale(.1)">{label}</text>
    <text x="{left_center}" y="140" transform="scale(.1)">{label}</text>
    <text aria-hidden="true" x="{right_center}" y="150" fill="#010101" fill-opacity=".3" transform="scale(.1)">{message}</text>
    <text x="{right_center}" y="140" transform="scale(.1)">{message}</text>
  </g>
</svg>
"""
    docs = ROOT / "docs"
    docs.mkdir(exist_ok=True)
    (docs / "coverage-badge.svg").write_text(svg, encoding="utf-8")
    (docs / "coverage-badge.json").write_text(
        json.dumps(
            {
                "schemaVersion": 1,
                "label": label,
                "message": message,
                "color": named,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )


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
    write_badge(lines_p)

    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_path:
        with open(summary_path, "a", encoding="utf-8") as handle:
            handle.write(body)
            handle.write("\n")
    else:
        print(body)


if __name__ == "__main__":
    main()
