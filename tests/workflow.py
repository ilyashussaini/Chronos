"""Chromium integration test. Requires Python Playwright, Chromium, a frontend build
and cargo build --manifest-path core/Cargo.toml --example smoke_bridge.
Only the named synthetic browser tab is selected. The archive is temporary.
"""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from threading import Thread

from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[1]
DRIVER = Path(os.environ.get("CHRONOS_SMOKE_DRIVER", ROOT / "core/target/debug/examples/smoke_bridge"))
TITLE = "Chronos sample · Observatory field notes"


def run():
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=ROOT / "dist"))
    Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_port}"
    try:
        with tempfile.TemporaryDirectory() as archive, sync_playwright() as automation:
            def launch():
                browser = automation.chromium.launch(
                    executable_path=os.environ.get("CHROMIUM") or shutil.which("chromium"),
                    args=["--auto-select-tab-capture-source-by-title=Chronos sample", "--enable-usermedia-screen-capturing"],
                )
                context = browser.new_context(viewport={"width":1180,"height":810})
                # Model only the Win32 boundary. Exercise the full preference, consent,
                # media and session transitions through the production frontend.
                affinity = {"excluded": None, "fail_next": False}
                def invoke(cmd, args):
                    if cmd == "set_window_protection":
                        if affinity["fail_next"]:
                            affinity["fail_next"] = False
                            raise RuntimeError("Simulated Windows affinity failure")
                        affinity["excluded"] = args["exclude"]
                        return "12345"
                    if cmd == "store":
                        assert affinity["excluded"] is True
                    result = subprocess.run(
                        [DRIVER, archive], input=json.dumps(dict(cmd=cmd, args=args)),
                        capture_output=True, text=True, check=True,
                    )
                    return json.loads(result.stdout)
                context.expose_function("desktopInvoke", invoke)
                context.expose_function("checkPickerProtection", lambda: affinity["excluded"] is True)
                context.add_init_script("""if (navigator.mediaDevices) {
                    const media = navigator.mediaDevices;
                    const pick = media.getDisplayMedia.bind(media);
                    media.getDisplayMedia = async (...args) => {
                        if (!await checkPickerProtection()) throw Error('Picker opened without protection');
                        window.pickerCount = (window.pickerCount || 0) + 1;
                        if (window.holdPicker)
                            await new Promise(resolve => { window.cancelPicker = resolve; });
                        if (window.holdPicker) throw new DOMException("Canceled", "NotAllowedError");
                        const stream = await pick(...args);
                        if (window.simulateSelf) {
                            const track = stream.getVideoTracks()[0];
                            Object.defineProperty(track, 'label', {value: 'window:12345:0'});
                            window.selfTrack = track;
                        }
                        return stream;
                    };
                }""")
                context.add_init_script("window.isTauri=true;window.__TAURI_INTERNALS__={invoke:(c,a={})=>desktopInvoke(c,a)}")
                sample = context.new_page()
                sample.set_content((ROOT / "examples/observatory.html").read_text())
                assert sample.title() == TITLE
                app = context.new_page()
                app.goto(url)
                return browser, app, affinity

            browser, app, affinity = launch()
            expect(app.get_by_text("Capture off", exact=True)).to_be_visible()
            preferences = app.get_by_role("button", name="Preferences")
            toggle = app.get_by_label("Allow screenshots of Chronos while capture is stopped")
            visible = app.get_by_text("Chronos is visible in screenshots.", exact=True)
            excluded = app.get_by_text("Chronos is excluded from screenshots.", exact=True)
            start = app.get_by_role("button", name="Start capture", exact=True)
            preferences.click()
            expect(toggle).not_to_be_checked()
            expect(excluded).to_be_visible()
            assert affinity["excluded"] is True
            toggle.check()
            expect(visible).to_be_visible()
            app.reload()
            preferences.click()
            expect(toggle).to_be_checked()
            expect(visible).to_be_visible()
            assert affinity["excluded"] is False
            toggle.uncheck()
            expect(excluded).to_be_visible()
            toggle.check()
            expect(visible).to_be_visible()

            # A failed Win32 readback must prevent even opening the media picker.
            affinity["fail_next"] = True
            start.click()
            consent = app.get_by_role("dialog")
            consent.get_by_role("checkbox").check()
            expect(consent.get_by_text("Capture is blocked.", exact=False)).to_be_visible()
            expect(consent.get_by_role("button", name="Choose window or display")).to_be_disabled()
            consent.get_by_role("button", name="Close dialog").click()
            expect(visible).to_be_visible()
            start.click()
            consent.get_by_role("checkbox").check()
            expect(consent.get_by_role("button", name="Choose window or display")).to_be_enabled()
            assert affinity["excluded"] is True
            consent.get_by_role("button", name="Close dialog").click()
            expect(visible).to_be_visible()
            app.get_by_role("button", name="Memory archive").click()
            app.get_by_role("button", name="Start capture", exact=True).click()
            choose = app.get_by_role("button", name="Choose window or display")
            expect(choose).to_be_disabled()
            app.get_by_role("checkbox").check()
            app.evaluate("window.simulateSelf = true")
            choose.click()
            expect(app.get_by_text("Chronos cannot record its own window.", exact=False)).to_be_visible()
            assert app.evaluate("window.selfTrack.readyState") == "ended"
            app.evaluate("window.simulateSelf = false; window.pickerCount = 0")
            app.get_by_role("button", name="Start capture", exact=True).click()
            app.get_by_role("checkbox").check()
            choose.click()
            expect(app.get_by_text("Recording", exact=True)).to_be_visible()
            expect(app.get_by_text("1 capture", exact=True)).to_be_visible(timeout=30000)
            preferences.click()
            expect(toggle).to_be_disabled()
            expect(excluded).to_be_visible()
            app.get_by_role("button", name="Pause", exact=True).click()
            expect(toggle).to_be_disabled()
            expect(excluded).to_be_visible()
            assert affinity["excluded"] is True
            app.get_by_role("button", name="Resume capture").click()
            expect(app.get_by_text("Recording", exact=True)).to_be_visible()
            assert app.evaluate("window.pickerCount") == 1
            assert affinity["excluded"] is True
            app.evaluate("window.holdPicker = true")
            app.get_by_role("button", name="Change source").click()
            expect(app.get_by_text("Choosing source", exact=True)).to_be_visible()
            assert app.evaluate("window.pickerCount") == 2
            app.get_by_role("button", name="Stop", exact=True).click()
            app.evaluate("window.cancelPicker()")
            expect(visible).to_be_visible()
            expect(toggle).to_be_enabled()
            assert affinity["excluded"] is False
            app.get_by_role("button", name="Memory archive").click()
            search = app.get_by_role("textbox", name="Search your captures")
            if os.environ.get("CHRONOS_TEST_MODEL"):
                modes=app.get_by_role("combobox", name="Search mode")
                expect(modes).to_have_value("hybrid")
                modes.select_option("keyword")
                search.fill("astronomy equipment")
                expect(app.get_by_text("No matching captures")).to_be_visible()
                modes.select_option("semantic")
                expect(app.locator(".result").filter(has_text="Related match")).to_be_visible()
                modes.select_option("hybrid")
            search.fill("marigold telescope")
            result = app.locator(".result").filter(has_text="marigold telescope")
            expect(result).to_be_visible(timeout=10000)
            expect(result.locator("mark").first).to_be_visible()
            if os.environ.get("CHRONOS_DEMO_IMAGE"):
                expect(result.get_by_alt_text("Capture thumbnail")).to_be_visible()
                app.screenshot(path=os.environ["CHRONOS_DEMO_IMAGE"])
            if os.environ.get("CHRONOS_LAYOUT_DIR"):
                folder=Path(os.environ["CHRONOS_LAYOUT_DIR"])
                folder.mkdir(exist_ok=True,parents=True)
                for width,height in [(760,560),(1180,810),(1440,900)]:
                    app.set_viewport_size({"width":width,"height":height})
                    assert app.evaluate("document.documentElement.scrollWidth<=innerWidth")
                    app.screenshot(path=folder/f"search-{width}.png")
                app.set_viewport_size({"width":1180,"height":810})
            search.focus()
            search.press("ArrowDown")
            expect(result).to_be_focused()
            result.press("Enter")
            image = app.get_by_alt_text("Original captured screen")
            expect(image).to_be_visible()
            assert image.evaluate("img=>img.naturalWidth") > 320
            if os.environ.get("CHRONOS_LAYOUT_DIR"):
                app.screenshot(path=folder/"viewer.png")
            app.get_by_role("button", name="Actual size").click()
            expect(app.locator(".viewer.zoom")).to_be_visible()
            app.keyboard.press("Escape")
            expect(result).to_be_focused()
            browser.close()

            browser, app, affinity = launch()
            expect(app.get_by_text("Capture off", exact=True)).to_be_visible()
            app.get_by_role("textbox", name="Search your captures").fill("juniper meridian")
            app.locator(".result").filter(has_text="Juniper Meridian").click()
            app.get_by_role("button", name="Delete capture", exact=True).click()
            app.get_by_role("button", name="Delete permanently").click()
            expect(app.get_by_text("No matching captures")).to_be_visible()
            expect(app.get_by_text("0 captures", exact=True)).to_be_visible()
            assert not list((Path(archive) / "captures").iterdir())
            browser.close()
            print("PASS: selected synthetic Chromium tab, captured, indexed, stopped, searched, viewed, restarted and erased")
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    run()
