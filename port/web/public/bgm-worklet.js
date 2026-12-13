class IzmirBgmProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.capacity = 16384;
    this.left = new Float32Array(this.capacity);
    this.right = new Float32Array(this.capacity);
    this.readPos = 0;
    this.writePos = 0;
    this.count = 0;
    this.quanta = 0;

    this.port.onmessage = (ev) => {
      const msg = ev.data;
      if (!msg) return;
      if (msg.type === "clear") {
        this.readPos = 0;
        this.writePos = 0;
        this.count = 0;
      } else if (msg.type === "chunk" && msg.samples) {
        const samples = msg.samples;
        const frames = samples.length >> 1;
        for (let i = 0; i < frames; i++) {
          if (this.count >= this.capacity) {
            this.readPos = (this.readPos + 1) % this.capacity;
            this.count--;
          }
          this.left[this.writePos] = samples[i * 2];
          this.right[this.writePos] = samples[i * 2 + 1];
          this.writePos = (this.writePos + 1) % this.capacity;
          this.count++;
        }
      }
    };
  }

  process(_inputs, outputs) {
    const out = outputs[0];
    if (!out || out.length < 2) return true;
    const outL = out[0];
    const outR = out[1];
    const n = outL.length;

    for (let i = 0; i < n; i++) {
      if (this.count > 0) {
        outL[i] = this.left[this.readPos];
        outR[i] = this.right[this.readPos];
        this.readPos = (this.readPos + 1) % this.capacity;
        this.count--;
      } else {
        outL[i] = 0;
        outR[i] = 0;
      }
    }

    this.quanta++;
    if (this.quanta >= 8) {
      this.quanta = 0;
      this.port.postMessage({ type: "level", buffered: this.count });
    }
    return true;
  }
}

registerProcessor("izmir-bgm-processor", IzmirBgmProcessor);
