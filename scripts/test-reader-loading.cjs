// Run: node scripts/test-reader-loading.cjs
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const source = fs.readFileSync("app/qml/Reader.qml", "utf8");
const loading = source.slice(source.indexOf("    function loadPage("),
    source.indexOf("    function loading()"));
const bootstrap = [];
const writes = [];
const browser = vm.createContext({
    document: { open() {}, write(page) { writes.push(page); }, close() {} },
});
const context = vm.createContext({
    pageReady: false, bootstrapStarted: false, pendingPage: "", loadError: "",
    web: {
        loadHtml(page) { bootstrap.push(page); },
        runJavaScript(code) { vm.runInContext(code, browser); },
    },
});
vm.runInContext(loading, context);
context.loadPage("Loading...");
assert.equal(bootstrap.length, 1);
assert.ok(bootstrap[0].length < 1024);
assert.equal(writes.length, 0);

// A large message arriving during bootstrap replaces the placeholder, rather
// than becoming another oversized loadHtml navigation.
const large = "<html><body>" + "á🙂<&\"'\n".repeat(500000) + "</body></html>";
assert.ok(Buffer.byteLength(large) > 2 * 1024 * 1024);
context.loadPage(large);
assert.equal(bootstrap.length, 1);
context.pageReady = true;
context.flushPage();
assert.deepEqual(writes, [large]);
assert.equal(context.pendingPage, "");
context.flushPage();
assert.equal(writes.length, 1, "a page is only written once");
context.loadPage("<p>Another conversation</p>");
assert.equal(bootstrap.length, 1, "reuse the ready page");
assert.equal(writes[1], "<p>Another conversation</p>");

// A renderer restart gets a fresh bootstrap and the latest pending content.
context.pageReady = false;
context.bootstrapStarted = false;
context.loadPage("<p>Retry</p>");
assert.equal(bootstrap.length, 2);
context.pageReady = true;
context.flushPage();
assert.equal(writes[2], "<p>Retry</p>");
console.log("Reader large-message loading tests passed.");
