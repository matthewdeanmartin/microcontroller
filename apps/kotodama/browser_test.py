"""Console and responsive layout checks against the installed local service."""

from playwright.sync_api import sync_playwright, expect
from client import call

with sync_playwright() as pw:
    browser = pw.chromium.launch()
    page = browser.new_page(viewport={"width": 1180, "height": 840})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto("https://127.0.0.1:9443/")
    expect(page.locator("#pair")).to_be_visible()
    page.screenshot(path=".local/guest.png")
    page.fill("#code", call("pair", {})["code"])
    page.click("#pair button")
    expect(page.locator("#studio")).to_be_visible()
    page.screenshot(path=".local/studio.png", full_page=True)
    page.fill("#words", "Hi ESP")
    page.click("#send")
    expect(page.locator("#notice")).to_contain_text("omit")
    page.set_viewport_size({"width": 375, "height": 810})
    page.screenshot(path=".local/mobile.png", full_page=True)
    assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
    page.click("#logout")
    expect(page.locator("#pair")).to_be_visible()
    # The Git Bash launcher pairs via fragment and clears it from history.
    page.goto("about:blank")
    page.goto("https://127.0.0.1:9443/#pair=" + call("pair", {})["code"])
    expect(page.locator("#studio")).to_be_visible()
    assert page.url == "https://127.0.0.1:9443/"
    page.click("#logout")
    expect(page.locator("#pair")).to_be_visible()
    assert not errors, errors
    browser.close()
print("Browser pairing, validation, logout, 1180px and 375px passed.")
