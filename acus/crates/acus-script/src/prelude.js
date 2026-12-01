const __prints = [];
const __tag = (items, kind, text) => {
  Object.defineProperty(items, 'kind', { value: kind, enumerable: false, writable: true });
  if (typeof text === 'string') {
    Object.defineProperty(items, 'text', { value: text, enumerable: false, writable: true });
  }
  return items;
};
const __lift = (v) =>
  v !== null && typeof v === 'object' && !Array.isArray(v) && typeof v.kind === 'string' && Array.isArray(v.items)
    ? __tag(v.items, v.kind, v.text)
    : v;
const __ser = (v) =>
  Array.isArray(v) && v.kind
    ? { kind: v.kind, items: [...v], ...(typeof v.text === 'string' ? { text: v.text } : {}) }
    : v;
const __method = (name, fn) =>
  Object.defineProperty(Array.prototype, name, { value: fn, enumerable: false, writable: true });
const __keep = (arr, items) => (arr.kind ? __tag(items, arr.kind) : items);
__method('head', function (n) { return __keep(this, this.slice(0, n)); });
__method('tail', function (n) { return __keep(this, n > 0 ? this.slice(-n) : []); });
__method('grep', function (re) {
  const rx = re instanceof RegExp ? re : new RegExp(re);
  const text = (x) => (typeof x === 'string' ? x : x && typeof x.text === 'string' ? x.text : '');
  return __keep(this, this.filter((x) => { rx.lastIndex = 0; return rx.test(text(x)); }));
});
__method('paths', function () {
  return [...new Set(this.map((x) => x && x.path).filter((p) => typeof p === 'string'))];
});
const print = (...values) => { __prints.push(...values); };
const parse = {
  toml: (text) => parse_toml(text),
  yaml: (text) => parse_yaml(text),
  csv: (text, o) => parse_csv(text, o),
};
const __waiting = new Map();
let __next = 0;
// The internal command host the `$` tag uses. It is not a global, so a plain `run(...)` stays an
// unknown function.
let __run;
const __install = (names) => {
  for (const name of names) {
    const call = (...args) => {
      const site = new Error().stack;
      return new Promise((resolve, reject) => {
        const id = ++__next;
        __waiting.set(id, { resolve, reject, site, call: name, args });
        __host(id, name, JSON.stringify(args));
      });
    };
    if (name === 'run') __run = call;
    else globalThis[name] = call;
  }
};
// Quotes one value as one shell word: single quotes around it, and each `'` written `'\''`.
// A value can never become shell syntax.
const __quote = (value) => {
  const type = typeof value;
  if (type !== 'string' && type !== 'number' && type !== 'boolean') {
    throw new TypeError(
      '$ interpolates strings, numbers and booleans, not ' + (value === null ? 'null' : type),
    );
  }
  return "'" + String(value).replace(/'/g, "'\\''") + "'";
};
const __failed = (result, site) => {
  const error = new Error('command failed with exit code ' + result.code);
  error.code = result.code;
  error.exitCode = result.code;
  error.text = result.text;
  error.stderr = result.text;
  error.result = result;
  error.hint = 'add .nothrow() to get the result and check .code, or inspect the command';
  if (site) error.stack = site;
  return error;
};
// A `$` handle: a thenable that rejects on a nonzero exit unless `.nothrow()` was called, with
// `.text()` for the command's text.
const __command = (promise, strict, site) => {
  const call = {
    nothrow() {
      strict = false;
      return call;
    },
    text() {
      return call.then((result) => result.text);
    },
    then(onFulfilled, onRejected) {
      const settled = promise.then((result) => {
        // Not enumerable, so a printed result keeps its fields.
        Object.defineProperty(result, 'exitCode', { value: result.code });
        if (strict && !result.ok) throw __failed(result, site);
        return result;
      });
      return settled.then(onFulfilled, onRejected);
    },
    catch(onRejected) {
      return call.then(undefined, onRejected);
    },
    finally(onFinally) {
      return call.then(
        (result) => { onFinally(); return result; },
        (error) => { onFinally(); throw error; },
      );
    },
  };
  return call;
};
// The shell tag: joins `parts` and the quoted `values`, then runs the command through `__run`.
globalThis.$ = (parts, ...values) => {
  const site = new Error().stack;
  if (typeof parts === 'string') {
    throw new TypeError('$ is a template tag: write $`cargo test`');
  }
  // `acus run` uses `cmd /S /C` on Windows, where single quotes are literal, so a value cannot
  // be quoted there; refuse instead of letting it inject shell syntax.
  if (values.length > 0 && typeof __windows !== 'undefined' && __windows) {
    const error = new TypeError(
      '$ interpolation is not supported on Windows: single quotes do not quote under `cmd /S /C`',
    );
    error.hint =
      'pass the value inside the template text, ' +
      'or run the command as its own tool call';
    error.stack = site;
    throw error;
  }
  let command = parts[0];
  for (let i = 0; i < values.length; i++) command += __quote(values[i]) + parts[i + 1];
  return __command(__run(command), true, site);
};
globalThis.__settle = (id, ok, text) => {
  const { resolve, reject, site, call, args } = __waiting.get(id);
  __waiting.delete(id);
  if (ok) {
    resolve(__lift(JSON.parse(text)));
    return;
  }
  const { message, hint } = JSON.parse(text);
  const error = new Error(message);
  error.stack = site;
  error.call = call;
  error.args = args;
  if (hint !== null) error.hint = hint;
  reject(error);
};
const __failure = (e) => ({
  ok: false,
  error: e?.message ?? String(e),
  hint: e?.hint ?? null,
  call: e?.call ?? null,
});
// Resolves to every result in order; a rejected entry becomes a failure object instead.
const all = (promises) => Promise.all(Array.from(promises, (p) => Promise.resolve(p).catch(__failure)));
// Calls `fn` up to `times` times in all, waiting `delayMs` between attempts.
const retry = async (fn, { times = 3, delayMs = 200 } = {}) => {
  for (let attempt = 1; ; attempt++) {
    try {
      return await fn();
    } catch (error) {
      if (attempt >= times) throw error;
      await sleep(delayMs);
    }
  }
};
const __finish = (r) =>
  JSON.stringify({ prints: __prints.map(__ser), defined: r !== undefined, result: r === undefined ? null : __ser(r) });
