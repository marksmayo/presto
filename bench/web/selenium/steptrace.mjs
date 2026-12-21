// SELENIUM_STEP_TIMES: each Selenium step's own wall time (a monotonic clock, in ms), the session
// start and each navigation included, one line a step on stderr, to set beside presto's
// PRESTO_TIMINGS lines (the web-outputs artifacts). A diagnostic only, its times not for the
// tables. Unset, a step is its function itself: nothing is read, written or wrapped.
const label = (a) => (typeof a === 'object' && a !== null && a.toString === Object.prototype.toString ? JSON.stringify(a) : String(a));

export function stepTracer(env = process.env, { now = () => performance.now(), write = (line) => console.error(line) } = {}) {
  const enabled = env.SELENIUM_STEP_TIMES !== undefined;
  let depth = 0;
  const line = (name, status, ms) => write(`selenium-step: ${'  '.repeat(depth)}${name}... ${status} ${Math.round(ms)} ms`);
  const step = (name, fn) => {
    if (!enabled) return fn();
    return (async () => {
      const start = now();
      depth++;
      try {
        const out = await fn();
        depth--;
        line(name, 'COMPLETED', now() - start);
        return out;
      } catch (e) {
        depth--;
        line(name, 'FAILED', now() - start);
        throw e;
      }
    })();
  };
  // A step helper `fn(driver, ...args)`, named by `name` and its arguments after the driver.
  const wrap = (name, fn) => {
    if (!enabled) return fn;
    return (driver, ...args) => step([name, ...args.filter((a) => a !== undefined).map(label)].join(' '), () => fn(driver, ...args));
  };
  const wrapAll = (fns) => (enabled ? Object.fromEntries(Object.entries(fns).map(([k, f]) => [k, wrap(k, f)])) : fns);
  const note = (name, ms) => {
    if (enabled) line(name, 'COMPLETED', ms);
  };
  return { enabled, step, wrap, wrapAll, note };
}

export const trace = stepTracer();
