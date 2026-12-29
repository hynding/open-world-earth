/**
 * The helpers of a page: copies of the program in web workers, each with a
 * memory of its own, that run errands. An errand is a name and bytes, and what
 * comes of it is bytes.
 *
 * This file is on both sides. A page loads it with the rest of the program and
 * starts workers from it; in a worker it loads the program and does what the
 * page sends.
 */

/** How many errands a helper has at a time: one it does, and one to go on with. */
const EACH = 2;

const isHelper = typeof WorkerGlobalScope !== "undefined" && globalThis instanceof WorkerGlobalScope;

if (isHelper) {
  let program;
  globalThis.onmessage = async ({ data }) => {
    if (data.module) {
      program = import(data.main).then(async (loaded) => {
        await loaded.default({ module_or_path: data.module });
        return loaded;
      });
      // Whether it could be loaded is found out by the first errand.
      program.catch(() => {});
      return;
    }
    let output;
    try {
      output = (await program).run_errand(data.name, data.input);
    } catch (problem) {
      console.warn(`a helper could not do the errand ${data.name}: ${problem}`);
    }
    globalThis.postMessage({ id: data.id, output }, output ? [output.buffer] : []);
  };
}

/** Each with its worker and the numbers of the errands it has. */
const helpers = [];
/** The errands no helper has yet. */
const waiting = [];
/** What has come back, until it is taken. */
const finished = [];

function hand_out() {
  for (let round = 1; round <= EACH; round++) {
    for (const helper of helpers) {
      if (waiting.length === 0) return;
      if (helper.has.size >= round) continue;
      let next = 0;
      for (let at = 1; at < waiting.length; at++) {
        if (waiting[at].priority > waiting[next].priority) next = at;
      }
      const [{ id, name, input }] = waiting.splice(next, 1);
      helper.has.add(id);
      helper.worker.postMessage({ id, name, input }, [input.buffer]);
    }
  }
}

/** Lets a helper go that does not work, and gives back what nobody will do. */
function lose(helper) {
  const at = helpers.indexOf(helper);
  if (at < 0) return;
  helpers.splice(at, 1);
  helper.worker.terminate();
  for (const id of helper.has) finished.push({ id });
  if (helpers.length === 0) {
    for (const { id } of waiting.splice(0)) finished.push({ id });
  }
}

/**
 * Starts `count` helpers that run the compiled program `module`, whose script
 * is at `main` as seen from the page.
 */
export function start_helpers(module, main, count) {
  for (let number = 0; number < count; number++) {
    let worker;
    try {
      worker = new Worker(import.meta.url, { type: "module" });
      worker.postMessage({ module, main: new URL(main, document.baseURI).href });
    } catch {
      worker?.terminate();
      return;
    }
    const helper = { worker, has: new Set() };
    worker.onmessage = ({ data }) => {
      helper.has.delete(data.id);
      finished.push(data);
      // One that failed once may be in no state to go on.
      if (!data.output) lose(helper);
      hand_out();
    };
    worker.onerror = () => {
      lose(helper);
      hand_out();
    };
    helpers.push(helper);
  }
}

/** How many helpers there are. */
export function helper_count() {
  return helpers.length;
}

/** Sends an errand off. The larger the priority, the sooner it is done. */
export function send_errand(id, priority, name, input) {
  waiting.push({ id, priority, name, input });
  hand_out();
}

/** The next errand that has come back, if any: its number, and what came of it. */
export function take_errand() {
  return finished.shift();
}
