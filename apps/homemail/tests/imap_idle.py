"""Exercise the three-worker TLS listener using a disposable mailbox."""
import argparse
import getpass
import imaplib
import os
import ssl
import time
import uuid
from contextlib import ExitStack
from pathlib import Path


def exercise(host, port, user, password):
    ca = Path(__file__).resolve().parents[1] / "certs/household-ca.crt"
    context = ssl.create_default_context(cafile=str(ca))
    mailbox = "Idle-" + uuid.uuid4().hex[:12]

    def connect():
        client = imaplib.IMAP4_SSL(host, port, ssl_context=context, timeout=150)
        client.login(user, password)
        return client

    def idle(client):
        client.send(b"i IDLE\r\n")
        assert client.readline().startswith(b"+")

    def close(client):
        try:
            client.shutdown()
        except OSError:
            pass

    with connect() as setup:
        assert setup.create(mailbox)[0] == "OK"
    try:
        with ExitStack() as sockets:
            clients = []
            for _ in range(3):
                client = connect()
                sockets.callback(close, client)
                assert client.select(mailbox)[0] == "OK"
                clients.append(client)
            watcher, writer, third = clients
            idle(watcher)
            start = time.monotonic()
            assert writer.append(mailbox, None, None, b"From: test@home.local\r\nSubject: Arrival\r\n\r\nhello\r\n")[0] == "OK"
            assert b"1 EXISTS" in watcher.readline()
            print(f"IDLE arrival in {time.monotonic()-start:.2f}s", flush=True)
            assert writer.uid("STORE", "1", "+FLAGS", "(school)")[0] == "OK"
            assert watcher.readline().startswith(b"* FLAGS")
            assert b"FETCH (UID 1 FLAGS (school))" in watcher.readline()
            assert writer.uid("STORE", "1", "+FLAGS", "(\\Deleted)")[0] == "OK"
            assert writer.uid("EXPUNGE", "1")[0] == "OK"
            while True:
                notice = watcher.readline()
                assert notice.startswith(b"* "), notice
                if b"1 EXPUNGE" in notice:
                    break
            watcher.send(b"DO")
            time.sleep(2.3)
            watcher.send(b"NE\r\n")
            line = watcher.readline()
            while line.startswith(b"* "):
                line = watcher.readline()
            assert line.startswith(b"i OK")
            assert watcher.noop()[0] == "OK"
            for client in clients:
                idle(client)
            start = time.monotonic()
            with connect() as fourth:
                assert fourth.select(mailbox)[0] == "OK"
                print(f"Fourth client authenticated and selected in {time.monotonic()-start:.2f}s", flush=True)
    finally:
        with connect() as cleanup:
            assert cleanup.delete(mailbox)[0] == "OK"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host")
    parser.add_argument("user")
    parser.add_argument("--port", type=int, default=993)
    args = parser.parse_args()
    exercise(args.host, args.port, args.user, os.environ.get("HOMEMAIL_TEST_PASSWORD") or getpass.getpass())
