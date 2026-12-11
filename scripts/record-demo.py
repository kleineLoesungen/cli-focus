#!/usr/bin/env python3
"""Records the terminal demo on the product page from real Focus output.

Runs a short week with sample data through `focus` (once in German, once in
English), turns the ANSI colors into the page's CSS classes and writes
the data into `docs/index.html`, between the `demo:start` and `demo:end`
markers. Run from the repository root after `cargo build`:

    python3 scripts/record-demo.py [path/to/focus]
"""
import html
import json
import os
import re
import subprocess
import sys
import tempfile

FOCUS = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "target/debug/focus")
PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "docs", "index.html")
START, END = "<!-- demo:start -->", "<!-- demo:end -->"

# Sample data from the week before. Not shown, only the starting point.
SEED = {
    "de": [
        ("2026-11-09", "+ Angebot an Kunden schicken #arbeit"),
        ("2026-11-10", "+ Strategie skizzieren #arbeit"),
        ("2026-11-12", "+ Laufschuhe kaufen #gesundheit"),
        ("2026-11-12", "+ Keller ausmisten #haus"),
        ("2026-11-13", "+ Urlaubsfotos schicken in 2 wochen"),
        ("2026-11-13", "abgeben 5 @anna"),
        ("2026-11-16", "+ Steuererklärung abgeben #haus in 2 wochen"),
        ("2026-11-16", "themen ordnen gesundheit"),
    ],
    "en": [
        ("2026-11-09", "+ send offer to client #work"),
        ("2026-11-10", "+ sketch strategy #work"),
        ("2026-11-12", "+ buy running shoes #health"),
        ("2026-11-12", "+ clear out the basement #home"),
        ("2026-11-13", "+ send holiday photos in 2 weeks"),
        ("2026-11-13", "delegate 5 @anna"),
        ("2026-11-16", "+ file tax return #home in 2 weeks"),
        ("2026-11-16", "topics order health"),
    ],
}

# The demo: (day, command, caption de, caption en). Captions are shown above
# the terminal while the step runs.
STEPS = [
    ("2026-11-23", {"de": "", "en": ""},
     "Montagmorgen. Focus schlägt drei Aufgaben für heute vor.",
     "Monday morning. Focus suggests three tasks for today."),
    ("2026-11-23", {"de": "+ Präsentation vorbereiten #arbeit freitag", "en": "+ prepare slides #work friday"},
     "Dir fällt etwas ein. Ein Satz reicht, Focus versteht Thema und Termin.",
     "Something comes to mind. One sentence will do, Focus gets topic and date."),
    ("2026-11-23", {"de": "+ Reisekosten abrechnen morgen", "en": "+ file travel expenses tomorrow"},
     "Kein wichtiges Thema, aber morgen fällig: dringend.",
     "No important topic, but due tomorrow: urgent."),
    ("2026-11-23", {"de": "planen", "en": "plan"},
     "Passt der Vorschlag noch? Die Kandidaten, je Gruppe nach Fälligkeit.",
     "Does the suggestion still fit? The candidates, each group by due date."),
    ("2026-11-23", {"de": "später 3", "en": "later 3"},
     "Höchstens drei für heute. Die Laufschuhe können warten …",
     "At most three for today. The running shoes can wait …"),
    ("2026-11-23", {"de": "heute 8", "en": "today 8"},
     "… die Reisekosten nicht.",
     "… the travel expenses can't."),
    ("2026-11-23", {"de": "fertig 1", "en": "done 1"},
     "Abgehakt. Der Tag bleibt überschaubar.",
     "Checked off. The day stays manageable."),
    ("2026-11-24", {"de": "fertig 8", "en": "done 8"},
     "Dienstag: Reisekosten erledigt.",
     "Tuesday: expenses filed."),
    ("2026-11-26", {"de": "", "en": ""},
     "Donnerstag. Die Präsentation ist morgen fällig und steht ganz oben.",
     "Thursday. The slides are due tomorrow and come first."),
    ("2026-11-26", {"de": "warten", "en": "waiting"},
     "Was bei anderen liegt: seit fast zwei Wochen, morgen fällig. Zeit nachzuhaken.",
     "What's with others: for almost two weeks, due tomorrow. Time to follow up."),
    ("2026-11-26", {"de": "liste jourfixe bis montag", "en": "list standup until monday"},
     "Montag ist Jour fixe. Eine Liste dafür zeigt alle Aufgaben, die älteste oben.",
     "Monday is the team meeting. A list for it shows every task, the oldest on top."),
    ("2026-11-26", {"de": "liste jourfixe 7 6 5", "en": "list standup 7 6 5"},
     "Drei Nummern, fertig. Am Dienstag geht die Liste von selbst, die Aufgaben bleiben.",
     "Three numbers, done. On Tuesday the list goes by itself; the tasks stay."),
]

CLASSES = {"1": "b", "2": "d", "31": "red", "32": "green", "33": "yellow", "36": "cyan"}
ANSI = re.compile(r"\x1b\[([0-9;]*)m")


def to_html(text):
    """ANSI colors to <span class>, the rest escaped."""
    out, open_span = [], False
    pos = 0
    for m in ANSI.finditer(text):
        out.append(html.escape(text[pos:m.start()], quote=False))
        pos = m.end()
        if open_span:
            out.append("</span>")
            open_span = False
        code = m.group(1).split(";")[-1] if m.group(1) else "0"
        if code in CLASSES:
            out.append(f'<span class="{CLASSES[code]}">')
            open_span = True
    out.append(html.escape(text[pos:], quote=False))
    if open_span:
        out.append("</span>")
    lines = "".join(out).rstrip("\n").split("\n")
    return "\n".join(line.rstrip() for line in lines)


def run(env, day, words):
    e = dict(env, FOCUS_HEUTE=day)
    r = subprocess.run([FOCUS] + words, env=e, capture_output=True, text=True)
    return (r.stdout + r.stderr).rstrip()


def record(lang):
    tmp = tempfile.mkdtemp(prefix="focus-demo-")
    env = {
        "PATH": os.environ.get("PATH", ""),
        "HOME": tmp,
        "FOCUS_DATEI": os.path.join(tmp, "focus.md"),
        "FOCUS_EINSTELLUNGEN": os.path.join(tmp, "settings"),
        "FOCUS_SPRACHE": lang,
        "FOCUS_FARBE": "1",
        "COLUMNS": "72",
    }
    for day, cmd in SEED[lang]:
        run(env, day, cmd.split())
    steps = []
    for day, cmds, cap_de, cap_en in STEPS:
        cmd = cmds[lang]
        out = run(env, day, cmd.split())
        steps.append({
            "day": day,
            "cmd": ("focus " + cmd).strip(),
            "caption": cap_de if lang == "de" else cap_en,
            "out": to_html(out),
        })
    return steps


def main():
    data = {lang: record(lang) for lang in ("de", "en")}
    # "</" would end the inline <script> early.
    payload = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")
    block = (
        f"{START}\n<script>\n"
        "// Recorded by scripts/record-demo.py from real Focus output. Do not edit by hand.\n"
        f"window.FOCUS_DEMO = {payload};\n</script>\n{END}"
    )
    with open(PAGE, encoding="utf-8") as f:
        page = f.read()
    a, b = page.index(START), page.index(END) + len(END)
    with open(PAGE, "w", encoding="utf-8") as f:
        f.write(page[:a] + block + page[b:])
    print(f"updated {os.path.normpath(PAGE)}")


if __name__ == "__main__":
    main()
