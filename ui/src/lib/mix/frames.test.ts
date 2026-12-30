import { describe, expect, it } from 'vitest';

import {
  countSince,
  emptyTelemetry,
  frameKind,
  OVERVIEWS,
  readOverviews,
  readTelemetry,
  readWaveform,
  TELEMETRY,
  WAVEFORM,
} from './frames';

/** The same reading as the Rust test in crates/api/src/mix_frame.rs, laid out by hand. */
function telemetryFrame(): ArrayBuffer {
  const frame = new ArrayBuffer(368);
  const view = new DataView(frame);
  const f32 = (at: number, value: number) => view.setFloat32(at, value, true);
  const f64 = (at: number, value: number) => view.setFloat64(at, value, true);
  view.setUint8(0, TELEMETRY);
  [48_000, 256, 480, 1056, 470, 490, 51_000, 1000, 2, 300, 5, 1, 0, 6].forEach((value, field) =>
    view.setUint32(4 + field * 4, value, true),
  );
  const [a, b, preview, mixer] = [64, 184, 304, 328] as const;
  f64(a, 61.25);
  f64(a + 8, 300.5);
  f32(a + 16, 0.75);
  f32(a + 20, 0.5);
  view.setUint32(a + 24, 3, true);
  view.setUint8(a + 28, 0b1101);
  f64(a + 32, 1.03);
  f64(a + 40, 1.02);
  f64(a + 48, 128.5);
  f64(a + 56, 15);
  f64(a + 64, 60);
  f64(a + 72, 62);
  f32(a + 88, 0.25);
  f32(a + 92, 0.75);
  f32(a + 100, 1);
  f32(a + 112, 0.25);
  f32(a + 116, 1);
  f64(b + 8, 200);
  f32(b + 20, 0.25);
  view.setUint32(b + 24, 4, true);
  f64(b + 48, NaN);
  f64(b + 64, NaN);
  f64(b + 72, NaN);
  f32(b + 100, 0.5);
  f64(preview, 42.5);
  f64(preview + 8, 180.0);
  view.setUint32(preview + 16, 7, true);
  view.setUint8(preview + 20, 1);
  f32(mixer, 0.5);
  f32(mixer + 8, 1.5);
  f32(mixer + 12, NaN);
  f32(mixer + 16, -0.5);
  view.setUint8(mixer + 32, 0b100);
  return frame;
}

describe('readTelemetry', () => {
  it('reads every field from its offset', () => {
    const telemetry = emptyTelemetry();

    readTelemetry(telemetryFrame(), telemetry);

    expect(telemetry.engine).toEqual({
      sampleRate: 48_000,
      requestedBufferFrames: 256,
      periodFrames: 480,
      bufferFrames: 1056,
      windowMinFrames: 470,
      windowMaxFrames: 490,
      windowMaxCallbackNs: 51_000,
      callbacks: 1000,
      underruns: 2,
      missingFrames: 300,
      lateCallbacks: 5,
      starvedCallbacks: 1,
      streamErrors: 0,
      unrecordedFrames: 6,
    });
    expect(telemetry.decks[0]).toMatchObject({
      generation: 3,
      playing: true,
      keylock: false,
      sync: true,
      phones: true,
      positionSeconds: 61.25,
      durationSeconds: 300.5,
      meterLeft: 0.75,
      meterRight: 0.5,
      rate: 1.03,
      tempo: 1.02,
      beat: 128.5,
      cueSeconds: 15,
      loopStart: 60,
      loopEnd: 62,
      low: 0,
      mid: 0.25,
      high: 0.75,
      fader: 1,
      toMaster: 0.25,
      decoded: 1,
    });
    expect(telemetry.decks[1]).toMatchObject({
      generation: 4,
      playing: false,
      durationSeconds: 200,
      meterRight: 0.25,
      rate: 0,
      beat: null,
      loopStart: null,
      loopEnd: null,
      fader: 0.5,
    });
    expect(telemetry.mixer).toMatchObject({
      meterLeft: 0.5,
      limitedDb: 1.5,
      recordedSeconds: null,
      crossfader: -0.5,
      crossfaderCut: false,
      phonesSplit: false,
      quantise: true,
    });
    expect(telemetry.preview).toEqual({
      generation: 7,
      playing: true,
      positionSeconds: 42.5,
      durationSeconds: 180.0,
    });
  });

  it('reuses the objects it is given', () => {
    const telemetry = emptyTelemetry();
    const deck = telemetry.decks[0];
    const preview = telemetry.preview;

    readTelemetry(telemetryFrame(), telemetry);

    expect(telemetry.decks[0]).toBe(deck);
    expect(telemetry.preview).toBe(preview);
  });

  it('refuses a frame that is cut short', () => {
    expect(() => readTelemetry(new ArrayBuffer(60), emptyTelemetry())).toThrow('cut short');
  });
});

describe('readWaveform', () => {
  it('reads the deck, generation and bins after the header', () => {
    const frame = new Uint8Array(24);
    const view = new DataView(frame.buffer);
    view.setUint8(0, WAVEFORM);
    view.setUint8(1, 1);
    view.setUint32(4, 7, true);
    view.setUint32(8, 300, true);
    view.setUint32(12, 2, true);
    frame.set([10, 5, 4, 3, 255, 90, 60, 20], 16);

    const waveform = readWaveform(frame.buffer);

    expect(frameKind(frame.buffer)).toBe(WAVEFORM);
    expect(waveform.deck).toBe(1);
    expect(waveform.generation).toBe(7);
    expect(waveform.binsPerSecond).toBe(300);
    expect([...waveform.bins]).toEqual([10, 5, 4, 3, 255, 90, 60, 20]);
  });
});

describe('readOverviews', () => {
  it('reads each track in the order asked for, with null where a track has none', () => {
    const columns = 2;
    const entry = 1 + 4 * columns;
    const body = new Uint8Array(12 + 2 * entry);
    const view = new DataView(body.buffer);
    view.setUint8(0, OVERVIEWS);
    view.setUint32(4, columns, true);
    view.setUint32(8, 2, true);
    body.set([1, 200, 90, 40, 10, 7, 6, 5, 4], 12 + entry);

    const overviews = readOverviews(body.buffer);

    expect(overviews[0]).toBeNull();
    expect([...overviews[1]!]).toEqual([200, 90, 40, 10, 7, 6, 5, 4]);
  });

  it('refuses a body that is cut short or is not overviews', () => {
    const body = new Uint8Array(12);
    const view = new DataView(body.buffer);
    view.setUint8(0, OVERVIEWS);
    view.setUint32(4, 140, true);
    view.setUint32(8, 1, true);

    expect(() => readOverviews(body.buffer)).toThrow('cut short');
    expect(() => readOverviews(new ArrayBuffer(12))).toThrow('wrong header');
  });
});

describe('countSince', () => {
  it('counts across the wrap at 2^32', () => {
    expect(countSince(5, 2)).toBe(3);
    expect(countSince(1, 2 ** 32 - 2)).toBe(3);
  });
});
