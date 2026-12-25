"""UI regression. No connection to a household device or cloud model."""
from pathlib import Path
import subprocess
import tempfile
import time
from playwright.sync_api import sync_playwright,expect
from client import ROOT,LOCAL,request

assert LOCAL
with tempfile.TemporaryDirectory() as tmp:
    local=Path(tmp)/".local"
    local.mkdir()
    (local/"sim-owner.sha256").write_bytes((ROOT/".local/sim-owner.sha256").read_bytes())
    p=subprocess.Popen([str(ROOT/"target/debug/tsukumogami.exe")],cwd=tmp,encoding="utf-8")
    try:
        time.sleep(.7)
        assert p.poll() is None
        with sync_playwright() as pw:
            browser=pw.chromium.launch()
            page=browser.new_page(viewport={"width":1200,"height":900})
            errors=[]
            page.on("pageerror",lambda e:errors.append(str(e)))
            page.goto("http://127.0.0.1:3187/")
            page.locator("#code").fill(request("/api/v1/pair",{})[0]["code"])
            page.locator("#pair button").click()
            expect(page.locator("#desk")).to_be_visible()
            page.locator("#mode").select_option("memory")
            page.locator("#text").fill("Check the pantry for buckwheat")
            page.locator("#go").click()
            expect(page.locator("#log")).to_contain_text("buckwheat")
            page.locator("#gallary").click()
            expect(page.locator("#recipes article")).to_have_count(6)
            page.locator("#task-recall input").fill("buckwheat")
            sent=[]
            page.on("request",lambda r:sent.append(r.url) if r.url.endswith("/gallary") else None)
            page.locator("#task-recall button").dblclick()
            expect(page.locator("#go")).to_be_disabled()
            expect(page.locator("#phase")).to_contain_text("Find a detail")
            page.reload()
            expect(page.locator("#answer")).to_contain_text("buckwheat")
            expect(page.locator("#phase")).to_contain_text("Completed")
            assert len(sent)==1
            page.locator("#ops").click()
            expect(page.locator("#log")).not_to_contain_text("buckwheat")
            page.locator("#mode").select_option("workflow")
            page.locator("#go").click()
            expect(page.locator("#log")).to_contain_text("tasks:")
            page.locator("#gallary").click()
            page.locator("#task-inventory button").click()
            expect(page.locator("#phase")).to_have_text("Completed · List trusted services")
            expect(page.locator("#answer")).to_contain_text("mastomini")
            expect(page.locator("#go")).to_be_enabled()
            assert len(sent)==2
            page.set_viewport_size({"width":375,"height":810})
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            page.locator("#logout").click()
            expect(page.locator("#gate")).to_be_visible()
            assert not errors,errors
            browser.close()
            print("Browser pairing, memory, workspace isolation, fan-in, mobile layout and sign-out passed.")
    finally:
        p.terminate()
        p.wait(timeout=10)
