"""End-to-end checks against a running app with the fake APIs. Run through tests/e2e.sh."""
import base64
import json
import os
import shlex
import subprocess
import time
import urllib.error
import urllib.request

BASE = "http://127.0.0.1:8080"
PSQL = shlex.split(os.environ.get("PSQL") or f"psql {os.environ['DATABASE_URL']}")


COOKIE = ""


def jpeg(marker):
    return "data:image/jpeg;base64," + base64.b64encode(b"\xff\xd8\xff\xe0" + marker).decode()


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


OPENER = urllib.request.build_opener(NoRedirect)


def request(method, path, body=None, cookie=None):
    """cookie: None sends the signed-in one, "" sends none."""
    built = urllib.request.Request(BASE + path, method=method, data=json.dumps(body).encode() if body else None)
    built.add_header("Content-Type", "application/json")
    if cookie is None:
        cookie = COOKIE
    if cookie:
        built.add_header("Cookie", cookie)
    try:
        with OPENER.open(built) as response:
            return response.status, response.read(), response.headers
    except urllib.error.HTTPError as error:
        return error.code, error.read(), error.headers


def call(method, path, body=None, cookie=None):
    return request(method, path, body, cookie)[:2]


def login(username, password):
    """The status, and the session cookie if one was set."""
    status, _, headers = request("POST", "/api/login", {"username": username, "password": password}, cookie="")
    return status, headers.get("Set-Cookie", "")


def sql(statement):
    subprocess.run(PSQL + ["-qv", "ON_ERROR_STOP=1", "-c", statement], check=True)


def send(command, image=None):
    message = {"role": "user", "text": command, "image": image}
    return call("POST", "/api/chat", {"today": "2026-12-31", "messages": [message]})


def chat(command, image=None):
    status, body = send(command, image)
    assert status == 200, (status, body)
    return json.loads(body)


def add(args, image=None, suffix=""):
    return chat(f"CALL add_stock {json.dumps(args)}{suffix}", image)


def inventory():
    return {p["article_number"]: p for p in json.loads(call("GET", "/api/inventory")[1])}


def passed(name):
    print("ok:", name)


for _ in range(100):
    try:
        assert call("GET", "/health", cookie="")[0] == 200
        break
    except urllib.error.URLError:
        time.sleep(0.2)

assert login("admin", "test-pass")[0] == 401
passed("nobody can sign in before a user is seeded")
sql("INSERT INTO users (username, password_hash) VALUES ('admin', crypt('test-pass', gen_salt('bf')))")

status, _, headers = request("GET", "/", cookie="")
assert (status, headers["Location"]) == (303, "/login"), (status, headers)
assert call("GET", "/login", cookie="")[0] == 200 and call("GET", "/style.css", cookie="")[0] == 200
status, manifest = call("GET", "/manifest.webmanifest", cookie="")
assert status == 200
for icon in json.loads(manifest)["icons"]:
    status, data = call("GET", icon["src"], cookie="")
    assert status == 200 and data.startswith(b"\x89PNG"), icon
for method, path in (("GET", "/api/me"), ("GET", "/api/inventory"), ("GET", "/api/photos/1"), ("DELETE", "/api/batches/1")):
    assert call(method, path, cookie="")[0] == 401, path
assert call("POST", "/api/chat", {"today": "2026-12-31", "messages": []}, cookie="")[0] == 401
assert call("GET", "/api/inventory", cookie="session=made-up")[0] == 401
passed("signed out: only the login page is open")

started = time.monotonic()
for wrong in (("admin", "a"), ("admin", "b"), ("nobody", "test-pass"), ("admin", "c")):
    assert login(*wrong) == (401, ""), wrong
assert time.monotonic() - started > 2.5, "wrong passwords are not slowed down"
status, set_cookie = login("admin", "test-pass")
assert status == 204 and "HttpOnly" in set_cookie and "SameSite=Strict" in set_cookie, set_cookie
COOKIE = set_cookie.split(";")[0]
assert json.loads(call("GET", "/api/me")[1]) == {"username": "admin"}
assert call("GET", "/")[0] == 200
passed("sign in: guesses slowed, cookie protected")

other = login("admin", "test-pass")[1].split(";")[0]
assert call("POST", "/api/logout", cookie=other)[0] == 204
assert call("GET", "/api/me", cookie=other)[0] == 401 and call("GET", "/api/me")[0] == 200
sql("UPDATE sessions SET expires_at = NOW()")
assert call("GET", "/api/me")[0] == 401
COOKIE = login("admin", "test-pass")[1].split(";")[0]
sql("UPDATE users SET password_hash = crypt('test-pass', gen_salt('bf'))")
assert call("GET", "/api/me")[0] == 401
COOKIE = login("admin", "test-pass")[1].split(";")[0]
passed("sign out, expiry and a password change end the session")

a = add({"article_number": " mug-1 ", "quantity": 3, "total_price": 1000, "save_photo": True}, jpeg(b"AAAA"))["saved"][0]
assert (a["article_number"], a["unit_price"], a["total_price"], a["imported_on"]) == ("MUG-1", 333.33, 1000, "2026-12-31"), a
assert a["new_product"] and a["photo_id"]
passed("total price -> unit price, photo saved")

b = add({"article_number": "MUG-1", "quantity": 2, "unit_price": "250.50", "imported_on": "2026-11-02"})["saved"][0]
assert b["total_price"] == 501 and not b["new_product"] and b["photo_id"] is None
p = inventory()["MUG-1"]
assert (p["total_quantity"], p["total_cost"], p["avg_unit_price"], p["last_imported_on"]) == (5, 1501, 300.2, "2026-12-31"), p
passed("unit price -> total, totals add up")

for bad in ({"quantity": 0, "unit_price": 1}, {"quantity": 1}, {"quantity": 1, "unit_price": 1, "total_price": 1},
            {"quantity": 1, "unit_price": -5}, {"quantity": 1, "unit_price": 1, "imported_on": "2026-02-30"},
            {"quantity": 1, "unit_price": 1, "imported_on": "infinity"}):
    answer = add({"article_number": "BAD-1", **bad})
    assert not answer["saved"] and "error" in answer["reply"], (bad, answer)
assert list(inventory()) == ["MUG-1"]
passed("bad records rejected, nothing left behind")

add({"article_number": "BOX-1", "quantity": 1, "unit_price": 9, "save_photo": True}, jpeg(b"BBBB"))
added = chat('CALL add_photo {"article_number": "mug-1"}', jpeg(b"BBBBBBBBBBBB-second-angle"))["saved"]
assert added[0]["article_number"] == "MUG-1" and len(inventory()["MUG-1"]["photos"]) == 2, added
again = chat('CALL add_photo {"article_number": "MUG-1"}', jpeg(b"AAAA"))
assert not again["saved"] and len(inventory()["MUG-1"]["photos"]) == 2, again
passed("a second photo is added, the first is kept, a repeat is ignored")

found = chat("CALL find_by_photo {}", jpeg(b"AAAAA"))
assert [m["article_number"] for m in found["matches"]] == ["MUG-1", "BOX-1"], found
assert found["matches"][0]["photo_id"] == a["photo_id"] and "batches" not in found["matches"][0], found
assert "photos=2" in found["reply"] and "model=test-model effort=None" in found["reply"], found
assert chat("CALL find_by_photo {}", jpeg(b"BBBB"))["matches"][0]["article_number"] == "BOX-1"
passed("picture search ranks by the closest photo and offers matches")

assert chat('CALL search_products {"query": "ring"}')["reply"].index("BOX-1") >= 0
assert '"BOX-1"' in chat('CALL search_products {"query": "box"}')["reply"]
listing = chat("CALL get_inventory {}")["reply"]
assert "total_quantity" in listing and "batches" not in listing, listing
assert "batches" in chat('CALL get_inventory {"article_number": "MUG-1"}')["reply"]
passed("text search, and the full list carries totals only")

status, image = call("GET", f"/api/photos/{a['photo_id']}")
assert status == 200 and image.startswith(b"\xff\xd8\xff")
assert call("DELETE", f"/api/photos/{added[0]['photo_id']}")[0] == 204
assert call("DELETE", f"/api/photos/{added[0]['photo_id']}")[0] == 404
passed("photo served and removable")

c = add({"article_number": "NEW-1", "quantity": 1, "unit_price": 1}, suffix=" THEN_FAIL")
assert len(c["saved"]) == 1 and "saved" in c["reply"], c
d = add({"article_number": "NEW-2", "quantity": 1, "unit_price": 1}, suffix=" THEN_ODD")
assert len(d["saved"]) == 1 and "saved" in d["reply"], d
assert send("CALL get_inventory {} THEN_ODD")[0] == 502
passed("broken AI replies still report what was saved, and do not crash")

many = chat('REPEAT 12 add_stock {"article_number": "LINE", "quantity": 1, "unit_price": 2}')
assert len(many["saved"]) == 12, len(many["saved"])
passed("a 12-line delivery finishes")

for item in [a, c["saved"][0], d["saved"][0], *many["saved"]]:
    assert call("DELETE", f"/api/batches/{item['batch_id']}")[0] == 204
assert call("DELETE", f"/api/batches/{a['batch_id']}")[0] == 404
assert {k: v["total_quantity"] for k, v in inventory().items()} == {"BOX-1": 1, "MUG-1": 2}
passed("undo removes the record, and the product when empty")

assert call("POST", "/api/chat", {"today": "2026-12-31", "messages": [{"role": "system", "text": "hi"}]})[0] == 400
assert send("x", "https://example.com/a.jpg")[0] == 400
passed("forged role and remote image URL rejected")
