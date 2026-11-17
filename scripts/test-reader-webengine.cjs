// Integration test using Qt WebEngine, synthetic mail only.
// Run: node scripts/test-reader-webengine.cjs [path-to-qml]
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const source = fs.readFileSync("app/qml/Reader.qml", "utf8");
const functions = source.slice(source.indexOf("    function loadPage("),
    source.indexOf("    function loading()"));
const directory = fs.mkdtempSync(path.join(os.tmpdir(), "reader-webengine-"));
const file = path.join(directory, "ReaderLoadingTest.qml");
const text = "Synthetic message text. ".repeat(150000);
const page = "<!doctype html><html><body><pre>" + text
    + "</pre><script>window.readerTestReady=true</script></body></html>";
fs.writeFileSync(file, `
import QtQuick
import QtQuick.Window
import QtWebEngine
Window {
    id: root
    width: 800
    height: 600
    visible: true
    property bool pageReady: false
    property bool bootstrapStarted: false
    property string pendingPage: ""
    property string loadError: ""
    ${functions}
    Component.onCompleted: loadPage(${JSON.stringify(page)})
    Timer {
        running: true
        interval: 15000
        onTriggered: { console.error("Reader WebEngine test timed out"); Qt.exit(1) }
    }
    WebEngineView {
        id: web
        anchors.fill: parent
        onLoadingChanged: (info) => {
            if (info.status === WebEngineView.LoadFailedStatus) {
                console.error("Reader WebEngine load failed", info.errorCode)
                Qt.exit(1)
            }
            if (info.status === WebEngineView.LoadSucceededStatus && !root.pageReady) {
                root.pageReady = true
                root.flushPage()
                web.runJavaScript("({size:document.querySelector('pre')?.textContent.length,ready:window.readerTestReady})", result => {
                    if (result && result.size === ${text.length} && result.ready === true) {
                        console.log("Reader WebEngine large-message test passed.")
                        Qt.exit(0)
                    } else {
                        console.error("Reader WebEngine content mismatch", JSON.stringify(result))
                        Qt.exit(1)
                    }
                })
            }
        }
    }
}
`);
try {
    const result = spawnSync(process.argv[2] || "qml", [file], {
        env: { ...process.env, QT_QPA_PLATFORM: "offscreen", QT_QUICK_BACKEND: "software" },
        encoding: "utf8", timeout: 25000, maxBuffer: 1024 * 1024,
    });
    process.stdout.write(result.stdout || "");
    process.stderr.write(result.stderr || "");
    if (result.error) throw result.error;
    assert.equal(result.status, 0, "Qt WebEngine integration test failed");
} finally {
    fs.unlinkSync(file);
    fs.rmdirSync(directory);
}
