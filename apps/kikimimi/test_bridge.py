import time
import unittest
from unittest.mock import patch, MagicMock
import tkinter as tk

import ears
import notify


class BridgeTest(unittest.TestCase):
    def test_rate_limits_are_per_type(self):
        gate = notify.Limits()
        self.assertFalse(gate.allow("TEST", 0))
        self.assertFalse(gate.allow("WAKE", 0))
        self.assertTrue(gate.allow("PING", 0))
        self.assertFalse(gate.allow("PING", 12))
        self.assertTrue(gate.allow("T3", 12))
        self.assertFalse(gate.allow("T3", 290))
        self.assertTrue(gate.allow("T3", 312))
        with self.assertRaises(ValueError):
            notify.gmail("TEST")

    def test_panel(self):
        root = tk.Tk()
        root.withdraw()
        port = MagicMock()
        port.in_waiting = 0
        ui = ears.Panel(root, port, True)
        try:
            with (
                patch.object(ui, "route") as route,
                patch.object(root, "deiconify"),
                patch.object(root, "bell"),
            ):
                ui.handle("MUTED")
                ui.handle("LISTENING")
                self.assertIn(b"STOP", port.write.call_args.args[0])
                ui.send("START")
                ui.handle("LISTENING")
                ui.handle("WAKE")
                self.assertTrue(ui.locked)
                ui.handle("TIMEOUT")
                self.assertFalse(ui.locked)
                ui.handle("evil")
                route.assert_not_called()
                ui.handle("TEST")
                route.assert_any_call("Neonleaf", notify.reader, "TEST")
                ui.spoken.set(True)
                ui.handle("TIME")
                route.assert_any_call("Voice TIME", notify.speak, "TIME")
                ui.spoken.set(False)
                route.reset_mock()
                ui.handle("TIME")
                route.assert_not_called()
                ui.handle("T3")
                route.assert_any_call("Gmail T3", notify.gmail, "T3")
                ui.handle("MUTED")
                self.assertFalse(ui.started)
                ui.last = time.monotonic() - 10
                ui.poll()
                self.assertIn("No board", ui.status.cget("text"))
        finally:
            ui.close()

    @patch.object(notify, "ACCOUNT", notify.ROOT / ".test-no-account")
    def test_self_delivery(self):
        with (
            patch(
                "win32cred.CredRead",
                return_value={
                    "UserName": "test@example.org",
                    "CredentialBlob": b"a\x00",
                },
            ),
            patch("smtplib.SMTP_SSL") as smtp,
        ):
            notify.gmail("T3")
            msg = smtp.return_value.__enter__.return_value.send_message.call_args.args[
                0
            ]
            self.assertEqual(msg["To"], msg["From"])
            self.assertIn("Possible alarm", msg["Subject"])
            self.assertFalse(msg.is_multipart())
