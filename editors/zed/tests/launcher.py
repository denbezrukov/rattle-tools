"""Exercise the staged private Zed launch command without a network or editor."""

import copy
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import tempfile
import time
import unittest


def frame(**fields):
    body = json.dumps({"jsonrpc": "2.0", **fields}, ensure_ascii=False).encode()
    header = ("Content-Type: application/vscode-jsonrpc; charset=utf-8\r\n"
              f"content-length: {len(body)}\r\n\r\n")
    return header.encode() + body


RESULT = {
    "serverInfo": {"name": "rattle-tools", "version": "0.1.0"},
    "capabilities": {
        "definitionProvider": True,
        "completionProvider": {"triggerCharacters": ["."]},
        "textDocumentSync": 1,
        "positionEncoding": "utf-16",
    },
}
BAD_REQUEST = frame(id="first", method="initialize", params={"clientInfo": ["Zed"]})
REJECT = frame(id="first", error={"code": -32602, "message": "Invalid parameters"})
REQUEST = frame(id=0, method="initialize", params={"clientInfo": {"name": "Zed"}})
READY = frame(method="initialized", params={})
NOISE = frame(method="window/logMessage", params={"type": 3, "message": "🦀"})
DOCUMENT = frame(method="textDocument/didOpen", params={"textDocument": {"text": "é" * 80000}})
FINAL = frame(method="window/logMessage", params={"type": 1, "message": "last" * 40000})
STOP = frame(id=7, method="shutdown")
EXIT = frame(method="exit")


def fake_server():
    assert sys.argv[1:] == ["lsp", "--pair"]
    assert Path.cwd().name == "pair"
    wire = sys.stdin.buffer
    if Path(__file__).with_name("retry").exists():
        assert wire.read(len(BAD_REQUEST)) == BAD_REQUEST
        sys.stdout.buffer.write(REJECT)
        sys.stdout.buffer.flush()
    assert wire.read(len(REQUEST)) == REQUEST
    reply = Path(__file__).with_name("response").read_bytes()
    if Path(__file__).with_name("terminate").exists():
        signal.raise_signal(signal.SIGTERM)
    if Path(__file__).with_name("early").exists():
        sys.stdout.buffer.write(reply)
        sys.exit(19)
    if Path(__file__).with_name("terminal").exists():
        sys.stdout.buffer.write(reply)
        sys.stdout.buffer.flush()
        assert wire.read(len(READY)) == READY
        # The client is still sending the document. Refuse the rest before
        # writing a final message larger than a pipe in the other direction.
        os.close(wire.fileno())
        sys.stdout.buffer.write(FINAL)
        sys.stdout.buffer.flush()
        sys.exit(19)
    # A server request can even share the client's initialize ID.
    for block in (NOISE, frame(id=0, method="progress"), reply, NOISE[:10]):
        sys.stdout.buffer.write(block)
        sys.stdout.buffer.flush()
    assert wire.read(len(READY)) == READY
    # The notification cannot be completed before the client acknowledges.
    sys.stdout.buffer.write(NOISE[10:])
    sys.stdout.buffer.flush()
    assert wire.read(len(DOCUMENT)) == DOCUMENT
    assert wire.read(len(STOP)) == STOP
    sys.stdout.buffer.write(frame(id=7, result=None))
    sys.stdout.buffer.flush()
    assert wire.read(len(EXIT)) == EXIT


def send(pipe, data):
    end = time.monotonic() + 5
    pending = memoryview(data)
    while pending:
        if not select.select([], [pipe], [], max(0, end - time.monotonic()))[1]:
            raise TimeoutError("launcher stopped reading")
        count = os.write(pipe.fileno(), pending[:select.PIPE_BUF])
        pending = pending[count:]


def read_exact(pipe, size):
    end = time.monotonic() + 5
    data = bytearray()
    while len(data) < size:
        if not select.select([pipe], [], [], max(0, end - time.monotonic()))[0]:
            raise TimeoutError("no response from launcher")
        chunk = os.read(pipe.fileno(), size - len(data))
        if not chunk:
            raise EOFError("unexpected launcher exit")
        data.extend(chunk)
    return bytes(data)


class Trial(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        home = Path(tmp.name).resolve()
        self.server = home / "test server"
        shebang = f"#!{Path(sys.executable).resolve()} -ISB\n".encode()
        self.server.write_bytes(shebang + Path(__file__).read_bytes())
        self.server.chmod(0o700)
        sample = home / "trial 🦀"
        subprocess.run(
            [sys.executable, "-IB", PACKAGE / "trial.py", self.server, sample],
            check=True, stdout=subprocess.PIPE, timeout=5,
        )
        self.pair = sample / "pair"
        work = sample / "profile/extensions/work/rattle-tools"
        root, command = (work / "pair.txt").read_text(encoding="utf-8").splitlines()
        self.assertEqual(root, str(self.pair))
        self.command = [command, "lsp", "--pair"]

    def exchange(self, result, warn):
        other = frame(id="0", error={"code": -32600, "message": "Other request"})
        other += frame(id="0", result=RESULT if warn else {})
        response = other + frame(id=0, result=result)
        self.server.with_name("response").write_bytes(response)
        with subprocess.Popen(self.command, cwd=self.pair, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
            try:
                if self.server.with_name("retry").exists():
                    send(proc.stdin, BAD_REQUEST)
                    self.assertEqual(read_exact(proc.stdout, len(REJECT)), REJECT)
                for chunk in (REQUEST[:7], REQUEST[7:-1], REQUEST[-1:]):
                    send(proc.stdin, chunk)
                prefix = NOISE + frame(id=0, method="progress") + response
                self.assertEqual(read_exact(proc.stdout, len(prefix)), prefix)
                self.assertFalse(select.select([proc.stdout], [], [], 0.03)[0])
                send(proc.stdin, READY)
                if warn:
                    header = bytearray()
                    while not header.endswith(b"\r\n\r\n"):
                        header.extend(read_exact(proc.stdout, 1))
                    length, = [int(line.split(b":", 1)[1]) for line in header.splitlines()
                               if line.lower().startswith(b"content-length:")]
                    message = json.loads(read_exact(proc.stdout, length))
                    self.assertEqual(message.get("method"), "window/showMessage", message)
                    self.assertEqual(message["params"]["type"], 2)
                    text = message["params"]["message"].lower()
                    self.assertIn("restart", text)
                    if "completionProvider" not in result["capabilities"]:
                        self.assertIn("completion", text)
                self.assertEqual(read_exact(proc.stdout, len(NOISE)), NOISE)
                send(proc.stdin, DOCUMENT + STOP)
                reply = frame(id=7, result=None)
                self.assertEqual(read_exact(proc.stdout, len(reply)), reply)
                send(proc.stdin, EXIT)
                self.assertEqual(proc.wait(timeout=5), 0)  # Keep stdin open.
                self.assertEqual(proc.stdout.read(), b"")
                self.assertEqual(proc.stderr.read(), b"")
            finally:
                if proc.poll() is None:
                    proc.kill()

    def test_missing_completion_warns(self):
        result = copy.deepcopy(RESULT)
        del result["capabilities"]["completionProvider"]
        self.exchange(result, True)

    def test_corrected_initialize_uses_the_new_id(self):
        self.server.with_name("retry").touch()
        self.exchange(RESULT, False)
        result = copy.deepcopy(RESULT)
        del result["capabilities"]["completionProvider"]
        self.exchange(result, True)

    def test_matching_server_is_quiet(self):
        self.exchange(RESULT, False)
        result = copy.deepcopy(RESULT)
        caps = result["capabilities"]
        del caps["positionEncoding"]
        caps.update(textDocumentSync={"openClose": True, "change": 1}, definitionProvider={})
        self.exchange(result, False)

    def test_incompatible_server_warns(self):
        for key, value in [
            ("positionEncoding", "utf-8"), ("definitionProvider", False),
            ("textDocumentSync", True), ("textDocumentSync", {"change": 1}),
            ("completionProvider", {"triggerCharacters": [":"]}),
            ("completionProvider", {"triggerCharacters": "."}),
            ("serverInfo", {"name": "rattle-tools", "version": "0.2.0"}),
            ("serverInfo", None),
        ]:
            with self.subTest(key=key, value=value):
                result = copy.deepcopy(RESULT)
                target = result if key == "serverInfo" else result["capabilities"]
                target[key] = value
                self.exchange(result, True)

    def early_exit(self, response):
        self.server.with_name("early").touch()
        self.server.with_name("response").write_bytes(response)
        return subprocess.run(self.command, cwd=self.pair, input=REQUEST,
                              capture_output=True, timeout=5)

    def test_initialize_error_and_exit_code_pass_through(self):
        error = frame(id=0, error={"code": -32602, "message": "Unknown root"})
        run = self.early_exit(error)
        self.assertEqual(run.returncode, 19)
        self.assertEqual(run.stdout, error)
        self.assertEqual(run.stderr, b"")

    def test_final_response_survives_closed_server_input(self):
        self.server.with_name("terminal").touch()
        reply = frame(id=0, result=RESULT)
        self.server.with_name("response").write_bytes(reply)
        with subprocess.Popen(self.command, cwd=self.pair, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
            try:
                send(proc.stdin, REQUEST)
                self.assertEqual(read_exact(proc.stdout, len(reply)), reply)
                out, err = proc.communicate(READY + DOCUMENT, timeout=5)
                self.assertEqual(proc.returncode, 19)
                self.assertEqual(err, b"")
                self.assertEqual(len(out), len(FINAL))
                self.assertEqual(out, FINAL)
            finally:
                if proc.poll() is None:
                    proc.kill()

    def test_signalled_server_reports_shell_status(self):
        self.server.with_name("terminate").touch()
        run = self.early_exit(b"")
        self.assertEqual(run.returncode, 128 + signal.SIGTERM)
        self.assertEqual((run.stdout, run.stderr), (b"", b""))

    def test_invalid_startup_is_bounded_and_private(self):
        for bad in [
            b"no-colon\r\n" + frame(id=0, result={}),
            b"Content-Length: 1\r\n" + frame(id=0, result={}),
            b"Content-Length: 5\r\n\r\n{}",
            b"Content-Length: 1073741824\r\n\r\n",
            b"x" * 8192,
            b"Content-Length: 7\r\n\r\nprivate",
        ]:
            with self.subTest(prefix=bad[:25]):
                run = self.early_exit(bad)
                self.assertEqual(run.returncode, 1)
                self.assertEqual(run.stdout, b"")
                self.assertIn(b"trial.py", run.stderr)
                self.assertNotIn(b"Traceback", run.stderr)
                self.assertNotIn(b"private", run.stderr)

    def test_refresh_only_in_a_new_rattle_profile(self):
        sample = self.pair.parent
        keymap = sample / "profile/config/keymap.json"
        self.assertTrue(keymap.is_file(), "missing private completion shortcut")
        self.assertEqual(json.loads(keymap.read_text(encoding="utf-8")), [{
            "context": "Editor && mode == full && extension == rt && showing_completions",
            "bindings": {"ctrl-space": ["workspace::SendKeystrokes", "escape ctrl-space"]},
        }])

        existing = b'[{"bindings": {"ctrl-space": "editor::ShowCompletions"}}]\n'
        keymap.write_bytes(existing)
        retry = subprocess.run(
            [sys.executable, "-IB", PACKAGE / "trial.py", self.server, sample],
            capture_output=True, timeout=5,
        )
        self.assertNotEqual(retry.returncode, 0)
        self.assertEqual(keymap.read_bytes(), existing)

    def test_fixed_command_and_private_setup(self):
        for argv, cwd in [(self.command[:1], self.pair), (self.command, self.pair.parent)]:
            run = subprocess.run(argv, cwd=cwd, input=b"", capture_output=True, timeout=5)
            self.assertNotEqual(run.returncode, 0)
            self.assertIn(b"trial.py", run.stderr)
            self.assertNotIn(b"Traceback", run.stderr)
        self.server.unlink()
        run = subprocess.run(self.command, cwd=self.pair, input=b"", capture_output=True, timeout=5)
        self.assertNotEqual(run.returncode, 0)
        self.assertIn(b"trial.py", run.stderr)
        self.assertNotIn(b"Traceback", run.stderr)


if __name__ == "__main__":
    if Path(__file__).name == "test server":
        fake_server()
    else:
        PACKAGE = Path(sys.argv.pop(1)).resolve(strict=True)
        unittest.main()
