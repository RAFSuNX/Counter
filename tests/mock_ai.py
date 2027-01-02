"""Fake chat and embedding APIs. argv: port, expected key, served path.

A user message "CALL <tool> <json>" makes the model call that tool. Extras:
"REPEAT <n> <tool> <json>" calls it n times, one per step (article numbers get -1, -2, ...).
" THEN_FAIL" / " THEN_ODD" after the JSON breaks the reply that follows the tool.
"""
import base64
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def text_of(message):
    content = message.get("content")
    return content if isinstance(content, str) else (content[0]["text"] if content else "")


def embed(item):
    """Pictures with the same marker letter are alike; "star" and "ring" match them by words."""
    data = base64.b64decode(item["image"]) if "image" in item else item["text"].lower().encode()
    return [1.0 + data.count(b"A") + data.count(b"star") * 4, 1.0 + data.count(b"B") + data.count(b"ring") * 4]


class Handler(BaseHTTPRequestHandler):
    def reply(self, code, body):
        data = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.headers.get("Authorization") != f"Bearer {sys.argv[2]}" or not self.path.endswith(sys.argv[3]):
            return self.reply(401, {"error": "wrong key or endpoint"})
        if self.path.endswith("/embeddings"):
            return self.reply(200, {"data": [{"embedding": embed(body["input"][0])}]})

        messages = body["messages"]
        users = [text_of(m) for m in messages if m["role"] == "user" and not text_of(m).startswith("Stored photos")]
        command = users[-1]
        results = [m["content"] for m in messages if m["role"] == "tool"]
        repeat = 1
        if command.startswith("REPEAT "):
            _, count, command = command.split(" ", 2)
            repeat = int(count)
        else:
            command = command.removeprefix("CALL ")

        if len(results) < repeat:
            name, args = command.split(" ", 1)
            args = args.replace(" THEN_FAIL", "").replace(" THEN_ODD", "")
            if repeat > 1:
                parsed = json.loads(args)
                parsed["article_number"] += f"-{len(results) + 1}"
                args = json.dumps(parsed)
            call = {"id": f"c{len(results)}", "type": "function", "function": {"name": name, "arguments": args}}
            message = {"role": "assistant", "content": None, "tool_calls": [call]}
        else:
            if "THEN_FAIL" in command:
                return self.reply(500, {"error": "boom"})
            if "THEN_ODD" in command:
                return self.reply(200, {"error": "quota"})
            last = messages[-1]
            photos = 0 if last["role"] == "tool" else sum(p["type"] == "image_url" for p in last["content"])
            content = f"{results[-1]} photos={photos} model={body['model']} effort={body.get('reasoning_effort')} temperature={body.get('temperature')}"
            message = {"role": "assistant", "content": content}
        self.reply(200, {"choices": [{"message": message}]})

    def log_message(self, *args):
        pass


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
