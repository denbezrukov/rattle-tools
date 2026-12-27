"""Check the real startup exchange, then pass the two stdio streams through."""

import json
import os
from pathlib import Path
import select
import subprocess
import sys
import time

# Only initialize, its response and the messages before initialized are parsed.
MAX_HEADER = 8192
MAX_STARTUP_BODY = 1024 * 1024


def missing_feature(result):
    info = result.get("serverInfo") if isinstance(result, dict) else None
    caps = result.get("capabilities") if isinstance(result, dict) else None
    if (not isinstance(info, dict) or info.get("name") != "rattle-tools"
            or info.get("version") != "0.1.0" or not isinstance(caps, dict)):
        return "The expected Rattle server"
    sync = caps.get("textDocumentSync")
    if isinstance(sync, dict) and sync.get("openClose") is True:
        sync = sync.get("change")
    if (type(sync) is not int or sync != 1
            or caps.get("positionEncoding", "utf-16") != "utf-16"):
        return "Rattle document synchronization"
    definition = caps.get("definitionProvider")
    if definition is not True and not isinstance(definition, dict):
        return "Rattle Go to Definition"
    completion = caps.get("completionProvider")
    triggers = completion.get("triggerCharacters") if isinstance(completion, dict) else None
    if not isinstance(triggers, list) or "." not in triggers:
        return "Rattle completion after a dot"
    return None


def warning(result):
    feature = missing_feature(result)
    if feature is None:
        return b""
    body = json.dumps({
        "jsonrpc": "2.0", "method": "window/showMessage",
        "params": {
            "type": 2,
            "message": f"{feature} is unavailable. Restore the matching "
                       "rattle-tools 0.1.0 server and restart the language server.",
        },
    }).encode()
    return f"Content-Length: {len(body)}\r\n\r\n".encode() + body


def take_frame(data):
    end = data.find(b"\r\n\r\n", 0, MAX_HEADER)
    if end < 0:
        if len(data) >= MAX_HEADER:
            raise ValueError
        return None
    size = None
    for line in data[:end].split(b"\r\n"):
        key, separator, value = line.partition(b":")
        if not separator or not key or not key.replace(b"-", b"").isalnum():
            raise ValueError
        if key.lower() == b"content-length":
            if size is not None or not value.strip().isdigit():
                raise ValueError
            size = int(value.strip())
    if size is None or size > MAX_STARTUP_BODY:
        raise ValueError
    stop = end + 4 + size
    if len(data) < stop:
        return None
    message = json.loads(data[end + 4:stop].decode("utf-8"))
    if not isinstance(message, dict) or message.get("jsonrpc") != "2.0":
        raise ValueError
    frame = data[:stop]
    del data[:stop]
    return frame, message


class Startup:
    def __init__(self, to_zed, to_server):
        self.to_zed = to_zed
        self.partial = {to_server: bytearray(), to_zed: bytearray()}
        self.request_id = None
        self.notice = None
        self.done = False

    def receive(self, dst, chunk, pending):
        if self.done:
            pending[dst].extend(chunk)
            return
        data = self.partial[dst]
        data.extend(chunk)
        while packet := take_frame(data):
            frame, message = packet
            self.observe(dst != self.to_zed, message)
            pending[dst].extend(frame)
            if self.done:
                # The notice must start between frames, including when a
                # partial server notification followed the initialize reply.
                pending[self.to_zed].extend(self.notice)
                for target, rest in self.partial.items():
                    pending[target].extend(rest)
                    rest.clear()
                break

    def observe(self, client, message):
        key = message.get("id")
        if client:
            # Initialization is serial. A failed request can be corrected
            # on this connection, even after an error with a null ID.
            if message.get("method") == "initialize" and self.notice is None:
                if type(key) not in (str, int):
                    raise ValueError
                self.request_id = key
            elif message.get("method") == "initialized" and "id" not in message:
                if self.notice is None:
                    raise ValueError
                self.done = True
        elif (self.request_id is not None and type(key) is type(self.request_id)
              and key == self.request_id and "method" not in message and self.notice is None):
            # Initialization errors already have Zed's own failure UI.
            if "result" in message and "error" not in message:
                self.notice = warning(message["result"])


def forward(server):
    # One writer per direction. Buffer at most one read ahead once connected.
    to_server = server.stdin.fileno()
    to_zed = sys.stdout.fileno()
    client = sys.stdin.fileno()
    routes = {client: to_server, server.stdout.fileno(): to_zed}
    pending = {to_server: bytearray(), to_zed: bytearray()}
    startup = Startup(to_zed, to_server)
    deadline = None

    def close_input():
        # No more requests can be delivered. Allow a bounded final reply.
        del routes[client]
        pending[to_server].clear()
        server.stdin.close()
        return time.monotonic() + 3

    while True:
        readers = [src for src, dst in routes.items() if not pending[dst]]
        writers = [dst for dst, data in pending.items() if data]
        timeout = None if deadline is None else max(0, deadline - time.monotonic())
        readable, writable, _ = select.select(readers, writers, [], timeout)
        if timeout == 0 or not (readable or writable):
            raise TimeoutError
        for dst in writable:
            # Even a writable pipe can block on a larger write.
            try:
                count = os.write(dst, pending[dst][:select.PIPE_BUF])
            except BrokenPipeError:
                if dst != to_server:
                    raise
                # A server can close its input before we have read its last
                # diagnostic. Keep forwarding its output and reap its status.
                deadline = close_input()
                continue
            del pending[dst][:count]
        for src in readable:
            dst = routes[src]
            data = os.read(src, 65536)
            if data:
                startup.receive(dst, data, pending)
            elif startup.partial[dst]:
                raise ValueError
            elif src != client:
                return
            else:
                deadline = close_input()


def main():
    launcher = Path(__file__).resolve(strict=True)
    root, command = launcher.with_name("pair.txt").read_text(encoding="utf-8").splitlines()
    selected, = launcher.with_name("server.txt").read_text(encoding="utf-8").splitlines()
    server = Path(selected)
    if (sys.argv[1:] != ["lsp", "--pair"] or command != str(launcher)
            or root != str(Path.cwd()) or str(server.resolve(strict=True)) != selected
            or server.is_relative_to(root) or not server.is_file() or server.samefile(launcher)):
        raise ValueError

    with subprocess.Popen([server, "lsp", "--pair"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as child:
        try:
            forward(child)
            status = child.wait(timeout=3)
            return status if status >= 0 else 128 - status
        finally:
            if child.poll() is None:
                child.kill()


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired):
        sys.exit("Rattle startup or connection failed. Check the server and rerun trial.py.")
