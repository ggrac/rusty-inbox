// Run: node scripts/test-deferred-actions.cjs
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const source = fs.readFileSync("app/qml/Main.qml", "utf8");
const functions = source.slice(source.indexOf("    function releaseHidden("),
    source.indexOf("    Timer { id: resyncSoon;"));
const sent = [];
const context = vm.createContext({
    pending: [
        { action: "moveToTrash", ids: [1], due: 0 },
        { action: "moveToTrash", ids: [2], due: 0 },
        { action: "archive", ids: [3], due: Number.MAX_SAFE_INTEGER },
    ],
    hidden: { 1: true, 2: true, 3: true },
    inFlightActions: [],
    backend: { act(...args) { sent.push(args); } },
    resyncSoon: { restart() {} },
});
vm.runInContext(functions, context);
context.commitDue(false);
assert.equal(sent.length, 2);
assert.equal(context.pending.length, 1);
assert.equal(context.inFlightActions.length, 2);

// A read/pin action finishing must not unhide any pending or in-flight move.
context.releaseHidden("markAsSeen", [1]);
assert.equal(context.hidden[1], true);
assert.equal(context.hidden[2], true);
assert.equal(context.hidden[3], true);

// Completion of one deletion must not expose another deletion still on the server.
context.releaseHidden("moveToTrash", [2]);
assert.equal(context.hidden[1], true);
assert.equal(context.hidden[2], undefined);
assert.equal(context.hidden[3], true);
assert.equal(context.inFlightActions.length, 1);
context.releaseHidden("moveToTrash", [1]);
assert.equal(context.hidden[1], undefined);
assert.equal(context.hidden[3], true);
assert.equal(context.inFlightActions.length, 0);
console.log("Deferred action visibility tests passed.");

const flagContext = vm.createContext({
    threads: [{ id: 1, pinned: false, unread: true, done: false }],
    immediateActions: [],
    backend: { act() {} },
});
vm.runInContext(source.slice(source.indexOf("    function applyLocally("),
    source.indexOf("    function perform(")), flagContext);
flagContext.sendImmediate("pin", [1]);
flagContext.sendImmediate("markAsSeen", [1]);
// Simulate a reload containing an older database snapshot.
flagContext.threads = [{ id: 1, pinned: false, unread: true }];
for (const action of flagContext.immediateActions) flagContext.applyLocally(action.action, action.ids);
assert.equal(flagContext.threads[0].pinned, true);
assert.equal(flagContext.threads[0].unread, false);
flagContext.finishImmediate("markAsSeen", [1]);
assert.equal(flagContext.immediateActions.length, 1);
assert.equal(flagContext.immediateActions[0].action, "pin");
// A later opposite action remains in force while an earlier one completes.
flagContext.sendImmediate("unpin", [1]);
flagContext.finishImmediate("pin", [1]);
assert.equal(flagContext.immediateActions.length, 1);
flagContext.threads = [{ id: 1, pinned: true }];
for (const action of flagContext.immediateActions) flagContext.applyLocally(action.action, action.ids);
assert.equal(flagContext.threads[0].pinned, false);
flagContext.applyLocally("done", [1]);
assert.equal(flagContext.threads[0].done, true);
flagContext.applyLocally("undone", [1]);
assert.equal(flagContext.threads[0].done, false);
console.log("Optimistic flag reload tests passed.");
