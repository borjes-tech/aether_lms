#!/usr/bin/env python3
"""Writes models/*.json and rules/*.json from the spec below. Ids already in the files are kept, so running it again
after a change never renames a column; new fields, options and indexes get new ids.

    python3 gen.py
"""
import json, os, random, string

HERE = os.path.dirname(os.path.abspath(__file__))
PARTY_MODEL_ID = "mdl_mr76tss5ic"


def rid(prefix):
    return prefix + "_" + "".join(random.choice(string.ascii_lowercase + string.digits) for _ in range(10))


def f(name, type, **kw):
    return dict(name=name, type=type, **kw)


COURSE_STATES = ["draft", "review", "published", "archived"]
LESSON_KINDS = ["text", "video", "file", "quiz", "assignment"]

MODELS = [
    {"name": "lms_category", "label": "Category", "plural": "Categories", "icon": "folder", "title": "name", "fields": [
        f("name", "string", required=True, max_length=120, index="unique"),
        f("position", "int", default=0),
    ]},
    {"name": "lms_course", "label": "Course", "plural": "Courses", "icon": "graduation-cap", "title": "title",
     "history": True, "fields": [
        f("title", "string", required=True, max_length=200),
        f("slug", "string", required=True, max_length=120, index="unique"),
        f("summary", "string", max_length=300),
        f("description", "text", help="Markdown"),
        f("image", "image"),
        f("intro_video", "string", max_length=500, help="A web address"),
        f("category", "string", max_length=64, index="plain", help="Key of the category"),
        f("tags", "string", max_length=300),
        f("status", "select", default="draft", options=COURSE_STATES, index="plain"),
        f("author", "string", required=True, max_length=128, index="plain", help="The user who wrote it"),
        f("featured", "bool", default=False),
        f("self_paced", "bool", default=True, help="Off: learners come only through a cohort"),
        f("enforce_order", "bool", default=False, help="Lessons open one after the other"),
        f("prevent_skipping", "bool", default=False, help="A video counts as watched only when it was played through"),
        f("certificate", "select", default="off", options=["off", "completion", "evaluation"]),
        f("review_note", "text", help="Why a moderator sent it back"),
        f("published_at", "datetime"),
        f("edited_at", "datetime"),
        f("lessons", "int", default=0, help="Kept up to date by the plugin"),
        f("enrollments", "int", default=0, help="Kept up to date by the plugin"),
        f("rating_sum", "int", default=0),
        f("rating_count", "int", default=0),
    ]},
    {"name": "lms_teacher", "label": "Teacher", "plural": "Teachers", "icon": "user-check", "title": "user", "fields": [
        f("course", "string", required=True, max_length=64, index="plain"),
        f("user", "string", required=True, max_length=128, index="plain"),
    ], "indexes": [{"fields": ["course", "user"], "unique": True}]},
    {"name": "lms_chapter", "label": "Chapter", "plural": "Chapters", "icon": "book", "title": "title", "fields": [
        f("course", "string", required=True, max_length=64, index="plain"),
        f("position", "int", default=0),
        f("title", "string", required=True, max_length=200),
    ]},
    {"name": "lms_lesson", "label": "Lesson", "plural": "Lessons", "icon": "file-text", "title": "title",
     "history": True, "fields": [
        f("chapter", "string", required=True, max_length=64, index="plain"),
        f("course", "string", required=True, max_length=64, index="plain"),
        f("position", "int", default=0),
        f("title", "string", required=True, max_length=200),
        f("kind", "select", default="text", options=LESSON_KINDS),
        f("body", "text", help="Markdown"),
        f("video", "file", help="An uploaded video: { key, name, mime, size }"),
        f("video_key", "string", max_length=200, index="plain", help="Media key of the video, kept by the plugin for the media guard"),
        f("video_link", "string", max_length=500, help="Or a web address of a video"),
        f("file", "file", help="A document to read or download"),
        f("file_key", "string", max_length=200, index="plain", help="Media key of the file, kept by the plugin for the media guard"),
        f("preview", "bool", default=False, help="Open to people who are not enrolled"),
        f("minutes", "int", default=0),
        f("notes", "text", help="For the teachers only"),
        f("hidden", "bool", default=False, help="Taken out of the course; kept because learners finished it"),
    ]},
    {"name": "lms_learner", "label": "Learner", "plural": "Learners", "icon": "user", "title": "name_as_printed", "fields": [
        f("user", "string", required=True, max_length=128, index="unique"),
        {"name": "party", "type": "link", "target": "party.party", "target_id": PARTY_MODEL_ID, "help": "A customer or partner this learner is"},
        {"name": "sponsor", "type": "link", "target": "party.party", "target_id": PARTY_MODEL_ID, "help": "Who pays for this learner's seats"},
        f("name_as_printed", "string", max_length=200, help="Used on certificates"),
        f("joined_at", "datetime"),
    ]},
    {"name": "lms_enrollment", "label": "Enrollment", "plural": "Enrollments", "icon": "user-plus", "title": "user", "fields": [
        f("course", "string", required=True, max_length=64, index="plain"),
        f("user", "string", required=True, max_length=128, index="plain"),
        f("role", "select", default="student", options=["student", "auditor"]),
        f("source", "select", default="self", options=["self", "cohort", "path", "staff", "shop", "sponsor"]),
        {"name": "sponsor", "type": "link", "target": "party.party", "target_id": PARTY_MODEL_ID},
        f("current_lesson", "string", max_length=64),
        f("progress", "int", default=0, help="0 to 100, worked out from the lessons finished"),
        f("enrolled_at", "datetime"),
        f("completed_at", "datetime"),
        f("left_at", "datetime", help="Set when the learner left or was removed; their work is kept"),
    ], "indexes": [{"fields": ["course", "user"], "unique": True}]},
    {"name": "lms_progress", "label": "Progress", "plural": "Progress", "icon": "check-circle", "title": "lesson", "fields": [
        f("enrollment", "string", required=True, max_length=64, index="plain"),
        f("course", "string", required=True, max_length=64, index="plain"),
        f("user", "string", required=True, max_length=128, index="plain"),
        f("lesson", "string", required=True, max_length=64, index="plain"),
        f("status", "select", default="started", options=["started", "done"]),
        f("seconds", "int", default=0, help="Video watched, in seconds"),
        f("done_at", "datetime"),
        f("reported_at", "datetime", help="When a player last reported, to keep skipping ahead out"),
    ], "indexes": [{"fields": ["user", "lesson"], "unique": True}]},
    {"name": "lms_review", "label": "Review", "plural": "Reviews", "icon": "star", "title": "course", "fields": [
        f("course", "string", required=True, max_length=64, index="plain"),
        f("user", "string", required=True, max_length=128, index="plain"),
        f("rating", "int", required=True),
        f("text", "text"),
        f("at", "datetime"),
    ], "indexes": [{"fields": ["course", "user"], "unique": True}]},
    {"name": "lms_setting", "label": "Setting", "plural": "Settings", "icon": "settings", "title": "key", "fields": [
        f("key", "string", required=True, max_length=40, index="unique", help="Always main"),
        f("guest_catalog", "bool", default=True, help="Visitors may browse the catalog and read preview lessons"),
        f("reviews_need_enrollment", "bool", default=True),
        f("authors_publish", "bool", default=False, help="Authors may publish without a moderator"),
        f("default_certificate", "select", default="completion", options=["off", "completion", "evaluation"]),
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
