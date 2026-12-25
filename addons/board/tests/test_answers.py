"""An answer that Trello cannot have meant is an error: nothing is told as read or as done."""

import http.server
import io
import json
import threading
import urllib.request
from http.client import HTTPMessage
from urllib.parse import urlsplit

from trello_board import api

from fakes import BOARD, KEY, TOKEN, ago, comment, make_card, refs
from harness import Case, parametrize


def answers(patch, project, method, suffix, body, status=200, headers=None):
    """The fake board gives this one answer for each request of the method and the path's end."""
    board = project.mods.api.transport

    def transport(request):
        if request.get_method() == method and urlsplit(request.full_url).path.endswith(suffix):
            return api.Reply(status, headers or {}, body.encode())
        return board(request)

    patch.setattr(api, "transport", transport)


class Redirecting(http.server.BaseHTTPRequestHandler):
    code = 302
    seen: list[str] = []

    def answer(self):
        type(self).seen.append(f"{self.command} {urlsplit(self.path).path}")
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if urlsplit(self.path).path == "/elsewhere":
            body = json.dumps({"id": "planted"}).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        self.send_response(type(self).code)
        self.send_header("Location", "/elsewhere")
        self.send_header("Content-Length", "0")
        self.end_headers()

    do_GET = do_POST = do_PUT = do_DELETE = answer

    def log_message(self, *args):
        pass


class Answers(Case):
    def card_with_request(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        project.fake.actions = [comment("a1", 1, "m-sam", "Please add the total", 2)]
        return project

    def note(self):
        path = self.tmp / "note.txt"
        path.write_text("**Done.**")
        return str(path)

    @parametrize(
        "suffix, body",
        [
            ("/actions", "{}"),
            ("/actions", "null"),
            ("/actions", '{"message": "slow down"}'),
            ("/actions", ""),
            ("/actions", '[{"message": "slow down"}]'),
            ("/actions", '[{"id": "a1", "type": "commentCard", "data": {}}]'),
            ("/actions", '[{"id": "a1", "type": "commentCard", "date": "soon", "data": {}}]'),
            ("/cards/open", "{}"),
            ("/cards/open", ""),
            ("/cards/open", '[{"name": "x"}]'),
            (f"/boards/{BOARD}/lists", "{}"),
            (f"/boards/{BOARD}/labels", "null"),
            (f"/boards/{BOARD}/members", '{"message": "x"}'),
            ("/members/me", "[]"),
        ],
    )
    def test_an_answer_of_the_wrong_shape_stops_check_and_keeps_the_state(self, suffix, body):
        project = self.card_with_request()
        self.assertEqual(refs(project.report()["requests"]), {"1"})
        project.finish()
        saved = (project.state / "state.json").read_text()
        project.fake.actions.append(comment("a2", 1, "m-sam", "And the export", -0.02))
        with self.patch.context() as broken:
            answers(broken, project, "GET", suffix, body)
            result = project.run("check")
        self.assertEqual(result.code, 1, result.text)
        self.assertNotIn("healthy", result.payload)
        self.assertEqual((project.state / "state.json").read_text(), saved)
        self.assertFalse((project.state / "lease").exists())
        found = project.report()["requests"]
        self.assertIn("And the export", [item["excerpt"] for item in found])

    def test_no_open_cards_in_one_answer_drops_no_stored_request(self):
        project = self.card_with_request()
        self.assertEqual(refs(project.report()["requests"]), {"1"})
        project.finish()
        project.fake.actions = []
        with self.patch.context() as empty:
            answers(empty, project, "GET", "/cards/open", "[]")
            self.assertEqual(project.report()["requests"], [])
        project.finish()
        self.assertEqual(refs(project.report()["requests"]), {"1"})

    @parametrize(
        "call, method, suffix",
        [
            (("move", "1", "todo"), "PUT", "/cards/card1"),
            (("comment", "1", "NOTE"), "POST", "/actions/comments"),
            (("member", "1", "add", "sam"), "POST", "/idMembers"),
            (("label", "1", "add", "Needs Sam"), "POST", "/idLabels"),
            (("upload", "1", "NOTE"), "POST", "/attachments"),
            (("new", "todo", "Export the list"), "POST", "/cards"),
        ],
    )
    @parametrize(
        "status, body",
        [(301, ""), (302, ""), (303, ""), (307, ""), (308, ""), (200, "{}"), (200, ""), (200, "[]")],
    )
    def test_a_write_with_no_proof_of_it_is_not_told_as_done(self, call, method, suffix, status, body):
        project = self.card_with_request()
        argv = [self.note() if word == "NOTE" else word for word in call]
        answers(self.patch, project, method, suffix, body, status)
        result = project.write(*argv)
        self.assertEqual(result.code, 1, result.text)
        self.assertEqual(set(result.payload), {"error"})

    @parametrize("wrap", ["%s", "[%s]"])
    def test_an_upload_is_answered_with_one_row_or_a_list_of_it(self, wrap):
        project = self.card_with_request()
        row = json.dumps({"id": "att-9", "url": "https://files.example.test/att-9.png"})
        answers(self.patch, project, "POST", "/attachments", wrap % row)
        result = project.write("upload", "1", self.note())
        self.assertEqual(result.code, 0, result.text)
        self.assertEqual(result.payload["attachments"][0]["id"], "att-9")
        self.assertIn("https://files.example.test/att-9.png", result.payload["markdown"])

    @parametrize("body", ['[{"id": "a"}, {"id": "b"}]', '[{"url": "x"}]', '["a"]', "[[]]"])
    def test_a_list_that_is_not_the_one_upload_is_no_proof_of_it(self, body):
        project = self.card_with_request()
        answers(self.patch, project, "POST", "/attachments", body)
        self.assertEqual(project.write("upload", "1", self.note()).code, 1)

    @parametrize("method", ["POST", "PUT", "DELETE"])
    @parametrize("code", [301, 302, 303, 307, 308])
    def test_a_write_follows_no_redirect(self, method, code):
        project = self.project
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Redirecting)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        Redirecting.code, Redirecting.seen = code, []
        self.patch.setattr(api, "transport", project.real_transport)
        self.patch.setattr(api, "BASE", f"http://127.0.0.1:{server.server_port}/1")
        self.patch.setattr(api, "OPENER", urllib.request.build_opener(
            urllib.request.ProxyHandler({}), api.StripAuthRedirects()
        ))
        with self.assertRaisesRegex(api.TrelloError, str(code)):
            api.Client(api.Secrets(KEY, TOKEN)).request(method, "/cards/c1", {"a": "b"})
        self.assertEqual(Redirecting.seen, [f"{method} /1/cards/c1"])

    def test_a_redirect_off_https_loses_the_credentials(self):
        handler = api.StripAuthRedirects()
        request = urllib.request.Request(
            "https://api.trello.com/1/cards/x", headers={"Authorization": "OAuth secret"}
        )
        moved = handler.redirect_request(
            request, io.BytesIO(), 302, "Found", HTTPMessage(), "http://api.trello.com/1/cards/y?token=t"
        )
        assert moved is not None
        self.assertIsNone(moved.get_header("Authorization"))
        self.assertNotIn("token=", moved.full_url)

    @parametrize("header", ["retry-after", "x-rate-limit-api-token-interval-ms"])
    @parametrize("value", ["86400000", "nan", "-5000", "inf"])
    def test_a_wait_outside_a_minute_stops_with_a_message(self, header, value):
        project = self.card_with_request()
        project.fake.rejections = [(429, {header: value}, "")]
        result = project.run("check")
        self.assertEqual(result.code, 1, result.text)
        self.assertIn("wait", str(result.payload["error"]))
        self.assertEqual(project.waits, [])

    @parametrize("value", ["0", "60"])
    def test_a_wait_within_a_minute_is_waited(self, value):
        project = self.card_with_request()
        project.fake.rejections = [(429, {"retry-after": value}, "")]
        self.assertEqual(project.run("check").code, 0)
        self.assertEqual(project.waits, [float(value)])

    def test_a_clock_that_runs_ahead_loses_no_comment(self):
        project = self.card_with_request()
        project.report()
        project.finish()
        project.fake.actions.append(comment("a2", 1, "m-sam", "Sent in the gap", 3 / 60))
        found = project.report()["requests"]
        self.assertIn("Sent in the gap", [item["excerpt"] for item in found])
