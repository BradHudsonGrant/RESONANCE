import { BIN_BYTES, type WaveformFrame } from '../mix/frames';
import { LANE_FRAGMENT, LANE_ROW, LANE_UNIFORMS, LANE_VERTEX, type Rgb } from '../mix/renderer';

type Locations = Record<(typeof LANE_UNIFORMS)[number], WebGLUniformLocation | null>;

export interface GridPalette {
  background: Rgb;
  upcoming: Rgb;
  played: Rgb;
  playhead: Rgb;
  /** Beat ticks. */
  beat: Rgb;
  /** Downbeat ticks and warp marker handles. */
  downbeat: Rgb;
}

/** What the grid lane shows in a frame. Times are in seconds of the track's file. */
export interface GridView {
  /** The time under the playhead, which sits in the middle of the lane. */
  centreSeconds: number;
  secondsInView: number;
  beats: readonly number[];
  firstDownbeat: number;
  warpMarkers: readonly number[];
}

/** Share of the lane's height a beat tick covers at the top and again at the bottom. */
const BEAT_TICK = 0.22;
/** A warp marker's handle, in CSS pixels. */
export const MARKER_HANDLE = 8;

/**
 * Draws one track's waveform zoomed in, with its beat grid over it: short ticks on beats, full
 * height lines on downbeats and a handle on each warp marker. It uses the deck lane's shader, so
 * the waveform reads the same here as in Mix, and draws the grid as scissored fills, which are
 * whole device pixels wide and need no geometry.
 */
export class GridRenderer {
  readonly #gl: WebGL2RenderingContext;
  readonly #at: Locations;
  readonly #texture: WebGLTexture;
  #binCount = 0;
  #binsPerSecond = 1;
  #width = 1;
  #height = 1;
  #dpr = 1;
  palette: GridPalette = {
    background: [0, 0, 0],
    upcoming: [0.7, 0.7, 0.7],
    played: [1, 1, 1],
    playhead: [1, 0, 0],
    beat: [0.5, 0.5, 0.5],
    downbeat: [1, 1, 1],
  };

  /** Null when the browser has no WebGL2. */
  static on(canvas: HTMLCanvasElement): GridRenderer | null {
    const gl = canvas.getContext('webgl2', {
      antialias: false,
      alpha: false,
      depth: false,
      stencil: false,
    });
    return gl ? new GridRenderer(gl) : null;
  }

  private constructor(gl: WebGL2RenderingContext) {
    this.#gl = gl;
    const program = gl.createProgram();
    for (const [type, source] of [
      [gl.VERTEX_SHADER, LANE_VERTEX],
      [gl.FRAGMENT_SHADER, LANE_FRAGMENT],
    ] as const) {
      const shader = gl.createShader(type);
      if (!shader) throw new Error('The grid editor could not make a shader.');
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
        throw new Error(gl.getShaderInfoLog(shader) ?? 'A grid editor shader did not compile.');
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS))
      throw new Error(gl.getProgramInfoLog(program) ?? 'The grid editor shaders did not link.');
    gl.useProgram(program);
    this.#at = Object.fromEntries(
      LANE_UNIFORMS.map((name) => [name, gl.getUniformLocation(program, name)]),
    ) as Locations;
    gl.uniform1i(this.#at.uBins, 0);
    gl.bindVertexArray(gl.createVertexArray());
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    this.#texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.#texture);
    for (const parameter of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
      gl.texParameteri(gl.TEXTURE_2D, parameter, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
  }

  /** Puts the track's waveform on the GPU. Called once per track, never per frame. */
  setWaveform(frame: WaveformFrame | null): void {
    const gl = this.#gl;
    if (!frame) {
      this.#binCount = 0;
      return;
    }
    const count = frame.bins.length / BIN_BYTES;
    const rows = Math.max(1, Math.ceil(count / LANE_ROW));
    const padded = new Uint8Array(LANE_ROW * rows * BIN_BYTES);
    padded.set(frame.bins);
    gl.bindTexture(gl.TEXTURE_2D, this.#texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, LANE_ROW, rows, 0, gl.RGBA, gl.UNSIGNED_BYTE, padded);
    this.#binCount = count;
    this.#binsPerSecond = frame.binsPerSecond;
  }

  resize(width: number, height: number, dpr: number): void {
    const canvas = this.#gl.canvas;
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    this.#width = width;
    this.#height = height;
    this.#dpr = dpr;
  }

  draw(view: GridView): void {
    const gl = this.#gl;
    const at = this.#at;
    const p = this.palette;
    const width = this.#width;
    const height = this.#height;
    const binsPerColumn = (this.#binsPerSecond * view.secondsInView) / width;
    const playheadColumn = Math.floor(width / 2);
    const playheadAt = Math.floor((view.centreSeconds * this.#binsPerSecond) / binsPerColumn);
    gl.disable(gl.SCISSOR_TEST);
    gl.viewport(0, 0, width, height);
    gl.bindTexture(gl.TEXTURE_2D, this.#texture);
    gl.uniform4f(at.uLane, 0, 0, width, height);
    gl.uniform1f(at.uBinCount, this.#binCount);
    gl.uniform1f(at.uFirstColumn, playheadAt - playheadColumn);
    gl.uniform1f(at.uBinsPerColumn, binsPerColumn);
    gl.uniform1f(at.uPlayheadColumn, playheadColumn);
    gl.uniform1f(at.uPlayheadCapHalf, 0);
    gl.uniform1f(at.uPlayheadCapHeight, 0);
    gl.uniform3f(at.uBackground, p.background[0], p.background[1], p.background[2]);
    gl.uniform3f(at.uUpcoming, p.upcoming[0], p.upcoming[1], p.upcoming[2]);
    gl.uniform3f(at.uPlayed, p.played[0], p.played[1], p.played[2]);
    gl.uniform3f(at.uPlayhead, p.playhead[0], p.playhead[1], p.playhead[2]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // The grid goes over the waveform, in the same whole columns, so a tick sits on the column
    // whose bins hold its beat.
    gl.enable(gl.SCISSOR_TEST);
    const firstColumn = playheadAt - playheadColumn;
    const columnOf = (seconds: number) =>
      Math.floor((seconds * this.#binsPerSecond) / binsPerColumn) - firstColumn;
    const line = Math.max(1, Math.round(this.#dpr));
    const tick = Math.round(height * BEAT_TICK);
    const handle = Math.round(MARKER_HANDLE * this.#dpr);
    const halfView = view.secondsInView / 2;
    const from = lowerBound(view.beats, view.centreSeconds - halfView);
    const to = lowerBound(view.beats, view.centreSeconds + halfView);
    for (let index = from; index < to; index++) {
      const column = columnOf(view.beats[index]!);
      if ((index - view.firstDownbeat) % 4 === 0) {
        this.#fill(column, 0, line, height, p.downbeat);
      } else {
        this.#fill(column, height - tick, line, tick, p.beat);
        this.#fill(column, 0, line, tick, p.beat);
      }
    }
    for (const beat of view.warpMarkers) {
      const seconds = view.beats[beat];
      if (seconds === undefined || Math.abs(seconds - view.centreSeconds) > halfView) continue;
      const column = columnOf(seconds);
      this.#fill(column - Math.floor(handle / 2), height - handle, handle, handle, p.downbeat);
    }
  }

  /** The time under a point `x` CSS pixels from the lane's left edge. */
  secondsAt(x: number, view: GridView, cssWidth: number): number {
    return view.centreSeconds + (x / cssWidth - 0.5) * view.secondsInView;
  }

  #fill(left: number, bottom: number, width: number, height: number, colour: Rgb): void {
    const gl = this.#gl;
    gl.scissor(left, bottom, width, height);
    gl.clearColor(colour[0], colour[1], colour[2], 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
  }

  release(): void {
    this.#gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}

/** The index of the first beat at or after `seconds`. */
export function lowerBound(beats: readonly number[], seconds: number): number {
  let low = 0;
  let high = beats.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (beats[middle]! < seconds) low = middle + 1;
    else high = middle;
  }
  return low;
}
