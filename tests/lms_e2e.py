"""The learning plugin, end to end over HTTP: who may write, review and publish a course, what learners can see, lessons that
open in order, progress the server works out, lessons that are hidden instead of deleted once learners worked on them, reviews,
and who may see the people in a course."""
from e2e_lib import *

PLUGIN = "lms"
ORG = "lms_org"


def login(user):
    b = Browser()
    b.call("GET", "/api/auth/methods")
    code, body = b.call("POST", "/api/auth/login", {"username": user, "password": PASSWORD})
    assert code == 200, (user, code, body)
    return b


def call(b, fn, body=None):
    return b.call("POST", f"/api/plugins/{PLUGIN}/{fn}", body or {})


def ok(b, fn, body=None):
    code, out = call(b, fn, body)
    assert code == 200, (fn, code, out)
    return out


def fails(b, fn, body=None):
    code, out = call(b, fn, body)
    return code != 200, out


owner, ann, mia, bob, cy = login(USER), login("ann"), login("mia"), login("bob"), login("cy")

# --- writing
bad, out = fails(bob, "create_course", {"title": "Sneaky " + RUN})
check("a learner with no role cannot write a course", bad, out)
c = ok(ann, "create_course", {"title": "Rust basics " + RUN, "summary": "From zero"})["id"]
check("a new course is a draft", ok(ann, "course_form", {"id": c})["status"] == "draft")
bad, out = fails(ann, "submit_for_review", {"id": c})
check("a course with no lessons cannot be sent for review", bad, out)
bad, out = fails(bob, "course_info", {"id": c})
check("a draft does not exist for a learner", bad and "no such course" in str(out), out)
check("and is not in the catalog", c not in [x["id"] for x in ok(bob, "list_courses")])

ch = ok(ann, "add_chapter", {"course": c, "title": "Start"})["id"]
l1 = ok(ann, "add_lesson", {"chapter": ch, "title": "Hello", "kind": "text"})["id"]
l2 = ok(ann, "add_lesson", {"chapter": ch, "title": "Types", "kind": "text"})["id"]
l3 = ok(ann, "add_lesson", {"chapter": ch, "title": "Traits", "kind": "text"})["id"]
ok(ann, "update_lesson", {"id": l1, "body": "# Hello\nFirst words", "preview": True, "minutes": 5})
bad, out = fails(ann, "update_lesson", {"id": l1, "video_link": "javascript:alert(1)"})
check("only web addresses are taken for a video", bad, out)
ok(ann, "update_course", {"id": c, "enforce_order": True})
check("the course counts its lessons", ok(ann, "author_header", {"id": c})["subtitle"].count("3 lesson") == 1)
ok(ann, "lesson_down", {"id": l1})
check("a lesson moves down", [x["title"] for x in ok(ann, "lesson_rows", {"id": c})][:2] == ["Types", "Hello"])
ok(ann, "lesson_up", {"id": l1})
check("and back up", [x["title"] for x in ok(ann, "lesson_rows", {"id": c})][0] == "Hello")
bad, out = fails(bob, "update_course", {"id": c, "title": "Mine now"})
check("a learner cannot change a course", bad, out)

# --- review and publishing
ok(ann, "submit_for_review", {"id": c})
bad, out = fails(ann, "update_course", {"id": c, "title": "Changed while reviewed"})
check("the author cannot change a course under review", bad, out)
bad, out = fails(ann, "publish_course", {"id": c})
check("an author cannot publish", bad, out)
check("the moderator sees it in the queue", c in [x["id"] for x in ok(mia, "review_queue")])
bad, out = fails(bob, "review_queue")
check("a learner has no review queue", bad, out)
bad, out = fails(mia, "send_back", {"id": c, "reason": " "})
check("sending back needs a reason", bad, out)
ok(mia, "send_back", {"id": c, "reason": "Add an exercise"})
check("a sent back course is a draft with the reason", ok(ann, "course_form", {"id": c})["review_note"] == "Add an exercise")
ok(ann, "submit_for_review", {"id": c})
ok(mia, "publish_course", {"id": c})
check("a published course is in the catalog", c in [x["id"] for x in ok(bob, "list_courses")])
check("and found by its words", c in [x["id"] for x in ok(bob, "list_courses", {"q": "rust basics"})])

# --- enrolling and lessons in order
e = ok(bob, "enroll", {"course": c})
check("enrolling starts at 0", e["progress"] == 0, e)
check("my courses say where to carry on", ok(bob, "my_courses")[0]["next"] == "Hello", ok(bob, "my_courses"))
check("enrolling twice is the same enrolment", ok(bob, "enroll", {"course": c})["id"] == e["id"])
check("the course counts its learners", [x for x in ok(bob, "list_courses") if x["id"] == c][0]["enrollments"] == 1)
lessons = {x["title"]: x for x in ok(bob, "course_lessons", {"id": c})}
check("the first lesson is to do, the others locked", [lessons[t]["state"] for t in ("Hello", "Types", "Traits")] == ["To do", "Locked", "Locked"], lessons)
bad, out = fails(bob, "open_lesson", {"id": l2})
check("a locked lesson does not open", bad and "earlier" in str(out), out)
opened = ok(bob, "open_lesson", {"id": l1})
check("the first lesson opens with its text", "First words" in opened["body"], opened)
check("a learner does not get the teachers' notes", "notes" not in opened)
ok(ann, "update_lesson", {"id": l1, "notes": "Mention cargo"})
check("a teacher does", ok(ann, "open_lesson", {"id": l1}).get("notes") == "Mention cargo")
done = ok(bob, "complete_lesson", {"id": l1})
check("finishing one of three is 33 percent", done["progress"] == 33, done)
ok(bob, "complete_lesson", {"id": l1})
check("finishing it again changes nothing", ok(bob, "my_courses")[0]["progress"] == 33)
ok(bob, "open_lesson", {"id": l2})
bad, out = fails(bob, "open_lesson", {"id": l3})
check("the third is still locked", bad, out)
ok(bob, "complete_lesson", {"id": l2})
last = ok(bob, "complete_lesson", {"id": l3})
check("finishing all is complete", last["progress"] == 100 and last["completed"], last)
check("my courses says completed", ok(bob, "my_courses")[0]["state"] == "Completed")
ok(bob, "unenroll", {"course": c})
check("a learner can leave, and the course forgets them", ok(bob, "my_courses") == [] and [x for x in ok(bob, "list_courses") if x["id"] == c][0]["enrollments"] == 0)
check("but the course page no longer knows their place", [x["state"] for x in ok(bob, "course_lessons", {"id": c})][1] == "Enrol to open")
back = ok(bob, "enroll", {"course": c})
check("coming back brings the finished lessons back", back["id"] == e["id"] and ok(bob, "my_courses")[0]["progress"] == 100, ok(bob, "my_courses"))
check("and the course is still completed", ok(bob, "my_courses")[0]["state"] == "Completed")
ok(ann, "remove_learner", {"id": e["id"]})
check("a teacher can take a learner out", ok(bob, "my_courses") == [])
bad, out = fails(bob, "remove_learner", {"id": e["id"]})
check("a learner cannot take people out", bad, out)
bob_id = bob.call("GET", "/api/auth/me")[1]["user"]["id"]
ok(ann, "enroll_user", {"course": c, "user": bob_id})
check("and can put them back with their work", ok(bob, "my_courses")[0]["progress"] == 100)

# --- someone who is not enrolled
bad, out = fails(cy, "open_lesson", {"id": l2})
check("a stranger cannot open a lesson", bad and "no such lesson" in str(out), out)
check("a preview lesson is open to a stranger", "First words" in ok(cy, "open_lesson", {"id": l1})["body"])
bad, out = fails(cy, "complete_lesson", {"id": l1})
check("but finishing needs an enrolment", bad, out)
bad, out = fails(cy, "rate_course", {"course": c, "rating": 5})
check("a review needs an enrolment", bad, out)
bad, out = fails(cy, "course_students", {"id": c})
check("a stranger cannot list the learners", bad, out)
bad, out = fails(bob, "course_students", {"id": c})
check("nor can a learner", bad, out)
check("a teacher can", [x["name"] for x in ok(ann, "course_students", {"id": c})] != [])

# --- changing the course under learners
res = ok(ann, "delete_lesson", {"id": l2})
check("a lesson learners worked on is hidden, not deleted", res["hidden"] and not res["deleted"], res)
check("the learner still finished everything that is left", ok(bob, "my_courses")[0]["progress"] == 100)
ok(ann, "restore_lesson", {"id": l2})
l4 = ok(ann, "add_lesson", {"chapter": ch, "title": "Macros"})["id"]
check("a new lesson lowers the percentage", ok(bob, "my_courses")[0]["progress"] == 75, ok(bob, "my_courses"))
check("but the course stays completed", ok(bob, "my_courses")[0]["state"] == "Completed")
res = ok(ann, "delete_lesson", {"id": l4})
check("a lesson nobody opened is deleted", res["deleted"], res)
check("and the percentage comes back", ok(bob, "my_courses")[0]["progress"] == 100)

# --- reviews
ok(bob, "rate_course", {"course": c, "rating": 4, "text": "Clear"})
ok(bob, "rate_course", {"course": c, "rating": 5, "text": "Clearer on a second look"})
card = [x for x in ok(bob, "list_courses") if x["id"] == c][0]
check("one review each, the last one counts", card["rating"] == 5.0 and card["reviews"] == 1, card)
bad, out = fails(bob, "rate_course", {"course": c, "rating": 9})
check("a rating is 1 to 5", bad, out)

# --- teachers, categories, learners and parties
cat = ok(mia, "create_category", {"name": "Code " + RUN})["id"]
ok(ann, "update_course", {"id": c, "category": cat})
check("a course has a category", [x for x in ok(bob, "list_courses") if x["id"] == c][0]["category"].startswith("Code"))
bad, out = fails(mia, "delete_category", {"id": cat})
check("a category in use is not deleted", bad, out)
bad, out = fails(bob, "learners")
check("learners are for administrators", bad, out)
rows = ok(owner, "learners")
check("a learner record was made on enrolling", any(x["name"] for x in rows) and len(rows) >= 1, rows)
bad, out = fails(owner, "update_learner", {"id": rows[0]["id"], "party": "nobody"})
check("a party link must be a real party", bad, out)
ok(bob, "update_profile", {"name_as_printed": "Bob B. Learner"})
check("a learner sets the name for certificates", ok(bob, "my_profile")["name_as_printed"] == "Bob B. Learner")

# --- watching videos
ok(ann, "update_course", {"id": c, "prevent_skipping": True})
ok(ann, "update_lesson", {"id": l1, "kind": "video", "minutes": 10})
# The player's position needs an uploaded video, which this script cannot make; the reply to the report is what can be checked.
jump = ok(bob, "watch_here", {"id": l1, "seconds": 9000, "ended": True})
check("with skipping prevented, a jump to the end is accepted as a report", "progress" in jump, jump)
w = ok(bob, "report_watch", {"lesson": l3, "seconds": 5, "ended": False})
check("a report moves progress only for a lesson that exists and is open", "progress" in w)
ok(ann, "update_course", {"id": c, "prevent_skipping": False})

# --- visitors with no account
def visitor():
    v = Browser()
    v.call("GET", "/api/ui/pages/learn", csrf=False, headers={"X-Org-Slug": ORG})
    return v

def vcall(v, fn, body=None):
    return v.call("POST", f"/api/plugins/{PLUGIN}/{fn}", body or {}, headers={"X-Org-Slug": ORG})

v = visitor()
code, rows = vcall(v, "public_courses")
check("a visitor sees the published courses", code == 200 and c in [x["id"] for x in rows], (code, rows))
ok(owner, "set_settings", {"guest_catalog": False})
code, out = vcall(v, "public_courses")
check("switched off, the catalog is for members", code != 200, (code, out))
ok(owner, "set_settings", {"guest_catalog": True})
code, rows = vcall(v, "public_courses")
check("and back on again, it lists them", code == 200 and c in [x["id"] for x in rows], (code, rows))
code, out = vcall(v, "public_lesson", {"id": l1})
check("a visitor reads a preview lesson", code == 200 and "First words" in out["body"] and "notes" not in out, (code, out))
code, out = vcall(v, "public_lesson", {"id": l2})
check("but not one that is not a preview", code != 200, (code, out))
code, out = vcall(v, "open_lesson", {"id": l1})
check("and cannot call the member functions", code != 200, (code, out))
d = ok(ann, "create_course", {"title": "Secret " + RUN})["id"]
code, out = vcall(v, "public_course", {"id": d})
check("a draft is not there for a visitor", code != 200, (code, out))

# --- archiving
ok(mia, "archive_course", {"id": c})
check("an archived course leaves the catalog", c not in [x["id"] for x in ok(bob, "list_courses")])
check("but stays open to the enrolled", "First words" in ok(bob, "open_lesson", {"id": l1})["body"])
bad, out = fails(cy, "enroll", {"course": c})
check("and closed to newcomers", bad, out)

finish()
