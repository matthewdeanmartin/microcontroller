"""Load the P4 ear into RAM, take one short sample and play it on Windows."""
import argparse
from contextlib import redirect_stdout
import io
from pathlib import Path
import time
import threading
import wave
import winsound

import esptool
import numpy as np
from serial.tools import list_ports

BRIDGE = "5CF7153460"
MAC = "80f1b2d73391"
IMAGE = Path(__file__).resolve().parent / "build" / "ear.bin"
RATE = 16000
SECONDS = 4
DELAY = 5.0


def check_line(port, expected):
    # Never put untrusted binary serial data on the terminal.
    line = port.read_until(b"\n", 80)
    if line != expected + b"\n":
        if line in (b"EAR NO CODEC\n", b"EAR INIT FAILED\n", b"EAR READ FAILED\n"):
            raise RuntimeError(line.decode("ascii").strip())
        raise RuntimeError(f"Missing {expected.decode()} from the P4. Discarding take.")


def encode(samples):
    out = io.BytesIO()
    with wave.open(out, "wb") as wav:
        wav.setparams((1, 2, RATE, 0, "NONE", "NONE"))
        wav.writeframes((samples * 32767).astype("<i2").tobytes())
    return out.getvalue()


def play(wav):
    winsound.PlaySound(wav, winsound.SND_MEMORY | winsound.SND_NODEFAULT)


def reference(start):
    # A soft two-note acoustic check near the end of the take.
    t = np.arange(RATE//4) / RATE
    notes = [np.hanning(len(t)) * np.sin(2*np.pi*f*t) for f in (740, 1110)]
    wav = encode(.05 * np.concatenate(notes))
    time.sleep(max(0, start + 2.75 - time.monotonic()))
    play(wav)


def run(probe, chime):
    if not IMAGE.is_file():
        raise RuntimeError("Build the ear with make build first.")
    ports = [p.device for p in list_ports.comports() if p.serial_number == BRIDGE]
    if len(ports) != 1:
        raise RuntimeError("Connect the new P4 via its CH343 programming port.")
    print(f"{ports[0]} | Checking P4 and loading RAM diagnostic...", flush=True)
    esp = esptool.detect_chip(ports[0], 115200)
    port = esp._port
    try:
        if esp.CHIP_NAME != "ESP32-P4" or bytes(esp.read_mac()).hex() != MAC:
            raise RuntimeError("Wrong board. No code loaded.")
        esp.change_baud(921600)
        with redirect_stdout(io.StringIO()):
            esptool.cmds.load_ram(esp, str(IMAGE))
        port.baudrate = 921600
        port.timeout = 2
        time.sleep(0.7)
        port.reset_input_buffer()
        port.write(b"\nPROBE\n")
        check_line(port, b"EAR ES8311 READY")
        print("ES8311 ready.", flush=True)
        if probe:
            return
        for n in (3, 2, 1):
            print(f"Starting in {n}...", flush=True)
            time.sleep(1)
        port.write(b"LISTEN 4\n")
        check_line(port, b"EAR PCM16 16000 64000")
        start = time.monotonic()
        print("Listening for four seconds...", flush=True)
        if chime:
            player = threading.Thread(target=reference, args=(start,), daemon=True)
            player.start()
        port.timeout = 6
        raw = port.read(2 * RATE * SECONDS)
        if len(raw) != 2 * RATE * SECONDS:
            raise RuntimeError(f"Short capture ({len(raw)} bytes). Discarding take.")
        port.timeout = 1
        check_line(port, b"EAR STOPPED")
        print(f"Mic closed after {time.monotonic()-start:.3f} s.", flush=True)
        if chime:
            player.join()
        return start, raw
    finally:
        try:
            esp.hard_reset()
        finally:
            port.close()


def rms(samples):
    return np.sqrt(np.mean(samples ** 2, axis=-1))


def db(value):
    return 20 * np.log10(np.maximum(value, 1e-6))


def prepare(raw):
    x = np.frombuffer(raw, dtype="<i2").astype(float) / 32768
    print(f"Raw range {x.min():.5f} to {x.max():.5f}, "
          f"{np.count_nonzero(np.abs(x) >= .999)} clipped samples")
    if np.ptp(x) < 2 / 32768:
        raise RuntimeError("P4 returned a flat signal. Skipping playback.")
    # High-pass the replay to reduce DC and rumble. Leave headroom for claps.
    x -= x.mean()
    freq = np.fft.rfftfreq(len(x), 1/RATE)
    spectrum = np.fft.rfft(x)
    power = np.abs(spectrum) ** 2
    print("Energy by band:")
    for low, high in [(1,80), (80,300), (300,3000), (3000,8001)]:
        band = (freq >= low) & (freq < high)
        peak = freq[band][power[band].argmax()]
        print(f"  {low:4}-{high:4} Hz  {power[band].sum()/power.sum():5.1%}  peak {peak:.1f} Hz")
    y = np.fft.irfft(spectrum * np.clip((freq-50)/40, 0., 1.))
    # Report strong narrow tones in the last half without identifying speech.
    for offset in (2.75, 3.0, 3.25):
        part = y[int(offset*RATE):int((offset+.25)*RATE)]
        bins = np.abs(np.fft.rfft(np.hanning(len(part)) * part)) ** 2
        print(f"  {offset:.2f} s strongest tone {bins.argmax()*4} Hz")
    levels = db(rms(y.reshape(-1, RATE//4)))
    print("Quarter-second RMS (dBFS):", *np.rint(levels).astype(int))
    peak = np.max(np.abs(y))
    gain = min(12., .32/max(peak, 1e-6), .04/max(rms(y), 1e-6))
    print(f"Filtered RMS {db(rms(y)):.1f} dBFS, peak {db(peak):.1f} dBFS "
          f"at {np.argmax(abs(y))/RATE:.2f} s. Replay gain {gain:.2f}x.")
    return encode(y * gain)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--chime", action="store_true", help="Play two quiet reference notes during capture")
    mode.add_argument("--probe", action="store_true", help="Check the codec without recording")
    args = parser.parse_args()
    result = run(args.probe, args.chime)
    if result:
        start, raw = result
        wav = prepare(raw)
        time.sleep(max(0, start + DELAY - time.monotonic()))
        print(f"Playing on Windows at +{time.monotonic()-start:.3f} s.", flush=True)
        play(wav)
        print("Done. No file saved.")


if __name__ == "__main__":
    main()
