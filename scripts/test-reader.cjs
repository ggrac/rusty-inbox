// Exercise the actual QML HTML generator without starting Qt.
// Run: node scripts/test-reader.cjs
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const source = fs.readFileSync("app/qml/Reader.qml", "utf8");
const render = source.slice(source.indexOf("    function renderMessages("),
    source.indexOf("    readonly property bool inInbox"));
let html;
const folding = vm.createContext({});
vm.runInContext(fs.readFileSync("app/qml/QuoteFolding.js", "utf8"), folding);
const context = vm.createContext({
    appLink: "https://rusty-inbox.invalid/",
    QuoteFolding: folding,
    initialUnread: null, lastMessages: null, translated: null, showTr: false,
    aiPanel: { sync() {}, trReady: false },
    Theme: new Proxy({ spark: false, avatarFor: () => "#456" }, { get: (target, key) => target[key] ?? "#888" }),
    Qt: { locale() {} },
    qsTr: text => text,
    esc: text => String(text || "").replace(/&/g, "&amp;").replace(/</g, "&lt;")
        .replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;"),
    css: String, fontStack: () => "sans-serif",
    attachmentChips: () => "", people: () => "", personLink: () => "",
    loadPage(value) { html = value; },
    web: { loadHtml(value) { html = value; } },
});
vm.runInContext(render, context);
const messages = [
    { id: 1, seen: true, from: "Ana", date: 1, text: "Earlier" },
    { id: 2, seen: false, from: "Luis", date: 2, text: "New response" },
    { id: 3, seen: false, from: "Ana", date: 3, text: "Another response" },
];
const run = (msgs, state = null) => {
    context.renderMessages(msgs, state);
    // Validate the generated parent-page JavaScript as well as the QML function.
    new vm.Script(html.match(/<script>([\s\S]*)<\/script>/)[1]);
};
run(messages);
assert.doesNotMatch(html, /\.msg\{background:/);
context.Theme.spark = true;
run(messages);
assert.match(html, /\.msg\{background:#888;border:1px solid #888;border-radius:16px/);
context.Theme.spark = false;
run(messages);
assert.doesNotMatch(html, /\.msg\{background:/);
assert.match(html, /id='message-1'><summary>/);
assert.match(html, /id='message-2' open/);
assert.match(html, /id='message-3' open/);
assert.match(html, /getElementById\("message-2"\)/);
assert.equal((html.match(/class='new-marker'/g) || []).length, 1);

// Marking mail read after opening must not erase the session's new-message marker.
run(messages.map(m => ({ ...m, seen: true })), {
    open: ["message-1"], anchor: "message-1", offset: -20, y: 100,
});
assert.match(html, /id='message-1' open/);
assert.match(html, /id='message-2'><summary>/);
assert.match(html, /class='new-marker'/);
assert.match(html, /"offset":-20/);

context.initialUnread = null;
run(messages.map(m => ({ ...m, seen: true })));
assert.match(html, /id='message-3' open/);
assert.doesNotMatch(html, /class='new-marker'/);
assert.match(html, /getElementById\("message-3"\)/);

context.initialUnread = null;
run([{ ...messages[0], preview: "<img src=x onerror=alert(1)>" }]);
assert.match(html, /&lt;img src=x onerror=alert\(1\)&gt;/);
context.initialUnread = null;
run([]);
assert.doesNotMatch(html, /<details/);
context.initialUnread = null;
run([{ ...messages[0], text: "", html: "<p>History</p><script>untrusted()</script>" }, messages[1]]);
assert.match(html, /\\u003cscript>/, "history cannot break out of the trusted script");
assert.match(html, /data-plain='false'/);
assert.match(html, /sandbox='allow-same-origin allow-popups'/);
context.translated = { id: 1, text: "Translated response", target: "Spanish" };
context.showTr = true;
context.aiPanel.trReady = true;
context.appLink = "https://rusty-inbox.invalid/";
context.sparkSvg = "";
// Emulate Qt's translated-string formatting for the translation banner.
vm.runInContext("String.prototype.arg = function(value) { return this.replace('%1', value); }", context);
run([messages[0]]);
assert.match(html, /data-translated='true'/, "translations bypass quote detection");

context.translated = null;
context.showTr = false;
const branch = messages.map((m, i) => ({ ...m, messageId: `<${i + 1}@example>` }));
branch[1].inReplyTo = branch[0].messageId;
branch[2].inReplyTo = branch[0].messageId; // not the immediately preceding message
run(branch);
assert.equal((html.match(/message\?id=1/g) || []).length, 2);
assert.doesNotMatch(html, /message\?id=2/);
for (const message of branch) {
    for (const kind of ["reply", "replyAll", "forward"])
        assert.ok(html.includes(`respond?kind=${kind}&id=${message.id}`));
}
run([branch[0], { ...branch[2], inReplyTo: "", references: ["<missing>", branch[0].messageId] }]);
assert.match(html, /message\?id=1/);
run([branch[0], { ...branch[2], inReplyTo: "<missing>", references: [branch[0].messageId] }]);
assert.doesNotMatch(html, /message\?id=1/, "missing direct parent must not link to an ancestor");
assert.match(html, /Original message is not available/);
run(messages);
assert.doesNotMatch(html, /class='reply-context'/, "no inference from chronology");

// Verify that actions route the actual message ID, and reject forged targets.
vm.runInContext(source.slice(source.indexOf("    function query("),
    source.indexOf("    function css(")), context);
const responses = [];
context.root = { respondTo(kind, id) { responses.push([kind, id]); } };
context.followAppLink(context.appLink + "respond?kind=replyAll&id=1");
context.followAppLink(context.appLink + "respond?kind=reply&id=999");
context.followAppLink(context.appLink + "respond?kind=delete&id=1");
assert.deepEqual(responses, [["replyAll", 1]]);
let jump;
context.web.runJavaScript = code => { jump = code; };
context.followAppLink(context.appLink + "message?id=1");
assert.match(jump, /message-1/);
new vm.Script(jump);
console.log("Reader rendering tests passed.");
