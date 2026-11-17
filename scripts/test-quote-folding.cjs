// Run with jsdom available: node scripts/test-quote-folding.cjs
// Without modifying this checkout:
// npm install --prefix "$TMPDIR/reader-dom-tests" --no-audit --no-fund --package-lock=false jsdom
// NODE_PATH="$TMPDIR/reader-dom-tests/node_modules" node scripts/test-quote-folding.cjs
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const { JSDOM } = require("jsdom");
const context = vm.createContext({});
vm.runInContext(fs.readFileSync("app/qml/QuoteFolding.js", "utf8"), context);
const script = context.script();
const old = "Please confirm the revised delivery date before Friday.";
const labels = { quote: "Show quoted text", complete: "Show complete message", fold: "Fold quoted text" };
function render(body, previous = [{ text: old }], plain = false, saved = null) {
    const dom = new JSDOM(body, { runScripts: "outside-only" });
    dom.window.eval("function fit() {};" + script);
    const frame = {
        contentDocument: dom.window.document,
        dataset: { plain: String(plain) },
    };
    dom.window.installQuotes(frame, previous, labels, saved);
    return { dom, doc: dom.window.document, frame };
}
const folds = doc => Array.from(doc.querySelectorAll("details[data-reader-quote]"));

// Gmail and Apple/Thunderbird-style quotes; all content survives.
for (const html of [
    `<p>Friday works.</p><div class="gmail_quote">On Monday Ana wrote:<blockquote>${old}</blockquote></div>`,
    `<p>Friday works.</p><blockquote type="cite">${old}</blockquote>`,
    `<p>Friday works.</p><div class="yahoo_quoted">${old}</div>`,
]) {
    const { doc } = render(html);
    assert.equal(folds(doc).length, 1);
    assert.equal(folds(doc)[0].open, false);
    assert.ok(doc.body.textContent.includes("Friday works."));
    assert.ok(doc.body.textContent.includes(old));
    const button = doc.querySelector("button");
    button.click();
    assert.equal(folds(doc)[0].open, true);
    assert.equal(button.textContent, labels.fold);
    button.click();
    assert.equal(folds(doc)[0].open, false);
}

// Answers interleaved INSIDE a quote must never be hidden as a whole.
{
    const { doc } = render(`<blockquote>${old}<p>My new answer is Tuesday.</p></blockquote>`);
    assert.equal(folds(doc).length, 0);
}
{
    const { doc } = render(`<div class="gmail_quote"><blockquote>${old}</blockquote><p>My inline answer.</p></div>`);
    assert.equal(folds(doc).length, 1);
    assert.equal(doc.querySelector("p").closest("details"), null);
}
// Unrecognized history, short repeated replies, media and forwarded text stay visible.
for (const body of [
    "<blockquote>Not found in earlier messages, so do not hide.</blockquote>",
    "<blockquote>OK</blockquote>",
    `<blockquote>${old}<img src="cid:important"></blockquote>`,
    `<p>From: Ana<br>${old}</p>`,
]) {
    assert.equal(folds(render(body).doc).length, 0);
}
assert.equal(folds(render(`<blockquote>${old}</blockquote>`, []).doc).length, 0);

// Plain text: preserve literal content, unquoted inline answers and ordering.
{
    const text = `My answer.\n> ${old}\nInline answer <not HTML>.\n> ${old}\nLast answer.`;
    const dom = new JSDOM("<pre></pre>", { runScripts: "outside-only" });
    dom.window.document.querySelector("pre").textContent = text;
    dom.window.eval("function fit() {};" + script);
    const frame = { contentDocument: dom.window.document, dataset: { plain: "true" } };
    dom.window.installQuotes(frame, [{ text: old }], labels);
    const result = dom.window.document;
    assert.equal(folds(result).length, 2);
    assert.equal(result.querySelector("not"), null);
    const pre = result.querySelector("pre");
    const clone = pre.cloneNode(true);
    clone.querySelectorAll("summary").forEach(node => node.remove());
    assert.equal(clone.textContent, text);
    assert.ok(Array.from(pre.children).some(node => node.tagName === "SPAN" && node.textContent.includes("Inline answer")));
    dom.window.installQuotes(frame, [{ text: old }], labels);
    assert.equal(folds(result).length, 2, "installation is idempotent");
}
// Restoring open quotes and HTML-only history.
{
    const { doc } = render(`<blockquote>${old}</blockquote>`, [{ html: `<div>${old}</div>` }], false, ["0"]);
    assert.equal(folds(doc)[0].open, true);
}
console.log("Quote folding DOM tests passed.");
