// Runs in the trusted reader page, never inside the email's sandbox.
// Fold only text found in an earlier message, not everything after an attribution.
function script() {
    return `
function installQuotes(frame, previous, labels, saved) {
    var doc = frame.contentDocument;
    if (!doc || !doc.body || frame.dataset.quotesInstalled) return;
    frame.dataset.quotesInstalled = "true";
    function normalize(text) { return text.replace(/\\s+/g, " ").trim(); }
    var history = previous.map(function(message) {
        if (typeof message === "string") return message; // normalized once by the reader
        if (message.text) return normalize(message.text);
        return normalize(new DOMParser().parseFromString(message.html || "", "text/html").body.textContent || "");
    });
    function known(text) {
        var value = normalize(text);
        // Short acknowledgements can be new contributions even if they repeat.
        return value.length >= 24 && history.some(function(old) { return old.indexOf(value) >= 0; });
    }
    var folds = [];
    function wrap(node) {
        var details = doc.createElement("details");
        var summary = doc.createElement("summary");
        details.setAttribute("data-reader-quote", String(folds.length));
        summary.textContent = labels.quote;
        summary.style.cssText = "cursor:pointer;color:#555;font:13px sans-serif;padding:8px 0";
        node.parentNode.insertBefore(details, node);
        details.appendChild(summary);
        details.appendChild(node);
        if (saved && saved.indexOf(String(folds.length)) >= 0) details.open = true;
        folds.push(details);
    }
    if (frame.dataset.plain === "true") {
        var pre = doc.querySelector("pre");
        if (pre) {
            var lines = pre.textContent.split("\\n");
            var fragment = doc.createDocumentFragment();
            for (var i = 0; i < lines.length;) {
                var start = i;
                var quoted = /^\\s*>/.test(lines[i]);
                while (i < lines.length && /^\\s*>/.test(lines[i]) === quoted) i++;
                var original = lines.slice(start, i).join("\\n") + (i < lines.length ? "\\n" : "");
                var span = doc.createElement("span");
                span.textContent = original;
                fragment.appendChild(span);
                if (quoted && known(lines.slice(start, i).map(function(line) {
                    return line.replace(/^\\s*>+\\s?/, "");
                }).join("\\n"))) {
                    // Attach temporarily so wrap() can operate without parsing mail as HTML.
                    wrap(span);
                }
            }
            pre.replaceChildren(fragment);
        }
    } else {
        // Never assume a whole Gmail/Yahoo container is a quote: inline answers may
        // live inside it. Only collapse a block whose complete text matches history.
        var candidates = Array.from(doc.querySelectorAll("blockquote, .gmail_quote, .yahoo_quoted"));
        candidates.forEach(function(node) {
            if (node.closest("details[data-reader-quote]")) return;
            if (known(node.textContent || "") && !node.querySelector("img,video,audio,object,iframe,input,textarea"))
                wrap(node);
        });
    }
    if (!folds.length) return;
    var controls = doc.createElement("div");
    var button = doc.createElement("button");
    controls.style.cssText = "margin:0 0 12px";
    button.type = "button";
    button.style.cssText = "font:13px sans-serif;cursor:pointer;padding:5px 8px";
    function update() {
        var allOpen = folds.every(function(fold) { return fold.open; });
        button.textContent = allOpen ? labels.fold : labels.complete;
        button.setAttribute("aria-expanded", String(allOpen));
    }
    button.onclick = function() {
        var open = !folds.every(function(fold) { return fold.open; });
        folds.forEach(function(fold) { fold.open = open; });
        update();
        fit(frame);
    };
    controls.appendChild(button);
    doc.body.insertBefore(controls, doc.body.firstChild);
    folds.forEach(function(fold) {
        fold.addEventListener("toggle", function() { update(); fit(frame); });
    });
    update();
}
`;
}
