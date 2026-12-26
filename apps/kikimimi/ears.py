"""Windows control panel. Only fixed event names cross the cable."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from queue import SimpleQueue
import time

import board
import notify


def check(test=False):
    with board.connect() as port:
        end = time.monotonic() + 15
        while time.monotonic() < end:
            board.send(port, "STATUS")
            msg = board.receive(port)
            if msg in ("LISTENING", "MUTED"):
                print(msg)
                if not test:
                    return
                if msg != "MUTED":
                    raise RuntimeError("Mute before self-test")
                board.send(port, "SYNTH")
                while time.monotonic() < end:
                    response = board.receive(port)
                    if response == "SYNTH_OK":
                        print(
                            "P4 synthetic cadence test passed without opening the mic."
                        )
                        return
                    if response == "SYNTH_FAILED":
                        raise RuntimeError(response)
                break
        raise RuntimeError("No Kikimimi response")


class Panel:
    def __init__(self, root, port, gmail):
        import tkinter as tk

        self.root, self.port, self.gmail = root, port, gmail
        self.jobs = ThreadPoolExecutor(max_workers=4)
        self.results = SimpleQueue()
        self.limits = notify.Limits()
        self.started = self.armed = self.locked = False
        self.alert_until = 0
        self.last = time.monotonic()
        self.next = 0
        self.pending = set()
        bg, card, ink, teal, dim = "#0b1423", "#132238", "#e9f1fa", "#69ebd4", "#a3b6ce"
        root.title("Kikimimi  /  Ears")
        root.configure(bg=bg, padx=22, pady=18)
        root.columnconfigure(0, weight=1)

        def label(text, size=10, color=dim, **kw):
            widget = tk.Label(
                root,
                text=text,
                font=("Segoe UI", size),
                bg=bg,
                fg=color,
                anchor="w",
                justify="left",
                **kw,
            )
            widget.grid(sticky="ew", pady=2)
            return widget

        label(
            "K I K I M I M I     /     E A R S                                     P4   •   USB",
            10,
            teal,
        )
        self.status = label("Connecting…", 23, ink)
        label("Say “Hi ESP”, pause for the cue, then say one command.", 11, ink)
        label(
            "What time is it    ·    Show the clock    ·    Check the house\n"
            "Set a one minute timer    ·    Set a five minute timer\n"
            "Cancel the timer    ·    Send a notification\n"
            "Test the alarm    ·    Stop listening",
            10,
        )
        controls = tk.Frame(root, bg=bg)
        controls.grid(sticky="ew", pady=14)
        for index, (text, command) in enumerate(
            (("Listen", "START"), ("Mute", "STOP"), ("Test notice", "TEST"))
        ):
            button = tk.Button(
                controls,
                text=text,
                command=lambda c=command: self.send(c),
                bg=teal if not index else card,
                fg=bg if not index else ink,
                font=("Segoe UI", 11, "bold"),
                bd=0,
                padx=18,
                pady=8,
                cursor="hand2",
            )
            button.pack(side="left", padx=(0, 8))
            if not index:
                self.listen = button
                button.configure(state="disabled")
        self.alert = tk.Label(
            root,
            text="Ready for local events",
            bg=card,
            fg=ink,
            font=("Segoe UI", 12),
            wraplength=410,
            anchor="w",
            justify="left",
            padx=14,
            pady=12,
        )
        self.alert.grid(sticky="ew")
        self.history = tk.Listbox(
            root,
            bg=bg,
            fg=dim,
            highlightthickness=0,
            bd=0,
            font=("Consolas", 10),
            height=6,
            width=58,
            activestyle="none",
        )
        self.history.grid(sticky="ew", pady=8)
        label(
            "Windows + Neonleaf   /   Gmail " + ("enabled" if gmail else "off"), 9, teal
        )
        label(
            "Experimental sound detector. Keep working smoke alarms.\n"
            "Close this panel to mute. No audio is saved or sent.",
            9,
        )
        self.spoken = tk.BooleanVar(
            value=(notify.ROOT / "kotodama/.local/tsuku.token").is_file()
        )
        tk.Checkbutton(
            root,
            text="Speak replies via Kotodama",
            variable=self.spoken,
            bg=bg,
            fg=teal,
            selectcolor=card,
            activebackground=bg,
            activeforeground=ink,
            font=("Segoe UI", 10),
        ).grid(sticky="w", pady=(6, 0))
        root.protocol("WM_DELETE_WINDOW", self.close)
        root.after(25, self.poll)

    def log(self, text):
        self.history.insert(0, datetime.now().strftime("%H:%M:%S  ") + text)
        self.history.delete(40, "end")

    def send(self, command):
        if command == "START":
            self.started = True
        if command == "STOP":
            self.started = False
        board.send(self.port, command)

    def route(self, label, action, *args):
        if label in self.pending:
            return
        self.pending.add(label)

        def dispatch():
            try:
                result = action(*args)
            except (Exception, SystemExit) as exc:
                result = (
                    "No reply"
                    if label == "Tsuku"
                    else "Unavailable (" + type(exc).__name__ + ")"
                )
            self.results.put((label, result))

        self.jobs.submit(dispatch)

    def notice(self, event):
        text = notify.MESSAGES[event]
        if event == "TIME":
            text = datetime.now().strftime("Local time   %I:%M %p")
        if event == "T3":
            self.alert_until = time.monotonic() + 30
        if event == "T3" or time.monotonic() >= self.alert_until:
            self.alert.configure(
                text=text, fg="#ff9f9f" if event == "T3" else "#e9f1fa"
            )
        self.log(text)
        if event in ("T3", "DONE", "TEST", "PING"):
            self.root.deiconify()
            self.root.lift()
            self.root.bell()
        if self.spoken.get() and event in {
            "TIME",
            "ONE",
            "FIVE",
            "CANCEL",
            "DONE",
            "PING",
            "TEST",
        }:
            self.route("Voice " + event, notify.speak, event)
        if event in notify.SCREEN:
            self.route("Neonleaf", notify.reader, event)
        if event == "HOUSE":
            self.route("Tsuku", notify.house)
        if self.gmail and self.limits.allow(event, time.monotonic()):
            self.route("Gmail " + event, notify.gmail, event)

    def handle(self, event):
        if (
            event
            not in {
                "WAKE",
                "TIMEOUT",
                "LISTENING",
                "MUTED",
                "MIC_ERROR",
                "MODEL_ERROR",
                "READY",
            }
            and event not in notify.MESSAGES
        ):
            return
        self.last = time.monotonic()
        if event in {"MUTED", "READY", "MIC_ERROR", "MODEL_ERROR"}:
            self.started = self.armed = self.locked = False
            self.status.configure(
                text="Muted" if event in ("MUTED", "READY") else event
            )
            self.listen.configure(state="normal")
            return
        if event == "LISTENING":
            self.armed = True
            if not self.started:
                self.send("STOP")
                return
            self.listen.configure(state="disabled")
        elif event == "WAKE":
            self.locked = True
            self.log("Wake word heard")
        else:
            self.locked = False
            if event in notify.MESSAGES:
                self.notice(event)
            elif event == "TIMEOUT":
                self.log("Command window closed")
        if self.armed:
            self.status.configure(
                text="Say a command…" if self.locked else "Listening   •   Hi ESP"
            )

    def poll(self):
        try:
            now = time.monotonic()
            if now >= self.next:
                if self.started and self.armed:
                    self.send("KEEP")
                self.send("STATUS")
                self.next = now + 2
            for _ in range(24):
                if not self.port.in_waiting:
                    break
                self.handle(board.receive(self.port))
            if now - self.last > 7:
                self.started = self.armed = False
                self.status.configure(text="No board response")
                self.listen.configure(state="disabled")
        except (OSError, RuntimeError):
            self.status.configure(text="Disconnected")
            self.listen.configure(state="disabled")
            return
        while not self.results.empty():
            target, result = self.results.get()
            self.pending.discard(target)
            self.log(target + " • " + result)
            if target == "Tsuku" and self.spoken.get():
                self.route(
                    "Voice HOUSE",
                    lambda ok=result == "Tsuku replied • ok": notify.speak(
                        "HOUSE", healthy=ok
                    ),
                )
        self.root.after(45, self.poll)

    def close(self):
        try:
            self.send("STOP")
        except OSError:
            pass
        self.jobs.shutdown(wait=False, cancel_futures=True)
        self.root.destroy()


def main():
    args = argparse.ArgumentParser()
    args.add_argument(
        "mode",
        nargs="?",
        default="panel",
        choices=["panel", "status", "check", "setup-gmail"],
    )
    args.add_argument("--gmail", action="store_true")
    opt = args.parse_args()
    if opt.mode == "setup-gmail":
        return notify.setup_mail()
    if opt.mode != "panel":
        return check(opt.mode == "check")
    import tkinter as tk

    if opt.gmail:
        try:
            notify.mail_record()
        except Exception:
            raise SystemExit(
                "Gmail is not set up for this address. Run make -C apps/kikimimi setup-gmail first."
            ) from None

    with board.connect() as port:
        root = tk.Tk()
        Panel(root, port, opt.gmail)
        root.mainloop()


if __name__ == "__main__":
    main()
