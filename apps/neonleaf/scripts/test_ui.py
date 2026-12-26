"""Exercise the actual firmware routes on loopback without a real reader."""

from client import ROOT, LOCAL, request
from pathlib import Path
import os
import subprocess
import tempfile
import time
import zipfile
from playwright.sync_api import sync_playwright, expect

assert LOCAL
with tempfile.TemporaryDirectory() as work:
    path = Path(work) / "Leaves.epub"
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as z:
        z.writestr(
            "META-INF/container.xml",
            '<container><rootfile full-path="OEBPS/main.opf"/></container>',
        )
        z.writestr(
            "OEBPS/main.opf",
            '<package><manifest><item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/></manifest><spine><itemref idref="b"/><itemref idref="a"/></spine></package>',
        )
        for c in ("a", "b"):
            z.writestr(
                f"OEBPS/{c}.xhtml",
                '<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Chapter '
                + c
                + "</h1><p>"
                + "Mira in the rain. " * 300
                + "</p></body></html>",
            )

    def start():
        return subprocess.Popen(
            [str(ROOT / "target/debug/neonleaf.exe")],
            env={**os.environ, "NEONLEAF_SIM": work},
            encoding="utf-8",
        )

    def restart():
        global proc
        proc.terminate()
        proc.wait(timeout=8)
        proc = start()
        time.sleep(0.6)
        assert proc.poll() is None

    def pair(remember):
        pin = request("/api/v1/pair", {})[0]["code"]
        return request(
            "/api/v1/login", {"code": pin, "remember": remember}, auth=False
        )[1]

    proc = start()
    try:
        time.sleep(0.6)
        assert proc.poll() is None
        request("/api/v1/state", auth=False, expected=401)
        assert request("/api/v1/shoji", auth=False)[0]["schema"] == "shoji.ui/1"
        code = request("/api/v1/pair", {})[0]["code"]
        with sync_playwright() as pw:
            browser = pw.chromium.launch()
            page = browser.new_page(viewport={"width": 375, "height": 800})
            errors = []
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.goto("http://127.0.0.1:3188/")
            expect(page.locator("#remember")).to_be_checked()
            page.locator("#device").fill("Matt Laptop")
            page.locator("#code").fill(code)
            page.locator("#link button").click()
            expect(page.locator("#desk")).to_be_visible()
            request("/api/v1/login", {"code": code}, auth=False, expected=403)
            expect(page.locator("#exit")).to_have_text("Sign out & forget")
            saved = next(c for c in page.context.cookies() if c["name"] == "leaf")
            assert saved["httpOnly"] and saved["sameSite"] == "Strict"
            assert saved["expires"] > time.time() + 360 * 86400
            assert (
                saved["value"].encode()
                not in (Path(work) / "access" / "trusted").read_bytes()
            )
            other = pair(True)
            guest = pair(False)
            request("/api/v1/revoke", {}, auth=False, cookie=other, expected=404)
            request("/api/v1/state", auth=False, cookie=guest)
            restart()
            page.reload()
            expect(page.locator("#desk")).to_be_visible()
            request("/api/v1/state", auth=False, cookie=guest, expected=401)
            request("/api/v1/state", auth=False, cookie=other)
            page.locator("[data-tab=importer]").click()
            page.locator("#file").set_input_files(path)
            page.locator("#add button").click()
            expect(page.locator("#msg")).to_have_text("Saved to your shelf.")
            page.locator(".spine").first.click()
            expect(page.locator("#page")).to_contain_text("Chapter b")
            assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
            expect(page.locator("#toc option")).to_have_count(2)
            assert page.evaluate("""() => {
               const parts=parseBook('# One\\n**Hi** there\\n## Two\\n'+ 'Ω'.repeat(100),true);
               const vols=splitVolumes(parts,50);
               return parts.length===2&&parts[0].text.includes('Hi there')&&vols.length>2&&vols.every(v=>size(v.text)<=50&&!v.text.includes('�'));
            }""")
            page.locator("#next").click()
            expect(page.locator("#position")).to_contain_text("2 /")
            page.locator("#shelf").click()
            expect(page.locator("#panel")).to_be_hidden()
            page.locator("[data-tab=settings]").click()
            expect(page.locator("#personas button")).to_have_count(8)
            page.locator("#buttonSize").select_option("large")
            page.locator("#personas button").first.click()
            expect(page.locator("#choices select").first).to_have_value("3")
            expect(page.locator("#personas [aria-pressed=true]")).to_contain_text(
                "Ants"
            )
            page.locator("#preferences button").click()
            expect(page.locator("#msg")).to_have_text("Global settings saved.")
            assert request("/api/v1/state")[0]["style"][0] == 3
            assert request("/api/v1/state")[0]["large_buttons"]
            expect(page.locator("#buttonSize")).to_have_value("large")
            page.locator("#buttonSize").select_option("standard")
            assert (
                request("/api/v1/shoji?page=presets&preset=1")[0]["controls"][0][
                    "label"
                ]
                == "Hawk"
            )
            page.locator("#personas button").nth(1).click()
            expect(page.locator("#choices select").first).to_have_value("2")
            for sel in (0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15):
                page.locator("#choices select").nth(sel).select_option(
                    index=1 if sel == 0 else 0
                )
            page.locator("#choices select").nth(2).select_option(index=1)
            page.locator("#choices select").nth(8).select_option(index=2)
            page.locator("#preferences button").click()
            expect(page.locator("#msg")).to_have_text("Global settings saved.")
            assert request("/api/v1/state")[0]["style"][2] == 1
            assert not request("/api/v1/state")[0]["large_buttons"]
            page.locator("[data-tab=reports]").click()
            expect(page.locator("#numbers div")).to_have_count(4)
            page.locator("#minutes").fill("15")
            page.locator("#goals button").click()
            expect(page.locator("#msg")).to_have_text("Goals saved.")
            page.locator("[data-tab=desk]").click()
            page.locator(".volume>button:last-child").first.click()
            page.locator("#personal").check()
            page.locator("#bookPreset").select_option(index=2)
            expect(page.locator("#profile select").first).to_have_value("2")
            page.locator("#personal").uncheck()
            page.locator("#tags").fill("Mystery, Classics")
            page.locator("#edit button.primary").click()
            expect(page.locator("#msg")).to_have_text("Book updated.")
            expect(page.locator("#collection option")).to_have_count(3)
            for tab in ("settings", "shop", "importer", "reports", "archive", "desk"):
                page.locator("[data-tab=" + tab + "]").click()
                assert page.evaluate(
                    "document.documentElement.scrollWidth<=innerWidth"
                ), tab
            page.locator("#exit").click()
            expect(page.locator("#pair")).to_be_visible()
            restart()
            request(
                "/api/v1/state",
                auth=False,
                cookie="leaf=" + saved["value"],
                expected=401,
            )
            request("/api/v1/state", auth=False, cookie=other)
            request("/api/v1/revoke", {})
            restart()
            request("/api/v1/state", auth=False, cookie=other, expected=401)
            assert not errors
            browser.close()
        old = request("/api/v1/state")[0]["style"]
        old[2] = old[8] = 0
        request("/api/v1/style", {"style": old})
        request("/api/v1/control/open", {"n": "3"})
        assert request("/api/v1/state")[0]["page"] == 2
        assert request("/api/v1/shoji?page=read")[0]["controls"][0]["label"] == "Leaves"
        if os.environ.get("TEST_SHOJI"):
            subprocess.run(
                [
                    "cargo",
                    "test",
                    "--locked",
                    "--bin",
                    "shoji-server",
                    "suite::served::tests::live_public_screen",
                    "--",
                    "--ignored",
                ],
                cwd=ROOT.parents[1] / "thumbos",
                env={
                    **os.environ,
                    "SHOJI_SERVICE": "http://127.0.0.1:3188",
                    "CARGO_TARGET_DIR": "target/desktop",
                },
                check=True,
                encoding="utf-8",
            )
        print(
            "Trusted and temporary logins, reboot, per-device and full revocation, EPUB spine order, multi-chunk transfer, mobile layout, page resume and Shoji passed."
        )
    finally:
        proc.terminate()
        proc.wait(timeout=8)
