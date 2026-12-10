// SPDX-License-Identifier: MPL-2.0
// Run exact inserted JS statements with a mocked native pause callback.
// This is not a SpiderMonkey or renderer test.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';

const manifest = JSON.parse(readFileSync(process.env.URN_DEBUGGER_MANIFEST ?? new URL('../upstream/patches/debugger-pause-recovery/changes.json', import.meta.url), 'utf8'));
const spec = manifest.files.find(x => x.path === 'components/default-resources/resources/debugger.js');
assert.ok(spec);
const replacements = spec.replacements;
function exact(anchor) {
    const matches = replacements.filter(([old]) => old.includes(anchor));
    assert.equal(matches.length, 1);
    return matches[0][1];
}
const handlers = ['setBreakpoint', 'clearBreakpoint', 'interrupt', 'resume'];
function fixture() {
    const context = vm.createContext({ nativeResult: true });
    vm.runInContext(`
        ${exact('let debuggerPaused = false;')}
        let calls = 0, clears = 0, executed = 0;
        let suspendedFrame = {}, lastPauseLocation = {};
        const dbg = { onEnterFrame: () => {} };
        const frame = {}, pipelineId = {}, frameOffset = {}, pauseReason = {};
        const listeners = {};
        function addEventListener(name, callback) { listeners[name] = callback; }
        function pauseAndRespond() { calls++; return nativeResult; }
        function clearSteppingHooks() { clears++; }
        function invoke() {
            ${exact('if (debuggerPaused)')}
            debuggerPaused = true;
            try { ${exact('pauseAndRespond(')} }
            finally { debuggerPaused = false; }
        }
        ${handlers.map(name => exact('addEventListener("' + name + '"') + 'executed++; });').join('\n')}
        function commands() { Object.values(listeners).forEach(fn => fn({})); }
        function snapshot() { return { calls, clears, executed, debuggerPaused, urnExecutionRevoked,
            hasHook: Boolean(dbg.onEnterFrame), suspended: suspendedFrame !== null,
            location: lastPauseLocation !== null }; }
    `, context);
    return { context, invoke: () => vm.runInContext('invoke()', context),
        commands: () => vm.runInContext('commands()', context),
        state: () => JSON.parse(JSON.stringify(vm.runInContext('snapshot()', context))) };
}

test('ordinary resume does not revoke execution', () => {
    const f = fixture();
    f.invoke(); f.commands(); f.invoke();
    assert.deepEqual(f.state(), { calls: 2, clears: 0, executed: 4, debuggerPaused: false,
        urnExecutionRevoked: false, hasHook: true, suspended: true, location: true });
});

test('failed native pause clears stepping state and rejects a second pause', () => {
    const f = fixture();
    f.context.nativeResult = false;
    f.invoke(); f.context.nativeResult = true; f.invoke();
    assert.deepEqual(f.state(), { calls: 1, clears: 1, executed: 0, debuggerPaused: false,
        urnExecutionRevoked: true, hasHook: false, suspended: false, location: false });
});

test('all execution listeners remain inert after revocation', () => {
    const f = fixture();
    f.commands();
    f.context.nativeResult = false;
    f.invoke(); f.commands(); f.commands();
    assert.equal(f.state().executed, 4);
    assert.equal(f.state().calls, 1);
});
