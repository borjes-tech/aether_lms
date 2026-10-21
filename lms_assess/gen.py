#!/usr/bin/env python3
"""Writes models/*.json and rules/*.json from the spec below. Ids already in the files are kept, so running it again
after a change never renames a column; new fields, options and indexes get new ids.

    python3 gen.py
"""
import json, os, random, string

HERE = os.path.dirname(os.path.abspath(__file__))


def rid(prefix):
    return prefix + "_" + "".join(random.choice(string.ascii_lowercase + string.digits) for _ in range(10))


def f(name, type, **kw):
    return dict(name=name, type=type, **kw)


QKINDS = ["single", "multiple", "short", "open"]

MODELS = [
    {"name": "lms_question", "label": "Question", "plural": "Questions", "icon": "circle-help", "title": "text", "fields": [
        f("course", "string", required=True, max_length=64, index="plain"),
        f("owner", "string", required=True, max_length=128, index="plain"),
        f("text", "text", required=True, help="Markdown"),
        f("kind", "select", default="single", options=QKINDS),
        f("options", "json", help="[{ text, correct, why }] for single and multiple"),
        f("accepted", "json", help="Answers that are right for a short question"),
        f("marks", "int", default=1),
        f("topic", "string", max_length=120, index="plain"),
    ]},
    {"name": "lms_quiz", "label": "Quiz", "plural": "Quizzes", "icon": "list-checks", "title": "title", "fields": [
        f("course", "string", required=True, max_length=64, index="plain"),
        f("lesson", "string", required=True, max_length=64, index="unique"),
        f("title", "string", required=True, max_length=200),
        f("pass_percent", "int", default=50),
        f("max_attempts", "int", default=0, help="0 = no limit"),
        f("minutes", "int", default=0, help="0 = no time limit"),
        f("shuffle", "bool", default=False),
        f("draw", "int", default=0, help="Ask this many of the questions; 0 = all"),
        f("scoring", "select", default="all_or_nothing", options=["all_or_nothing", "partial"]),
        f("negative", "bool", default=False, help="A wrong answer takes marks off"),
        f("show_answers", "select", default="never", options=["never", "after_pass", "after_last"]),
        f("proctor", "select", default="off", options=["off", "log", "auto_submit"]),
        f("max_violations", "int", default=3),
        f("opens_at", "datetime"),
        f("closes_at", "datetime"),
    ]},
    {"name": "lms_quiz_question", "label": "Quiz question", "plural": "Quiz questions", "icon": "list", "title": "question", "fields": [
        f("quiz", "string", required=True, max_length=64, index="plain"),
        f("question", "string", required=True, max_length=64, index="plain"),
        f("position", "int", default=0),
    ], "indexes": [{"fields": ["quiz", "question"], "unique": True}]},
    {"name": "lms_attempt", "label": "Attempt", "plural": "Attempts", "icon": "pencil-line", "title": "quiz", "fields": [
        f("quiz", "string", required=True, max_length=64, index="plain"),
        f("course", "string", required=True, max_length=64, index="plain"),
        f("lesson", "string", required=True, max_length=64, index="plain"),
        f("user", "string", required=True, max_length=128, index="plain"),
        f("number", "int", default=1),
        f("started_at", "datetime"),
        f("due_at", "datetime", help="Empty when the quiz has no time limit"),
        f("submitted_at", "datetime"),
        f("status", "select", default="running", options=["running", "needs_marking", "graded"], index="plain"),
        f("score", "float", default=0),
        f("out_of", "float", default=0),
        f("percent", "int", default=0),
        f("passed", "bool", default=False),
        f("violations", "int", default=0),
        f("pass_percent", "int", default=50, help="The pass mark as it was when the attempt started"),
        f("show_answers", "select", default="never", options=["never", "after_pass", "after_last"]),
        f("last_attempt", "bool", default=False, help="No attempt is left after this one"),
    ], "indexes": [{"fields": ["quiz", "user", "number"], "unique": True}]},
    {"name": "lms_answer", "label": "Answer", "plural": "Answers", "icon": "check", "title": "question", "fields": [
        f("attempt", "string", required=True, max_length=64, index="plain"),
        f("question", "string", required=True, max_length=64),
        f("position", "int", default=0),
        f("text", "text", help="The question as it was asked"),
        f("kind", "select", default="single", options=QKINDS),
        f("options", "json", help="The options as they were asked, with the key"),
        f("accepted", "json"),
        f("out_of", "float", default=1),
        f("given", "json", help="The answer: text, number or list"),
        f("marks", "float", default=0),
        f("result", "select", default="pending", options=["pending", "right", "partly", "wrong", "blank"]),
        f("marker", "string", max_length=128),
        f("comment", "text"),
    ], "indexes": [{"fields": ["attempt", "question"], "unique": True}]},
    {"name": "lms_assignment", "label": "Assignment", "plural": "Assignments", "icon": "file-up", "title": "title", "fields": [
        f("course", "string", required=True, max_length=64, index="plain"),
        f("lesson", "string", required=True, max_length=64, index="unique"),
        f("title", "string", required=True, max_length=200),
        f("brief", "text", help="Markdown"),
        f("accepts", "select", default="text", options=["text", "file", "link"]),
        f("graded", "bool", default=True, help="Pass or fail with a comment; off: handing it in is enough"),
        f("opens_at", "datetime"),
        f("closes_at", "datetime"),
    ]},
    {"name": "lms_submission", "label": "Submission", "plural": "Submissions", "icon": "inbox", "title": "assignment", "fields": [
        f("assignment", "string", required=True, max_length=64, index="plain"),
        f("course", "string", required=True, max_length=64, index="plain"),
        f("lesson", "string", required=True, max_length=64, index="plain"),
        f("user", "string", required=True, max_length=128, index="plain"),
        f("answer", "text"),
        f("link", "string", max_length=500),
        f("file", "file"),
        f("file_key", "string", max_length=200, index="plain"),
        f("status", "select", default="submitted", options=["submitted", "pass", "fail", "returned"], index="plain"),
        f("comment", "text"),
        f("marker", "string", max_length=128),
        f("submitted_at", "datetime"),
        f("marked_at", "datetime"),
    ], "indexes": [{"fields": ["assignment", "user"], "unique": True}]},
    {"name": "lms_violation", "label": "Violation", "plural": "Violations", "icon": "triangle-alert", "title": "kind", "fields": [
        f("attempt", "string", required=True, max_length=64, index="plain"),
        f("kind", "select", default="left_tab", options=["left_tab", "left_window", "paste"]),
        f("at", "datetime"),
    ]},
]


def load(path):
    try:
        with open(path) as fh:
            return json.load(fh)
    except FileNotFoundError:
        return {}


def build(spec):
    path = os.path.join(HERE, "models", spec["name"] + ".json")
    old = load(path)
    old_fields = {x["name"]: x for x in old.get("fields", [])}
    fields = []
    for fld in spec["fields"]:
        fld = dict(fld)
        before = old_fields.get(fld["name"], {})
        fld["id"] = before.get("id") or rid("fld")
        if fld["type"] == "select":
            old_opts = {o["value"]: o["id"] for o in before.get("options", [])}
            fld["options"] = [{"id": old_opts.get(v) or rid("opt"), "value": v} for v in fld["options"]]
        fields.append({"id": fld.pop("id"), **fld})
    model = {
        "model_id": old.get("model_id") or rid("mdl"),
        "name": spec["name"], "label": spec["label"], "plural_label": spec["plural"],
        "icon": spec["icon"], "title_field": spec["title"], "fields": fields,
    }
    if spec.get("history"):
        model["history"] = {"enabled": True, "keep_days": 2555, "fields": "all"}
    if spec.get("indexes"):
        old_idx = {tuple(i["fields"]): i["id"] for i in old.get("indexes", [])}
        model["indexes"] = [{"id": old_idx.get(tuple(i["fields"])) or rid("idx"), **i} for i in spec["indexes"]]
    with open(path, "w") as fh:
        json.dump(model, fh, indent=2)
        fh.write("\n")
    rules = {"model": spec["name"], "access": [{"name": "self", "roles": ["via:self"], "operations": ["read", "create", "write", "delete"]}]}
    with open(os.path.join(HERE, "rules", spec["name"] + ".json"), "w") as fh:
        json.dump(rules, fh, indent=2)
        fh.write("\n")


if __name__ == "__main__":
    os.makedirs(os.path.join(HERE, "models"), exist_ok=True)
    os.makedirs(os.path.join(HERE, "rules"), exist_ok=True)
    for spec in MODELS:
        build(spec)
    print("wrote", len(MODELS), "models")
