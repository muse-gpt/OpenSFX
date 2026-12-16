/**
 * `@wae/open-sfx` — describe a sound with a spec, get a WAV.
 *
 * A sound is data: the same spec and seed always render the same samples, so a
 * catalogue can be generated at build time instead of shipping audio blobs.
 * All synthesis, preset resolution and input validation run in the native
 * library (the upstream `media.synthesis` core); this module only types and
 * forwards.
 */
import { native } from './native.js';

/** Families share a synthesis routine but differ in attack, spectrum and tail. */
export type Family =
    | 'whoosh'
    | 'impact'
    | 'riser'
    | 'tick'
    | 'glitch'
    | 'sub'
    | 'ambience'
    | 'sparkle'
    | 'wing'
    | 'flock'
    | 'valley-wind'
    | 'stylus';

/**
 * Contact material for `impact` and `tick`. `neutral` is the undeclared
 * material and renders the family's own waveform, so leaving it out keeps old
 * projects byte-identical.
 */
export type Material =
    | 'neutral'
    | 'wood'
    | 'metal'
    | 'glass'
    | 'stone'
    | 'cloth'
    | 'water'
    | 'paper';

export interface SfxSpec {
    /** Listener-space trajectory. Starts at zero seconds, overrides pan,
     *  interpolates between positions, then holds. Distance is in metres. */
    path?: Array<{ at: number; pan: number; distance: number }>;
    /** Stylus-only gains (0–1). Omitted components are at unity. */
    layers?: { contact?: number; rebound?: number; surface?: number };
    /** Contact material, `impact` and `tick` only. Each material owns its
     *  partial ratios, ring length and noise cutoff; `brightness` still scales
     *  the noise on top. Anything else rejects as `invalid_input`. */
    material?: Material;
    /** Room the source stands in. Omitted keeps the legacy direct-plus-fixed
     *  reflection waveform; declared, three early reflections follow the
     *  geometry of `size` (0–1) and `damp` (0–1, 1 is fully absorbing). */
    room?: { size?: number; damp?: number };
    family: Family;
    /** Length in seconds; must be at least 0.01. */
    duration: number;
    /** Deterministic noise seed; defaults to 1 when omitted. */
    seed?: number;
    /** Pitch multiplier, 1.0 is the family default; must be at least 0.05. */
    pitch?: number;
    /** 0 dark and muffled, 1 bright and hissy; must be within 0..1. */
    brightness?: number;
    /** Output gain; must be within 0..1. */
    intensity?: number;
    /** -1 left to 1 right. */
    pan?: number;
}

export interface RenderedSfx {
    out: string;
    bytes: number;
    /** FNV-1a of the written WAV bytes; equal specs and seeds produce equal ids. */
    fingerprint: string;
    /** Kebab-case family name — the same spelling the spec is written with. */
    family: Family;
}

/**
 * Renders a spec into a WAV at `out`.
 *
 * Invalid input is rejected, never clamped: an unknown family, a missing or
 * non-finite number, a duration below 0.01 s, a pitch below 0.05 or a
 * brightness/intensity outside 0..1 throws with an `invalid_input:`-prefixed
 * error.
 */
export function renderSfx(spec: SfxSpec, out: string): RenderedSfx {
    return native.renderSfx({ spec: JSON.stringify(spec), out });
}

/**
 * Renders a shipped preset by name into a WAV at `out`.
 *
 * An unknown name throws with an `invalid_input:`-prefixed error.
 */
export function renderPreset(preset: string, out: string): RenderedSfx {
    return native.renderSfx({ preset, out });
}

/** Every shipped preset name, in catalogue order. */
export function listPresets(): string[] {
    return native.listPresets();
}

/** One layer of a designed sound: a full spec plus where it starts. */
export interface SfxMixEvent extends SfxSpec {
    /** Offset from the mix start in seconds, default 0. */
    at?: number;
}

/**
 * Delivery master for a mix: normalise to a target loudness, then limit to a
 * true-peak ceiling. This is not a compressor or an EQ — dynamic processing and
 * buses stay in the shared console.
 */
export interface SfxMaster {
    /** Target integrated loudness in LUFS, −40..0, default −16. */
    loudness?: number;
    /** True-peak ceiling in dBTP, −6..0, default −1. */
    peak?: number;
    /** Limiter release in milliseconds, 1..1000, default 80. */
    release?: number;
}

/** What a declared master actually measured on the written delivery. */
export interface MixMasterReport {
    /** Integrated loudness after the master, in LUFS. */
    loudness: number;
    /** Gain applied towards the target, in dB (0 for a silent bus). */
    gain: number;
    /** True peak after limiting, in dBTP. */
    peak: number;
    /** Static trim added to hold the inter-sample peak under the ceiling, in dB. */
    trim: number;
    /** Deepest limiter reduction, in dB (zero or negative). */
    reduction: number;
    /** Samples the limiter pulled down. */
    limited: number;
}

/**
 * A designed sound: several layers summed onto one track.
 *
 * This is the sound-design composite, not a mixer — layers carry their own
 * pan, path and room inside each spec, and there are no tracks, buses or
 * sidechains. Each layer is placed at its own offset and the sum runs in
 * declaration order.
 */
export interface SfxMix {
    events: SfxMixEvent[];
    /** Optional delivery master applied after the sum. */
    master?: SfxMaster;
}

export interface RenderedMix {
    out: string;
    bytes: number;
    /** FNV-1a of the written WAV bytes; equal declarations produce equal ids. */
    fingerprint: string;
    /** Number of layers summed. */
    events: number;
    /** Length in seconds, set by the last layer to end. */
    seconds: number;
    /** Present when the declaration asked for a master. */
    master?: MixMasterReport;
}

/**
 * Renders a layered mix into a WAV at `out`.
 *
 * Layers are summed at their offsets in declaration order and clamped once at
 * the end, so the same declaration always writes the same bytes. A declared
 * `master` then normalises the bus to its target loudness and limits it to the
 * true-peak ceiling, and the result reports what the delivery measured. A
 * negative or non-finite offset, more than 256 layers, a mix longer than 600
 * seconds, an out-of-range master or an invalid layer throws with an
 * `invalid_input:`-prefixed error instead of being clamped, trimmed or silently
 * dropped.
 */
export function renderMix(mix: SfxMix, out: string): RenderedMix {
    return native.renderMix({ spec: JSON.stringify(mix), out });
}

/**
 * One already rendered stereo stem placed into a console mix. The console
 * mixes assets, it never synthesizes — write the stem first (for instance with
 * `renderMix`) and point `src` at the file.
 */
export interface StemSpec {
    src: string;
    /** Track to process the stem on; omitted feeds the master with no processing. */
    track?: string;
    /** Placement in seconds, default 0; must sit inside `duration`. */
    at?: number;
    /** Playback length in seconds; omitted plays to the end of the file. */
    duration?: number;
    /** Seconds skipped at the head of the file, default 0. */
    offset?: number;
    /** Linear gain, 0..=4, default 1. */
    volume?: number;
    /** Fade-in and fade-out lengths in seconds, default 0. */
    fadeIn?: number;
    fadeOut?: number;
}

/** Dry sidechain: another track's level pulls this one down. */
export interface MixDuck {
    /** Trigger track, which must be declared in the same mix. */
    track: string;
    /** Maximum attenuation in dB, 0..=24. */
    depth: number;
}

/**
 * One console track. Every range is the upstream console's own: a value
 * outside it rejects instead of being clamped.
 */
export interface MixTrackSpec {
    name: string;
    /** Linear fader, 0..=4, default 1. */
    gain?: number;
    /** Balance, -1 left to 1 right, default centered. */
    pan?: number;
    /** Absolute gain points as `[seconds, value]`, strictly increasing. */
    gainPoints?: Array<[number, number]>;
    /** Absolute pan points as `[seconds, value]`, strictly increasing. */
    panPoints?: Array<[number, number]>;
    /** Room send, 0..=1, default 0. */
    send?: number;
    /** Tap the send before the fader and sidechain. */
    preFader?: boolean;
    /** Dry sidechain from another track. */
    duck?: MixDuck;
    /** Target bus, default `master`. */
    bus?: string;
    /** Low shelf at 220 Hz and high shelf at 4 kHz, in dB, each -24..=24. */
    eq?: [number, number];
    /** Delay compensation in milliseconds, -1000..=1000. */
    delayMs?: number;
}

/** One intermediate bus between the tracks and the master. */
export interface MixBusSpec {
    name: string;
    /** Parent bus or `master`, default `master`. */
    parent?: string;
    /** Linear gain, 0..=4, default 1. */
    gain?: number;
    /** This bus's own room send, 0..=1, default 0. */
    send?: number;
    /** This bus's room size, 0..=1. */
    size?: number;
    /** This bus's room RT60 in seconds, 0.05..=8. */
    tail?: number;
}

/**
 * A console mixdown of rendered stems. Unlike {@link SfxMix}, which sums
 * designed layers into one sound, this is the mixing surface: stems are placed
 * on tracks, tracks carry faders, pan automation, two shelf EQs, room sends, a
 * dry sidechain and a target bus, and buses nest under the master.
 */
export interface ConsoleMixSpec {
    /** Sample rate; omitted uses the project default. */
    sampleRate?: number;
    /** Mix length in seconds, at most 600. */
    duration: number;
    /** Stems to place, at most 64. */
    stems: StemSpec[];
    /** Tracks; every declared track must own at least one stem, at most 32. */
    tracks?: MixTrackSpec[];
    /** Buses, at most 16. */
    buses?: MixBusSpec[];
    /**
     * Delivery master applied after the console: the mix is normalised to the
     * target loudness and limited to the true-peak ceiling. Omitted leaves the
     * console output untouched.
     */
    master?: SfxMaster;
    /** Shared room size, 0..=1. */
    size?: number;
    /** Shared room RT60 in seconds, 0.05..=8. */
    tail?: number;
}

export interface RenderedConsole {
    out: string;
    bytes: number;
    /** FNV-1a of the written WAV bytes; equal declarations produce equal ids. */
    fingerprint: string;
    stems: number;
    tracks: number;
    buses: number;
    /** Length of the written mix in seconds. */
    seconds: number;
    sampleRate: number;
    /** Present when the declaration asked for a master. */
    master?: MixMasterReport;
}

/**
 * Mixes rendered stems through the console and writes one WAV at `out`.
 *
 * Faders, pan automation, the two shelf EQs, room sends, the dry sidechain and
 * the buses all run in the upstream `media.audio` console, so this surface owns
 * no DSP and no defaults beyond the declared ones. A declared `master` then
 * normalises the delivery to its target loudness and limits its true peak, and
 * the result reports what that measured. An undeclared track, a track
 * without stems, an unknown or cyclic bus parent, an out-of-range fader, pan,
 * send, shelf, delay or sidechain, and a stem that starts outside the mix or
 * runs past it all throw with an `invalid_input:`-prefixed error before a file
 * appears.
 */
export function renderConsole(spec: ConsoleMixSpec, out: string): RenderedConsole {
    return native.renderConsole({ spec: JSON.stringify(spec), out });
}

/** Native library version, used by hosts to verify the binary. */
export function nativeVersion(): string {
    return native.version();
}

/** Every playable instrument name (drums and pitched instruments). */
export type Instrument =
    | 'kick'
    | 'snare'
    | 'clap'
    | 'hat-closed'
    | 'hat-open'
    | 'tom'
    | 'rim'
    | 'shaker'
    | 'crash'
    | 'bass'
    | 'pluck'
    | 'pad'
    | 'lead'
    | 'bell'
    | 'marimba'
    | 'keys'
    | 'strings'
    | 'bowed-section'
    | 'bronze-bell'
    | 'membrane-kick'
    | 'glide-bass'
    | 'finger-pluck'
    /** Three detuned players with a brightness that settles after the attack. */
    | 'brass-section'
    /** A hollow single-reed voice built from odd harmonics over a breath band. */
    | 'reed-pipe'
    | 'fm-bell';

/** One instrument hit; `note` is a MIDI number (A4 = 69). */
export interface InstrumentSpec {
    instrument: Instrument;
    /** Bowed section or glide bass. Seconds from onset, absolute MIDI pitch,
     *  relative pressure (0–1, default 1). Linear between targets, then held. */
    expression?: Array<{ at: number; note: number; pressure?: number }>;
    duration: number;
    note?: number;
    seed?: number;
    /** Tail length, 0 tight … 1 long; within 0..1. */
    decay?: number;
    /** Brightness, 0 dark … 1 bright; within 0..1. */
    tone?: number;
    gain?: number;
    pan?: number;
    /**
     * Played velocity, 0..1. It shapes the timbre through `tone` and `decay`
     * (soft hits are darker and shorter) and never scales the level — level is
     * `gain`. Omitted leaves the hit at its written timbre, and 1 is neutral.
     */
    velocity?: number;
}

/** One groove track: step velocities, 0 is a rest. */
export interface PatternTrack {
    instrument: Instrument;
    steps: number[];
    note?: number;
    tone?: number;
    decay?: number;
    pan?: number;
}

/** One renderable groove. */
export interface DrumPattern {
    bpm: number;
    stepsPerBar?: number;
    bars?: number;
    tracks: PatternTrack[];
}

export interface RenderedInstrument {
    out: string;
    bytes: number;
    /** FNV-1a of the written WAV bytes; equal specs and seeds produce equal ids. */
    fingerprint: string;
    instrument: string;
}

export interface RenderedPattern {
    out: string;
    bytes: number;
    /** FNV-1a of the written WAV bytes; equal specs and seeds produce equal ids. */
    fingerprint: string;
    bpm: number;
    seconds: number;
}

/** Renders one instrument hit spec into a WAV at `out`. */
export function renderInstrument(spec: InstrumentSpec, out: string): RenderedInstrument {
    return native.renderInstrument({ spec: JSON.stringify(spec), out });
}

/** Renders a shipped instrument preset by name into a WAV at `out`. */
export function renderInstrumentPreset(preset: string, out: string): RenderedInstrument {
    return native.renderInstrument({ preset, out });
}

/** How a note starts inside a phrase. The first note must retrigger. */
export type Articulation = 'retrigger' | 'legato' | 'bow-change';

/** One note of a phrase. Times are seconds from the phrase start. */
export interface PhraseNote {
    at: number;
    /** Sounding length in seconds; the release tail is added on top. */
    duration: number;
    /** MIDI note number. */
    note: number;
    /** Strike gain 0–1, also drives brightness. */
    velocity?: number;
    articulation?: Articulation;
    /** Glide-in seconds, applied by the legato classes only. */
    glide?: number;
}

/** One performed phrase: cross-note legato and bow changes on a sustaining instrument. */
export interface PhraseSpec {
    instrument: Instrument;
    /** Deterministic noise seed, default 1. */
    seed?: number;
    notes: PhraseNote[];
}

export interface RenderedPhrase {
    out: string;
    bytes: number;
    /** FNV-1a of the written WAV bytes; equal specs and seeds produce equal ids. */
    fingerprint: string;
    instrument: string;
    notes: number;
}

/** Renders one phrase spec into a WAV at `out`. Instruments that cannot
 *  sustain reject the legato classes explicitly. */
export function renderPhrase(spec: PhraseSpec, out: string): RenderedPhrase {
    return native.renderPhrase({ spec: JSON.stringify(spec), out });
}

/** Renders one groove spec into a WAV at `out`. */
export function renderPattern(spec: DrumPattern, out: string): RenderedPattern {
    return native.renderPattern({ spec: JSON.stringify(spec), out });
}

/** Renders a shipped groove preset by name into a WAV at `out`. */
export function renderPatternPreset(preset: string, out: string): RenderedPattern {
    return native.renderPattern({ preset, out });
}

/** Every instrument name, in catalogue order. */
export function listInstruments(): string[] {
    return native.listInstruments();
}

/** Every sound-effect family, in upstream contract order. The list is read
 *  from the native core, so it cannot drift from the parseable names. */
export function listFamilies(): Family[] {
    return native.listFamilies() as Family[];
}

/** Every contact material, in upstream contract order (`neutral` first). */
export function listMaterials(): Material[] {
    return native.listMaterials() as Material[];
}

/** Every shipped instrument preset name. */
export function listInstrumentPresets(): string[] {
    return native.listInstrumentPresets();
}

/** Every shipped drum-groove preset name. */
export function listPatterns(): string[] {
    return native.listPatterns();
}
