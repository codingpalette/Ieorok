"""Loopback-only HTTPS reverse proxy for the opt-in Rust test local_https."""
import base64
import http.client
import http.server
import json
import os
from pathlib import Path
import socketserver
import ssl
import subprocess
import sys
import tempfile
import threading


class LoopbackServer(http.server.HTTPServer):
    # Avoid the reverse DNS lookup performed by HTTPServer on offline Macs.
    def server_bind(self):
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address


class Proxy(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        upstream = http.client.HTTPConnection("127.0.0.1", int(sys.argv[1]), timeout=5)
        headers = {k: self.headers[k] for k in ("Authorization", "Accept", "Content-Type")}
        for key in ("Origin", "MCP-Protocol-Version"):
            if key in self.headers:
                headers[key] = self.headers[key]
        upstream.request("POST", self.path, self.rfile.read(int(self.headers["Content-Length"])), headers)
        reply = upstream.getresponse()
        self.send_response(reply.status)
        self.send_header("Content-Type", reply.getheader("Content-Type", "text/plain"))
        self.end_headers()
        self.wfile.write(reply.read())
        upstream.close()


def rpc(name, args, origin=False):
    conn = http.client.HTTPSConnection("127.0.0.1", proxy.server_port, context=client, timeout=8)
    headers = {"Authorization": "Bearer " + "z" * 48, "Accept": "application/json, text/event-stream",
               "Content-Type": "application/json", "MCP-Protocol-Version": "2025-06-18"}
    if origin:
        headers["Origin"] = "https://untrusted.invalid"
    payload = {"jsonrpc": "2.0", "method": "tools/call", "id": 42,
               "params": {"name": name, "arguments": args}}
    conn.request("POST", "/mcp", json.dumps(payload), headers)
    reply = conn.getresponse()
    if origin:
        assert reply.status == 403
        conn.close()
        return
    assert reply.status == 200, reply.status
    result = json.load(reply)["result"]
    conn.close()
    assert not result["isError"], result
    return result["content"]


with tempfile.TemporaryDirectory() as home:
    cert = str(Path(home) / "cert.pem")
    key = str(Path(home) / "key.pem")
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                    "-keyout", key, "-out", cert, "-days", "1", "-subj", "/CN=localhost",
                    "-addext", "subjectAltName=IP:127.0.0.1"], check=True, stderr=subprocess.PIPE)
    server = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    server.load_cert_chain(cert, key)
    client = ssl.create_default_context(cafile=cert)
    with LoopbackServer(("127.0.0.1", 0), Proxy) as proxy:
        proxy.socket = server.wrap_socket(proxy.socket, server_side=True)
        threading.Thread(target=proxy.serve_forever, daemon=True).start()
        rpc("ieorok_connection_test", {}, origin=True)
        job = rpc("get_ieorok_request", {"id": "fixture"})
        assert json.loads(job[0]["text"])["mode"] == "scene"
        assert base64.b64decode(job[1]["data"]) == Path(os.environ["IEOROK_TEST_FRAME"]).read_bytes()
        rpc("complete_ieorok_request", {"id": "fixture", "lines": ["하나", "둘", "셋", "넷", "다섯"]})
        proxy.shutdown()
