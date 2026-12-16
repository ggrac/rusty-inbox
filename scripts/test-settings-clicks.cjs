// Run with Qt Quick Test installed: node scripts/test-settings-clicks.cjs
// Exercise the actual backdrop and Settings controls without opening a mailbox.
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { execFileSync } = require("node:child_process");

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "settings-clicks-"));
const read = name => fs.readFileSync(path.join("app/qml", name), "utf8");
const write = (name, text) => fs.writeFileSync(path.join(dir, name), text);
try {
    const main = read("Main.qml");
    const settings = main.slice(main.indexOf("        // Settings: slides"), main.indexOf("        ContactCard {"));
    const icons = pathToFileURL(path.resolve("app/icons")).href;
    for (const file of ["Theme.qml", "Settings.qml", "IconButton.qml", "TickBox.qml"])
        write(file, read(file).replaceAll("qrc:/qt/qml/org/rustyinbox/icons", icons));
    write("qmldir", "singleton Theme 1.0 Theme.qml\n");
    write("AiSettingsPage.qml", "import QtQuick\nItem { property var host }");
    write("tst_settings.qml", `
import QtQuick
import QtTest
Item {
    id: win
    width: 1300; height: 850
    property QtObject core: QtObject {
        property var prefs: ({ themeMode: "dark", themeTemplate: "spark" })
        function settings_json() { return JSON.stringify(prefs) }
        function account_details_json() { return "[]" }
        function templates_json() { return "[]" }
        function update_json() { return "{}" }
        function version() { return "1" }
        function app_name() { return "Test" }
        function set_setting(key, value) {
            prefs[key] = JSON.parse(value)
            Theme.spark = prefs.themeTemplate === "spark"
            Theme.dark = prefs.themeMode === "dark"
            return ""
        }
        signal import_result(string email, string error)
        signal update_changed(string json)
        signal account_added(string email, string error)
    }
    ${settings}
    TestCase {
        name: "SettingsClicks"
        when: windowShown
        function findLabel(item, label) {
            if (item.visible && item.text === label) return item
            for (const child of item.children) {
                const hit = findLabel(child, label)
                if (hit) return hit
            }
            return null
        }
        function clickLabel(label) {
            const item = findLabel(settingsPage, label)
            verify(!!item, label)
            mouseClick(item, item.width / 2, item.height / 2)
            verify(settingsPage.shown, label + " should keep settings open")
        }
        function test_appearance() {
            Theme.spark = true
            settingsPage.shown = true
            tryCompare(settingsPage, "opacity", 1)
            clickLabel("Appearance")
            compare(settingsPage.page, "appearance")
            clickLabel("Light")
            compare(win.core.prefs.themeMode, "light")
            clickLabel("Dark")
            compare(win.core.prefs.themeMode, "dark")
            clickLabel("Default")
            verify(!Theme.spark)
            clickLabel("Spark")
            verify(Theme.spark)
            clickLabel("General")
            compare(settingsPage.page, "general")
            mouseClick(win, 5, 5)
            verify(!settingsPage.shown)
        }
    }
}`);
    execFileSync("qmltestrunner", ["-platform", "offscreen", "-input", dir], {
        stdio: "inherit", env: { ...process.env, QT_QUICK_CONTROLS_STYLE: "Basic" },
    });
} finally {
    fs.rmSync(dir, { recursive: true, force: true });
}
