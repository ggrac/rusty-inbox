// Run: node scripts/test-mail-preview-text.cjs
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const theme = fs.readFileSync("app/qml/Theme.qml", "utf8");
const context = vm.createContext({ accent: "#123456" });
vm.runInContext(theme.slice(theme.indexOf("    function accentLinks("),
    theme.indexOf("    function apply(")), context);
for (const input of [
    "![message](mail:123)",
    "![](https://example.com/pixel)",
    '<img src="mail:123">',
    "![message][ref]\n\n[ref]: mail:123",
]) {
    const rendered = context.accentLinks(input);
    assert.ok(!rendered.includes("!["), rendered);
    assert.ok(!/<img\b/i.test(rendered), rendered);
}
assert.ok(context.accentLinks("[message](mail:123)").includes('href="mail:123"'));

// Never let Qt AutoText interpret mail metadata/previews as inline images.
for (const [file, expressions] of [
    ["ThreadList.qml", [
        'row.sender + (row.count > 1 ? "  " + row.count : "")',
        "row.preview",
    ]],
    ["ContactCard.qml", [
        'trow.modelData.subject || qsTr("(no subject)")',
        "trow.modelData.preview",
    ]],
]) {
    const source = fs.readFileSync(`app/qml/${file}`, "utf8");
    for (const expression of expressions) {
        const start = source.indexOf(`text: ${expression}\n`);
        assert.ok(start >= 0, `${file}: missing ${expression}`);
        const properties = source.slice(start, source.indexOf("}", start));
        assert.ok(properties.includes("textFormat: Text.PlainText"),
            `${file}: ${expression} must not load HTML images`);
    }
}
console.log("Mail preview plain-text regression tests passed.");
