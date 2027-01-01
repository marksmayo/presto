// For `presto mcp` only, after the tracker: what the page logs, its uncaught errors and what it
// could not load, the last 200 as text.
if (!window.__prestoLog) {
const log = window.__prestoLog = [], keep = (kind, text) => { log.push(kind + ': ' + text.slice(0, 2000)); if (log.length > 200) log.shift(); };
const show = (a) => { try { return a && typeof a === 'object' && !(a instanceof Error) ? JSON.stringify(a) : String(a); } catch (e) { return typeof a; } };
for (const k of ['log', 'info', 'warn', 'error']) { const f = console[k]; console[k] = function (...a) { keep(k, a.map(show).join(' ')); return f.apply(this, a); }; }
addEventListener('error', (e) => { const t = e.target; if (e.message) keep('uncaught', `${e.message} (${e.filename}:${e.lineno})`); else if (t && t !== window) keep('could not load', t.src || t.href || t.tagName); }, true);
addEventListener('unhandledrejection', (e) => keep('unhandled rejection', show(e.reason)));
performance.setResourceTimingBufferSize(1000);
}
