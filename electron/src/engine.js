// Noctorium Electron is a front-end. Noctorium -- the desktop app, which is the engine: every service, sign-in, the
// queue, the player -- opens it from Settings › Front end, and hands it the address of the player's page it serves on
// this computer, with its key, in NOCTORIUM_ADDRESS. Kept apart from Electron so the tests can run it with plain Node.

/** What the window says when it was not opened by Noctorium. */
const NOT_FROM_NOCTORIUM = 'Open this front end from Noctorium: Settings › Front end.';

/** Where Noctorium's page is: NOCTORIUM_ADDRESS, and only one on this computer, since that is the only one it hands out. */
function engineAddress(env = process.env) {
  const address = (env.NOCTORIUM_ADDRESS || '').trim();
  let url;
  try { url = new URL(address); } catch { throw new Error(NOT_FROM_NOCTORIUM); }
  if (url.protocol !== 'http:' || !['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)) throw new Error(NOT_FROM_NOCTORIUM);
  return address;
}

module.exports = { NOT_FROM_NOCTORIUM, engineAddress };