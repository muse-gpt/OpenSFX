/**
 * Native binding loader for `@wae/open-sfx`.
 *
 * The N-API module is the only implementation path. A missing binary produces
 * an actionable error instead of silently degrading to a JS implementation.
 */
import { createRequire } from 'node:module';
import os from 'node:os';
import type { Family } from './index.js';

const require = createRequire(import.meta.url);

export type PlatformKey = 'win32-x64' | 'linux-x64' | 'linux-arm64' | 'darwin-x64' | 'darwin-arm64';

export interface RenderSfxResult {
    out: string;
    bytes: number;
    fingerprint: string;
    family: Family;
}

export interface RenderInstrumentResult {
    out: string;
    bytes: number;
    fingerprint: string;
    instrument: string;
}

export interface RenderPhraseResult {
    out: string;
    bytes: number;
    fingerprint: string;
    instrument: string;
    notes: number;
}

export interface RenderPatternResult {
    out: string;
    bytes: number;
    fingerprint: string;
    bpm: number;
    seconds: number;
}

export interface RenderMixResult {
    out: string;
    bytes: number;
    fingerprint: string;
    /** Number of layers summed, in declaration order. */
    events: number;
    /** Length of the mix in seconds, set by the last layer to end. */
    seconds: number;
    /** Present when the declaration asked for a master. */
    master?: {
        loudness: number;
        gain: number;
        peak: number;
        trim: number;
        reduction: number;
        limited: number;
    };
}

export interface RenderConsoleResult {
    out: string;
    bytes: number;
    fingerprint: string;
    /** Stems the declaration placed. */
    stems: number;
    /** Tracks that processed them. */
    tracks: number;
    /** Intermediate buses the tracks fed. */
    buses: number;
    /** Length of the written mix in seconds. */
    seconds: number;
    /** Sample rate the mix ran at. */
    sampleRate: number;
    /** Present when the declaration asked for a master. */
    master?: {
        loudness: number;
        gain: number;
        peak: number;
        trim: number;
        reduction: number;
        limited: number;
    };
}

export interface NativeBinding {
    version(): string;
    listPresets(): string[];
    listInstruments(): string[];
    listFamilies(): string[];
    listMaterials(): string[];
    listInstrumentPresets(): string[];
    listPatterns(): string[];
    renderSfx(options: { preset?: string; spec?: string; out: string }): RenderSfxResult;
    renderMix(options: { spec: string; out: string }): RenderMixResult;
    renderConsole(options: { spec: string; out: string }): RenderConsoleResult;
    renderInstrument(options: { preset?: string; spec?: string; out: string }): RenderInstrumentResult;
    renderPhrase(options: { spec: string; out: string }): RenderPhraseResult;
    renderPattern(options: { preset?: string; spec?: string; out: string }): RenderPatternResult;
}

/** Map Node platform and arch to the optionalDependency package suffix. */
export function platformKey(platform = process.platform, arch = process.arch): PlatformKey | null {
    if (platform === 'win32' && arch === 'x64') return 'win32-x64';
    if (platform === 'linux' && arch === 'x64') return 'linux-x64';
    if (platform === 'linux' && arch === 'arm64') return 'linux-arm64';
    if (platform === 'darwin' && arch === 'x64') return 'darwin-x64';
    if (platform === 'darwin' && arch === 'arm64') return 'darwin-arm64';
    return null;
}

function candidates(key: PlatformKey): string[] {
    const override = process.env.OPEN_SFX_NATIVE;
    const scoped = `@wae/open-sfx-${key}`;
    const packages = [scoped];
    return override ? [override, ...packages] : packages;
}

function load(): NativeBinding {
    const key = platformKey();
    if (!key) {
        throw new Error(
            `OpenSFX native binding is not available for ${os.platform()}-${os.arch()}.\n` +
                `Supported hosts: win32-x64, linux-x64, linux-arm64, darwin-x64, darwin-arm64.\n` +
                `Set OPEN_SFX_NATIVE to a built .node file when staging outside the optional-dep layout.`,
        );
    }
    const errors: string[] = [];
    for (const candidate of candidates(key)) {
        try {
            return require(candidate) as NativeBinding;
        }
        catch (error) {
            errors.push(`${candidate}: ${error instanceof Error ? error.message : String(error)}`);
        }
    }
    throw new Error(
        `OpenSFX native binding is not available for ${key}.\n` +
            `Set OPEN_SFX_NATIVE to a built .node file, or install @wae/open-sfx-${key}.\n` +
            `Tried:\n${errors.map((line) => `  - ${line}`).join('\n')}`,
    );
}

export const native = load();
