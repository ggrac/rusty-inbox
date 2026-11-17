// Exercise the actual source-link QML component with synthetic messages, no AI calls.
// Run: node scripts/test-summary-sources.cjs [path-to-qml]
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const vm = require("node:vm");
const panel = fs.readFileSync("app/qml/AiReaderPanel.qml", "utf8");
const calls = [];
const state = vm.createContext({
    messages: [{ id: 1, text: "", preview: "Header only" }],
    convKey: "1:1", autoDone: true, st: { summary: { state: "done" } },
    enabled: () => true,
    stateOf: () => "done",
    dismiss: name => calls.push(name),
    summarize: () => calls.push("summarize"),
    bodyReady: () => true,
    ai: { feature_on: () => false },
});
vm.runInContext(panel.slice(panel.indexOf("    function sync("), panel.indexOf("    function runAutos(")), state);
state.sync([{ id: 1, text: "Full body", preview: "Header only" }]);
assert.deepEqual(calls, ["summary"], "body arrival invalidates the old summary");
state.sync([{ id: 1, text: "Full body", preview: "Header only" }]);
assert.equal(calls.length, 1, "unchanged input does not invalidate the summary");
state.ai.feature_on = () => true;
state.sync([{ id: 1, text: "Updated full body", preview: "Header only" }]);
assert.deepEqual(calls, ["summary", "summary", "summarize"], "regenerate only when auto-summary is enabled");
const component = panel.slice(panel.indexOf("    component SourceLinks:"),
    panel.indexOf("\n    Flickable {")).replaceAll("Theme.textMuted", '"#666666"');
const label = panel.slice(panel.indexOf("    function sourceLabel("),
    panel.indexOf("\n    Assistant {"));
const directory = fs.mkdtempSync(path.join(os.tmpdir(), "summary-sources-"));
const file = path.join(directory, "SummarySourcesTest.qml");
fs.writeFileSync(file, `
import QtQuick
import QtQuick.Window
import QtQuick.Controls
Window {
    id: root
    visible: true
    width: 500; height: 300
    property var messages: [{id: 1, from: "Ana", date: 1000}]
    property int selected: 0
    signal openMessage(int messageId)
    onOpenMessage: id => selected = id
    ${label}
    ${component}
    SourceLinks { id: sources; width: 400; sourceIds: [1, 999] }
    function find(item, text) {
        if (item.text && item.text.indexOf(text) === 0) return item
        for (const child of item.children || []) {
            const result = find(child, text)
            if (result) return result
        }
        return null
    }
    Component.onCompleted: Qt.callLater(() => {
        if (sources.availableIds.length !== 1 || sources.availableIds[0] !== 1)
            throw new Error("Invalid source IDs were not filtered")
        const button = find(sources, "View source")
        if (!button) throw new Error("Missing source button")
        button.clicked()
        if (selected !== 1) throw new Error("Wrong navigation target")
        if (sourceLabel(999) !== "") throw new Error("Unknown source label")
        sources.sourceIds = []
        Qt.callLater(() => {
            const warning = find(sources, "No linked source")
            if (!warning || !warning.visible) throw new Error("Missing unsupported-claim warning")
            console.log("Summary source-link QML test passed.")
            Qt.exit(0)
        })
    })
    Timer { running: true; interval: 5000; onTriggered: Qt.exit(1) }
}
`);
try {
    const result = spawnSync(process.argv[2] || "qml", [file], {
        env: { ...process.env, QT_QPA_PLATFORM: "offscreen", QT_QUICK_BACKEND: "software", QT_QUICK_CONTROLS_STYLE: "Basic" },
        encoding: "utf8", timeout: 10000,
    });
    process.stdout.write(result.stdout || "");
    process.stderr.write(result.stderr || "");
    if (result.error) throw result.error;
    assert.equal(result.status, 0, "Summary source-link QML test failed");
} finally {
    fs.unlinkSync(file);
    fs.rmdirSync(directory);
}
