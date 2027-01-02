// The player's microphone, through the browser. It asks the player first,
// and takes the sound of the page itself out of what is heard.

// Runs in the browser's sound thread: gathers what is heard and passes it on
// about fifty times a second.
const GATHERER = `
registerProcessor("gatherer", class extends AudioWorkletProcessor {
  constructor() {
    super();
    this.held = new Float32Array(Math.round(sampleRate / 50));
    this.count = 0;
  }
  process([input]) {
    const channels = input.length;
    for (let at = 0; at < (channels ? input[0].length : 0); at++) {
      let sum = 0;
      for (const channel of input) sum += channel[at];
      this.held[this.count++] = sum / channels;
      if (this.count === this.held.length) {
        this.port.postMessage(this.held);
        this.count = 0;
      }
    }
    return true;
  }
});`;

/** What tells of a press that a browser takes as leave to run the sound of a page. */
const PRESSES = ["keydown", "pointerdown", "pointerup", "touchend", "click"];

/**
 * Has `context` run, which a browser may refuse until the player presses something. Firefox
 * and Safari do not make up for that by themselves, so each press asks again.
 */
async function wake(context) {
  const ask = () => context.resume().catch(() => {});
  for (const press of PRESSES) addEventListener(press, ask, { capture: true, passive: true });
  try {
    ask();
    while (context.state !== "running" && context.state !== "closed") {
      await new Promise((resolve) =>
        context.addEventListener("statechange", resolve, { once: true }),
      );
    }
  } finally {
    for (const press of PRESSES) removeEventListener(press, ask, { capture: true });
  }
}

/** Asks for the player's microphone, as clear of other sound as the browser can make it. */
async function askForSound() {
  const clear = { echoCancellation: true, noiseSuppression: true, autoGainControl: true };
  try {
    return await navigator.mediaDevices.getUserMedia({ audio: clear });
  } catch (error) {
    // Some take a wish they cannot fulfil for a condition.
    if (error?.name !== "OverconstrainedError") throw error;
    return navigator.mediaDevices.getUserMedia({ audio: true });
  }
}

/** What went wrong, in words a player can use. */
function reason(error) {
  if (error?.name === "NotAllowedError") return "the browser was not allowed to use it";
  if (["NotFoundError", "OverconstrainedError"].includes(error?.name)) return "there is no microphone";
  return String(error?.message ?? error);
}

/**
 * Listens to the microphone until it is closed. It calls `opened(rate)` once
 * it hears, with the samples a second; `heard(samples)` with each piece of
 * sound; and `failed(why)` if it cannot listen or stops being able to.
 */
export class Microphone {
  #stream;
  #context;
  #closed = false;

  constructor(opened, heard, failed) {
    this.#listen(opened, heard, failed).catch((error) => {
      if (this.#closed) return;
      this.close();
      failed(reason(error));
    });
  }

  async #listen(opened, heard, failed) {
    // Browsers give pages a microphone only over an encrypted address or
    // from the same computer.
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error("the page must be opened at an https address");
    }
    const stream = await askForSound();
    this.#stream = stream;
    if (this.#closed) return this.close();
    const context = new AudioContext();
    this.#context = context;
    const code = URL.createObjectURL(new Blob([GATHERER], { type: "text/javascript" }));
    try {
      await context.audioWorklet.addModule(code);
    } finally {
      URL.revokeObjectURL(code);
    }
    await wake(context);
    if (this.#closed) return;
    const gatherer = new AudioWorkletNode(context, "gatherer", { numberOfOutputs: 0 });
    gatherer.port.onmessage = ({ data }) => {
      if (!this.#closed) heard(data);
    };
    context.createMediaStreamSource(stream).connect(gatherer);
    for (const track of stream.getAudioTracks()) {
      track.onended = () => {
        if (this.#closed) return;
        this.close();
        failed("it was taken away");
      };
    }
    opened(context.sampleRate);
  }

  /** Stops listening and gives the microphone back. Nothing more is called. */
  close() {
    this.#closed = true;
    for (const track of this.#stream?.getTracks() ?? []) track.stop();
    this.#stream = undefined;
    this.#context?.close();
    this.#context = undefined;
  }
}
