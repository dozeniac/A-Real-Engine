// The sound that pages calculate themselves: `AudioContext` and all its nodes,
// as browsers have them. Browsers use their own. Elsewhere the engine does it,
// in `real_audio/src/graph`, whose node.rs and mod.rs have the same numbers.

const SAMPLES = 17, ROWS = 18;
const KINDS = {
  gain: 0, listener: 1, oscillator: 2, player: 3, constant: 4, filter: 5, pan: 6, place: 7, shaper: 8, echo: 9,
  compressor: 10, delay: 11, analyser: 12, splitter: 13, merger: 14, shared: 15,
};
const DO = {
  add: 1, connect: 2, disconnect: 3, setParam: 4, change: 5, cancel: 6, set: 7, give: 8, shape: 9, room: 10, start: 11,
  stop: 12, forget: 13,
};
const CHANGES = { set: 0, linear: 1, exponential: 2, target: 3, curve: 4 };
const ROW = 7, NONE = -1;
const MOST = 3.4028234663852886e38;
/** Changes that a value remembers before it puts the old ones away. */
const MANY = 32;
/** More things than any context ever has. */
const MARKS = 2 ** 32;

const tell = (name, ...values) => $engine.sounds(name, ...values);
const mistake = (name, text) => Object.assign(new Error(text), { name });
function finite(...values) {
  for (const value of values) if (!Number.isFinite(Number(value))) throw new TypeError(`${value} is not a number that sound can use`);
}
function notBefore(...times) {
  finite(...times);
  for (const time of times) if (time < 0) throw new RangeError(`${time} is before the start`);
}

export function sounds({ Target, PageEvent }) {
  /** Contexts that are open, by their numbers. */
  const contexts = new Map();
  const happen = (target, type, values) => target.dispatchEvent(new PageEvent(type, { bubbles: false, cancelable: false, ...values }));
  let numbers = 1; // of nodes and samples, after what is heard and who listens

  // What the page cannot reach any more is forgotten by the engine too. The mark that tells what it was is one number,
  // below 0 for samples, so that thousands of nodes do not need an object more each.
  const gone = typeof FinalizationRegistry === "function" ? new FinalizationRegistry((mark) => {
    const which = Math.abs(mark), id = which % MARKS, context = (which - id) / MARKS, open = contexts.get(context);
    if (!open) return;
    if (mark > 0) open.rows.push(DO.forget, id, 0, 0, 0, 0, 0);
    else tell("forget", context, id);
  }) : null;

  /** Hands over what was asked for since the last time. */
  function flush(open) {
    if (!open.rows.length) return;
    const bytes = new Uint8Array(new Float64Array(open.rows).buffer);
    open.rows.length = 0;
    $engine.pour(ROWS, [Uint32Array.of(open.id), bytes]);
  }

  /** Keeps lists of numbers in the engine, and gives their number. */
  function keep(open, channels, rate) {
    const id = ++numbers;
    $engine.pour(SAMPLES, [Float32Array.of(rate), Uint32Array.of(open.id, id), ...channels.map((channel) => Float32Array.from(channel))]);
    return id;
  }

  class AudioBuffer {
    constructor({ numberOfChannels = 1, length, sampleRate }) {
      finite(numberOfChannels, length, sampleRate);
      if (!(length > 0) || !(numberOfChannels > 0)) throw mistake("NotSupportedError", "a buffer needs a length and at least one channel");
      Object.assign(this, { numberOfChannels, length: Math.floor(length), sampleRate });
      this._channels = Array.from({ length: numberOfChannels }, () => new Float32Array(this.length));
      this._kept = new Map(); // by context
    }
    get duration() { return this.length / this.sampleRate; }
    getChannelData(channel) {
      if (!this._channels[channel]) throw mistake("IndexSizeError", `there is no channel ${channel}`);
      // The page can change it from now on.
      this._isChanged = true;
      return this._channels[channel];
    }
    copyFromChannel(to, channel, from = 0) { to.set(this._channels[channel].subarray(from, from + to.length)); }
    copyToChannel(source, channel, at = 0) {
      this._isChanged = true;
      this._channels[channel].set(source.subarray(0, Math.max(0, this.length - at)), at);
    }
    _in(open) {
      if (this._isChanged) this._kept.clear();
      this._isChanged = false;
      let id = this._kept.get(open.id);
      if (!id) {
        id = keep(open, this._channels, this.sampleRate);
        this._kept.set(open.id, id);
        gone?.register(this, -(open.id * MARKS + id));
      }
      return id;
    }
  }
  const bufferOf = (rate, channels) => {
    const buffer = new AudioBuffer({ numberOfChannels: channels.length, length: channels[0].length, sampleRate: rate });
    buffer._channels = channels;
    return buffer;
  };

  /** Curves are often the same list for many nodes. */
  const curves = new WeakMap();
  function curveIn(open, list) {
    let known = curves.get(list);
    if (known?.context !== open.id) {
      known = { context: open.id, id: keep(open, [list], 1) };
      curves.set(list, known);
      gone?.register(list, -(open.id * MARKS + known.id));
    }
    return known.id;
  }

  class AudioParam {
    constructor(node, index, value, least = -MOST, most = MOST) {
      Object.assign(this, { defaultValue: value, minValue: least, maxValue: most, automationRate: "a-rate" });
      this._node = node;
      this._index = index;
      this._last = { time: 0, value };
      this._changes = [];
    }
    get value() { return Math.min(this.maxValue, Math.max(this.minValue, this._at(this._node.context.currentTime))); }
    set value(value) {
      finite(value);
      const time = this._changes.length ? this._node.context.currentTime : 0;
      if (this._changes.length) this._note({ kind: "set", value, time });
      else this._last = { time, value };
      this._do(DO.setParam, value);
    }
    _do(what, ...values) { this._node._do(what, this._index, ...values); }
    _note(change) {
      const at = this._changes.findIndex((one) => one.time > change.time);
      if (at < 0) this._changes.push(change);
      else this._changes.splice(at, 0, change);
      if (this._changes.length > MANY) this._settle(this._node.context.currentTime);
    }
    /** Forgets what is over. The one that still has a say stays. */
    _settle(now) {
      let past = this._changes.findIndex((one) => one.time > now);
      if (past < 0) past = this._changes.length;
      if (past < 2) return;
      const { time } = this._changes[past - 1];
      this._last = { time, value: this._at(time) };
      this._changes.splice(0, past - (this._changes[past - 1].seconds === undefined ? 0 : 1));
    }
    _at(now) {
      let { time, value } = this._last, hold = null;
      const held = (at) => {
        if (!hold) return value;
        const passed = Math.max(0, at - hold.time);
        if (hold.kind === "target") return hold.seconds > 0 ? hold.value + (hold.from - hold.value) * Math.exp(-passed / hold.seconds) : hold.value;
        const place = Math.min(1, passed / hold.seconds) * (hold.list.length - 1), index = Math.floor(place);
        return hold.list[index] + ((hold.list[index + 1] ?? hold.list[index]) - hold.list[index]) * (place - index);
      };
      for (const one of this._changes) {
        const isRamp = one.kind === "linear" || one.kind === "exponential";
        if (one.time > now) {
          if (!isRamp || (hold?.kind === "curve" && now < time)) return held(now);
          const share = (now - time) / (one.time - time);
          if (one.kind === "linear") return value + (one.value - value) * share;
          return value * one.value > 0 ? value * (one.value / value) ** share : held(now);
        }
        if (one.seconds === undefined) {
          hold = null;
          ({ time, value } = one);
        } else {
          value = held(one.time);
          hold = { ...one, from: value };
          ({ time } = one);
          if (one.kind === "curve") [time, value] = [one.time + one.seconds, one.list[one.list.length - 1]];
        }
      }
      return held(now);
    }
    _change(kind, value, time, seconds) {
      const at = Math.max(time, this._node.context.currentTime);
      this._note({ kind, value, time: at, seconds });
      this._do(DO.change, CHANGES[kind], value, at, seconds ?? 0);
      return this;
    }
    setValueAtTime(value, time) {
      finite(value);
      notBefore(time);
      return this._change("set", value, time);
    }
    linearRampToValueAtTime(value, time) {
      finite(value);
      notBefore(time);
      return this._change("linear", value, time);
    }
    exponentialRampToValueAtTime(value, time) {
      finite(value);
      notBefore(time);
      if (value === 0) throw new RangeError("an exponential ramp cannot go to 0. Go to a very small number and then to 0");
      return this._change("exponential", value, time);
    }
    setTargetAtTime(value, time, seconds) {
      finite(value);
      notBefore(time, seconds);
      return this._change("target", value, time, seconds);
    }
    setValueCurveAtTime(values, time, seconds) {
      notBefore(time, seconds);
      if (values.length < 2 || seconds <= 0) throw mistake("InvalidStateError", "a curve needs two values and some time");
      const at = Math.max(time, this._node.context.currentTime), list = Float32Array.from(values);
      this._note({ kind: "curve", list, time: at, seconds });
      this._do(DO.change, CHANGES.curve, curveIn(this._node.context, list), at, seconds);
      return this;
    }
    cancelScheduledValues(time) {
      notBefore(time);
      this._changes = this._changes.filter((one) => one.time < time);
      this._do(DO.cancel, time, 0);
      return this;
    }
    cancelAndHoldAtTime(time) {
      notBefore(time);
      const at = Math.max(time, this._node.context.currentTime), value = this._at(at);
      const next = this._changes.find((one) => one.time >= at);
      this._changes = this._changes.filter((one) => one.time < at);
      this._note({ kind: next?.kind === "linear" || next?.kind === "exponential" ? next.kind : "set", value, time: at });
      this._do(DO.cancel, at, 1);
      return this;
    }
  }

  class AudioNode extends Target {
    constructor(context, kind, id = ++numbers) {
      super();
      this.context = context;
      Object.assign(this, { numberOfInputs: 1, numberOfOutputs: 1, channelCount: 2, channelCountMode: "max", channelInterpretation: "speakers" });
      this._id = id;
      if (id <= 1) return;
      this._add(kind);
      gone?.register(this, context.id * MARKS + id);
    }
    _add(kind) { if (kind !== null) this._do(DO.add, kind, 0, NONE); }
    _do(what, a = 0, b = 0, c = 0, d = 0, e = 0) { this.context.rows.push(what, this._id, a, b, c, d, e); }
    _param(name, ...values) {
      this._params = (this._params ?? 0) + 1;
      this[name] = new AudioParam(this, this._params - 1, ...values);
    }
    _apply(options, ...names) {
      for (const name of names) {
        if (options?.[name] === undefined) continue;
        if (this[name] instanceof AudioParam) this[name].value = options[name];
        else this[name] = options[name];
      }
    }
    connect(to, output = 0, input = 0) {
      const node = to instanceof AudioParam ? to._node : to;
      if (!(node instanceof AudioNode)) throw new TypeError("a node can only be connected to another node, or to a value of one");
      if (node.context !== this.context) throw mistake("InvalidAccessError", "both nodes have to belong to the same AudioContext");
      this._do(DO.connect, node._id, output, input, to === node ? NONE : to._index);
      return to === node ? to : undefined;
    }
    disconnect(to) {
      if (to instanceof AudioParam) this._do(DO.disconnect, to._node._id, to._index);
      else this._do(DO.disconnect, to instanceof AudioNode ? to._id : NONE, NONE);
    }
  }

  class GainNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.gain);
      this._param("gain", 1);
      this._apply(options, "gain");
    }
  }

  class AudioScheduledSourceNode extends AudioNode {
    constructor(...values) {
      super(...values);
      this.onended = null;
      this.numberOfInputs = 0;
    }
    start(when = 0, offset = 0, duration) {
      notBefore(when, offset, duration ?? 0);
      if (this._hasStarted) throw mistake("InvalidStateError", "a source can only be started once. Make a new one for each sound");
      this._hasStarted = true;
      // Whoever waits for the end of it hears of it, also if nobody else knows it any more.
      this.context._playing.set(this._id, this);
      this._do(DO.start, when, offset, duration ?? NONE);
      // Not with the next frame: a sound that was asked for now begins now.
      flush(this.context);
    }
    stop(when = 0) {
      notBefore(when);
      if (!this._hasStarted) throw mistake("InvalidStateError", "this source was not started yet");
      this._do(DO.stop, when);
    }
  }

  class PeriodicWave {
    constructor(context, { real, imag, disableNormalization = false } = {}) {
      const length = (real ?? imag).length;
      this._lists = [real ?? new Float32Array(length), imag ?? new Float32Array(length)];
      this._isEven = !disableNormalization;
    }
  }
  const SHAPES = ["sine", "square", "sawtooth", "triangle"];
  class OscillatorNode extends AudioScheduledSourceNode {
    constructor(context, options) {
      super(context, KINDS.oscillator);
      this._type = "sine";
      this._param("frequency", 440, -context.sampleRate / 2, context.sampleRate / 2);
      this._param("detune", 0);
      this._apply(options, "type", "frequency", "detune");
      if (options?.periodicWave) this.setPeriodicWave(options.periodicWave);
    }
    get type() { return this._type; }
    set type(type) {
      if (!SHAPES.includes(type)) return;
      this._type = type;
      this._do(DO.shape, SHAPES.indexOf(type), NONE);
    }
    setPeriodicWave(wave) {
      this._type = "custom";
      wave._id ??= keep(this.context, wave._lists, 1);
      this._do(DO.shape, 0, wave._id, wave._isEven ? 1 : 0);
    }
  }

  class AudioBufferSourceNode extends AudioScheduledSourceNode {
    constructor(context, options) {
      super(context, KINDS.player);
      Object.assign(this, { _buffer: null, _loop: false, _from: 0, _to: 0 });
      this._param("playbackRate", 1);
      this._param("detune", 0);
      this._apply(options, "buffer", "loop", "loopStart", "loopEnd", "playbackRate", "detune");
    }
    get buffer() { return this._buffer; }
    set buffer(buffer) {
      if (buffer && !(buffer instanceof AudioBuffer)) throw new TypeError("this is not an AudioBuffer");
      this._buffer = buffer;
      this._do(DO.give, buffer ? buffer._in(this.context) : NONE);
    }
    start(when = 0, offset = 0, duration) {
      // What the page wrote into it since then.
      if (this._buffer?._isChanged) this.buffer = this._buffer;
      super.start(when, offset, duration);
    }
    get loop() { return this._loop; }
    set loop(on) { this._do(DO.set, 0, (this._loop = Boolean(on)) ? 1 : 0); }
    get loopStart() { return this._from; }
    set loopStart(time) { this._do(DO.set, 1, (this._from = time)); }
    get loopEnd() { return this._to; }
    set loopEnd(time) { this._do(DO.set, 2, (this._to = time)); }
  }

  class ConstantSourceNode extends AudioScheduledSourceNode {
    constructor(context, options) {
      super(context, KINDS.constant);
      this._param("offset", 1);
      this._apply(options, "offset");
    }
  }

  const FILTERS = ["lowpass", "highpass", "bandpass", "lowshelf", "highshelf", "peaking", "notch", "allpass"];
  class BiquadFilterNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.filter);
      this._type = "lowpass";
      this._param("frequency", 350, 0, context.sampleRate / 2);
      this._param("detune", 0);
      this._param("Q", 1);
      this._param("gain", 0, -MOST, 1541);
      this._apply(options, "type", "frequency", "detune", "Q", "gain");
    }
    get type() { return this._type; }
    set type(type) {
      if (!FILTERS.includes(type)) return;
      this._type = type;
      this._do(DO.set, 0, FILTERS.indexOf(type));
    }
  }

  class IIRFilterNode extends AudioNode {
    constructor(context, { feedforward, feedback }) {
      super(context, null);
      const length = Math.max(feedforward.length, feedback.length);
      const [came, went] = [feedforward, feedback].map((list) => Float32Array.from({ length }, (_, k) => list[k] ?? 0));
      this._do(DO.add, KINDS.shared, 0, keep(context, [came, went], 1));
    }
  }

  class StereoPannerNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.pan);
      this._param("pan", 0, -1, 1);
      this._apply(options, "pan");
    }
  }

  const PLACES = { distanceModel: "inverse", refDistance: 1, maxDistance: 10000, rolloffFactor: 1, coneInnerAngle: 360, coneOuterAngle: 360, coneOuterGain: 0 };
  const DISTANCES = ["linear", "inverse", "exponential"];
  class PannerNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.place);
      this.panningModel = "equalpower";
      this._places = { ...PLACES };
      for (const [name, value] of Object.entries({ positionX: 0, positionY: 0, positionZ: 0, orientationX: 1, orientationY: 0, orientationZ: 0 })) this._param(name, value);
      this._apply(options, "panningModel", ...Object.keys(PLACES), "positionX", "positionY", "positionZ", "orientationX", "orientationY", "orientationZ");
    }
    setPosition(x, y, z) { [this.positionX.value, this.positionY.value, this.positionZ.value] = [x, y, z]; }
    setOrientation(x, y, z) { [this.orientationX.value, this.orientationY.value, this.orientationZ.value] = [x, y, z]; }
  }
  Object.keys(PLACES).forEach((name, index) => Object.defineProperty(PannerNode.prototype, name, {
    get() { return this._places[name]; },
    set(value) {
      if (name === "distanceModel" && !DISTANCES.includes(value)) return;
      this._places[name] = value;
      this._do(DO.set, index, name === "distanceModel" ? DISTANCES.indexOf(value) : value);
    },
  }));

  class AudioListener extends AudioNode {
    constructor(context) {
      super(context, null, 1);
      for (const [name, value] of Object.entries({ positionX: 0, positionY: 0, positionZ: 0, forwardX: 0, forwardY: 0, forwardZ: -1, upX: 0, upY: 1, upZ: 0 })) this._param(name, value);
    }
    setPosition(x, y, z) { [this.positionX.value, this.positionY.value, this.positionZ.value] = [x, y, z]; }
    setOrientation(x, y, z, upX, upY, upZ) {
      [this.forwardX.value, this.forwardY.value, this.forwardZ.value] = [x, y, z];
      [this.upX.value, this.upY.value, this.upZ.value] = [upX, upY, upZ];
    }
  }

  const TIMES = { none: 1, "2x": 2, "4x": 4 };
  class WaveShaperNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.shaper);
      Object.assign(this, { _curve: null, _times: "none" });
      this._apply(options, "curve", "oversample");
    }
    get curve() { return this._curve; }
    set curve(curve) {
      this._curve = curve;
      this._do(DO.give, curve?.length ? curveIn(this.context, curve) : NONE);
    }
    get oversample() { return this._times; }
    set oversample(times) {
      if (!TIMES[times]) return;
      this._times = times;
      this._do(DO.set, 0, TIMES[times]);
    }
  }

  class ConvolverNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.echo);
      this._buffer = null;
      this.normalize = !options?.disableNormalization;
      this._apply(options, "buffer");
    }
    get buffer() { return this._buffer; }
    set buffer(buffer) {
      this._buffer = buffer;
      this._do(DO.room, buffer ? buffer._in(this.context) : NONE, this.normalize ? 1 : 0);
    }
  }

  class DynamicsCompressorNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.compressor);
      this._param("threshold", -24, -100, 0);
      this._param("knee", 30, 0, 40);
      this._param("ratio", 12, 1, 20);
      this._param("attack", 0.003, 0, 1);
      this._param("release", 0.25, 0, 1);
      this._apply(options, "threshold", "knee", "ratio", "attack", "release");
    }
    get reduction() { return tell("reduction", this.context.id, this._id); }
  }

  class DelayNode extends AudioNode {
    constructor(context, options) {
      super(context, null);
      const most = options?.maxDelayTime ?? 1;
      this._do(DO.add, KINDS.delay, most, NONE);
      this._param("delayTime", 0, 0, most);
      this._apply(options, "delayTime");
    }
  }

  const SPLIT = 6;
  class ChannelSplitterNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.splitter);
      this.numberOfOutputs = options?.numberOfOutputs ?? SPLIT;
    }
  }
  class ChannelMergerNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.merger);
      this.numberOfInputs = options?.numberOfInputs ?? SPLIT;
    }
  }

  const byte = (value) => Math.max(0, Math.min(255, Math.floor(value)));
  class AnalyserNode extends AudioNode {
    constructor(context, options) {
      super(context, KINDS.analyser);
      Object.assign(this, { fftSize: 2048, minDecibels: -100, maxDecibels: -30, smoothingTimeConstant: 0.8, _smooth: [], _seen: -1 });
      this._apply(options, "fftSize", "minDecibels", "maxDecibels", "smoothingTimeConstant");
    }
    get frequencyBinCount() { return this.fftSize / 2; }
    _heard(what) {
      flush(this.context);
      return $engine.pull("sounds", `${this.context.id} ${this._id} ${what}`, this.fftSize);
    }
    getFloatTimeDomainData(list) { list.set(this._heard("waves").subarray(0, list.length)); }
    getByteTimeDomainData(list) {
      const waves = this._heard("waves");
      for (let k = 0; k < Math.min(list.length, waves.length); k++) list[k] = byte(128 * (1 + waves[k]));
    }
    _tones() {
      const now = this.context.currentTime;
      if (now === this._seen && this._smooth.length === this.frequencyBinCount) return this._smooth;
      this._seen = now;
      const share = this.smoothingTimeConstant, before = this._smooth;
      this._smooth = this._heard("tones").map((loud, k) => share * (before[k] ?? 0) + (1 - share) * loud);
      return this._smooth;
    }
    getFloatFrequencyData(list) {
      const tones = this._tones();
      for (let k = 0; k < Math.min(list.length, tones.length); k++) list[k] = 20 * Math.log10(tones[k]);
    }
    getByteFrequencyData(list) {
      const tones = this._tones(), { minDecibels: least, maxDecibels: most } = this;
      for (let k = 0; k < Math.min(list.length, tones.length); k++) list[k] = byte((255 / (most - least)) * (20 * Math.log10(tones[k]) - least)) || 0;
    }
  }

  /** What takes longer is done beside the game, and answered in a later frame. */
  const jobs = new Map();
  const job = (id, open, name) => new Promise((done, failed) => jobs.set(id, { done, failed, open, name }));

  class BaseAudioContext extends Target {
    constructor(rate) {
      super();
      this.rows = [];
      this.id = tell("open", rate);
      this.owner = $engine.owner();
      this.sampleRate = tell("rate", this.id);
      this._playing = new Map();
      this.destination = Object.assign(new AudioNode(this, null, 0), { maxChannelCount: 2, numberOfOutputs: 0 });
      this.listener = new AudioListener(this);
      this.onstatechange = null;
      contexts.set(this.id, this);
    }
    get currentTime() { return this._ended ?? tell("time", this.id); }
    _become(state) {
      if (this.state === state) return;
      this.state = state;
      later.push(() => happen(this, "statechange"));
    }
    createBuffer(numberOfChannels, length, sampleRate) { return new AudioBuffer({ numberOfChannels, length, sampleRate }); }
    createPeriodicWave(real, imag, options) { return new PeriodicWave(this, { real, imag, ...options }); }
    createDelay(maxDelayTime = 1) { return new DelayNode(this, { maxDelayTime }); }
    createIIRFilter(feedforward, feedback) { return new IIRFilterNode(this, { feedforward, feedback }); }
    createChannelSplitter(numberOfOutputs) { return new ChannelSplitterNode(this, { numberOfOutputs }); }
    createChannelMerger(numberOfInputs) { return new ChannelMergerNode(this, { numberOfInputs }); }
    decodeAudioData(data, done, failed) {
      const id = tell("decode", this.id, 0, $engine.pour(SAMPLES, [new Uint8Array(data)]));
      const answer = job(id, this, "EncodingError");
      if (done || failed) answer.then(done, failed ?? (() => {}));
      return answer;
    }
  }
  const simple = {
    Gain: GainNode, Oscillator: OscillatorNode, BufferSource: AudioBufferSourceNode, ConstantSource: ConstantSourceNode,
    BiquadFilter: BiquadFilterNode, StereoPanner: StereoPannerNode, Panner: PannerNode, WaveShaper: WaveShaperNode,
    Convolver: ConvolverNode, DynamicsCompressor: DynamicsCompressorNode, Analyser: AnalyserNode,
  };
  for (const [name, Kind] of Object.entries(simple)) BaseAudioContext.prototype[`create${name}`] = function () { return new Kind(this); };

  const later = [];
  const USUAL_RATE = 48000;
  class AudioContext extends BaseAudioContext {
    state = "running";
    baseLatency = 0.01;
    outputLatency = 0;
    constructor({ sampleRate = USUAL_RATE } = {}) {
      super(sampleRate);
      tell("play", this.id);
    }
    _turn(state) {
      if (this.state === "closed") return Promise.reject(mistake("InvalidStateError", "this AudioContext was closed"));
      flush(this);
      if (state === "closed") {
        this._ended = this.currentTime;
        contexts.delete(this.id);
        tell("close", this.id);
      } else tell("pause", this.id, state === "suspended");
      this._become(state);
      return Promise.resolve();
    }
    resume() { return this._turn("running"); }
    suspend() { return this._turn("suspended"); }
    close() { return this._turn("closed"); }
    getOutputTimestamp() { return { contextTime: this.currentTime, performanceTime: 0 }; }
    /** The sound of elements is not known here, so nothing comes out of it. */
    createMediaElementSource(mediaElement) {
      console.warn("the sound of an audio or video element cannot go through an AudioContext here. Use decodeAudioData");
      return Object.assign(new GainNode(this), { mediaElement });
    }
    createMediaStreamDestination() { return Object.assign(new GainNode(this), { stream: { getTracks: () => [], getAudioTracks: () => [] } }); }
  }
  class OfflineAudioContext extends BaseAudioContext {
    state = "suspended";
    constructor(channels, length, rate) {
      const all = typeof channels === "object" ? channels : { numberOfChannels: channels, length, sampleRate: rate };
      super(all.sampleRate);
      Object.assign(this, { length: all.length, _channels: all.numberOfChannels ?? 1, oncomplete: null });
    }
    startRendering() {
      flush(this);
      const answer = job(tell("render", this.id, this._channels, this.length), this, "NotSupportedError");
      return answer.then((renderedBuffer) => {
        this._ended = this.length / this.sampleRate;
        contexts.delete(this.id);
        tell("close", this.id);
        this._become("closed");
        happen(this, "complete", { renderedBuffer });
        return renderedBuffer;
      });
    }
    resume() { return Promise.resolve(); }
  }

  const own = {
    AudioContext, OfflineAudioContext, BaseAudioContext, AudioBuffer, AudioParam, AudioNode, AudioListener, AudioScheduledSourceNode,
    PeriodicWave, GainNode, OscillatorNode, AudioBufferSourceNode, ConstantSourceNode, BiquadFilterNode, IIRFilterNode, StereoPannerNode,
    PannerNode, WaveShaperNode, ConvolverNode, DynamicsCompressorNode, DelayNode, ChannelSplitterNode, ChannelMergerNode, AnalyserNode,
  };
  const browsers = globalThis.AudioContext ?? globalThis.webkitAudioContext;
  if (typeof browsers === "function") return ofBrowsers(browsers);

  return {
    names: own,
    /** Once per frame. */
    frame() {
      for (const open of [...contexts.values()]) {
        flush(open);
        if (!open._playing.size) continue;
        for (const id of tell("ended", open.id)) {
          const node = open._playing.get(id);
          open._playing.delete(id);
          if (node) $engine.run(open.owner, null, happen, node, "ended");
        }
      }
      if (jobs.size) for (const { id, rate, channels, why } of tell("done")) {
        const { done, failed, name } = jobs.get(id) ?? {};
        jobs.delete(id);
        if (why) failed?.(mistake(name, why));
        else done?.(bufferOf(rate, [...Array(channels).keys()].map((channel) => $engine.pull("sounds", `job ${id}`, channel))));
      }
      for (const run of later.splice(0)) run();
    },
    /** What was asked for in this frame begins. */
    flush() { contexts.forEach(flush); },
    drop(owner) {
      for (const [id, open] of contexts) {
        if (open.owner !== owner) continue;
        contexts.delete(id);
        tell("close", id);
      }
    },
  };

  /** Theirs is used as it is. It only ends with the game, and follows the volume that the page around the game sets. */
  function ofBrowsers(Theirs) {
    const volumeOf = () => Number(globalThis.document?.documentElement?.dataset.sounds ?? 1);
    const names = {};
    for (const name of [...Object.keys(own), "webkitAudioContext"]) if (globalThis[name]) names[name] = globalThis[name];
    names.AudioContext = class AudioContext extends Theirs {
      constructor(...values) {
        super(...values);
        this._owner = $engine.owner();
        this._out = this.createGain();
        this._out.connect(super.destination);
        this._out.maxChannelCount = super.destination.maxChannelCount;
        contexts.set(this, this);
      }
      get destination() { return this._out ?? super.destination; }
      suspend() {
        this._rests = true;
        return super.suspend();
      }
      resume() {
        this._rests = false;
        return super.resume();
      }
      close() {
        contexts.delete(this);
        return super.close();
      }
    };
    // Browsers only allow sound while they tell of a click, a touch or a key, which the game hears a little later.
    const wake = () => contexts.forEach((open) => { if (!open._rests && open.state !== "running") open.resume().catch(() => {}); });
    for (const type of ["pointerup", "touchend", "keydown", "mousedown"]) globalThis.addEventListener(type, wake, { capture: true, passive: true });
    return {
      names,
      frame() {
        if (!contexts.size) return;
        const volume = volumeOf();
        contexts.forEach((open) => { if (open._out.gain.value !== volume) open._out.gain.value = volume; });
      },
      flush() {},
      drop(owner) { contexts.forEach((open) => { if (open._owner === owner) open.close().catch(() => {}); }); },
    };
  }
}
