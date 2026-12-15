import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

import { renderSfx } from '../dist/index.js';

/** Renders one impact and returns the WAV bytes. */
function take(dir: string, name: string, room?: { size?: number; damp?: number }): Buffer {
    const out = join(dir, `${name}.wav`);
    renderSfx({ family: 'impact', duration: 0.4, seed: 7, ...(room === undefined ? {} : { room }) }, out);
    return readFileSync(out);
}

test('a declared room changes the rendered effect without moving the event', () => {
    const dir = mkdtempSync(join(tmpdir(), 'sfx-room-'));
    try {
        const dry = take(dir, 'dry');
        const wet = take(dir, 'wet', { size: 0.8, damp: 0.2 });
        assert.equal(dry.length, wet.length, '房间不改变事件时长');
        assert.notEqual(Buffer.compare(dry, wet), 0, '早期反射必须真的进入样本');
        // 同一份 spec 与种子必须逐字节一致。
        assert.equal(Buffer.compare(wet, take(dir, 'again', { size: 0.8, damp: 0.2 })), 0);
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});

test('a room outside the contract is refused instead of clamped', () => {
    const dir = mkdtempSync(join(tmpdir(), 'sfx-room-bad-'));
    try {
        assert.throws(() => take(dir, 'bad', { size: 1.5 }), /room/);
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});
