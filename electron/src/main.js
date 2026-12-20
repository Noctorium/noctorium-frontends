// Noctorium Electron: a front-end of Noctorium, opened from its Settings › Front end. It shows the player's page
// Noctorium serves on this computer (see engine.js); Noctorium itself plays, and waits in the tray until this closes.
// Links out go to the browser; a second launch brings the first window forward.

const { app, BrowserWindow, Menu, ipcMain, nativeTheme, shell } = require('electron');
const path = require('node:path');
const { engineAddress } = require('./engine');

let window = null;
let engine = null;
let quitting = false;

if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (!window) return;
    if (window.isMinimized()) window.restore();
    window.focus();
  });
  app.whenReady().then(open);
}

async function open() {
  Menu.setApplicationMenu(null);
  // Dark, as Noctorium's own window is, whatever the system's theme; and where it was left last time.
  nativeTheme.themeSource = 'dark';
  const place = lastPlace();
  window = new BrowserWindow({
    width: 1280,
    height: 820,
    ...place,
    minWidth: 720,
    minHeight: 520,
    title: 'Noctorium',
    backgroundColor: '#000000',
    icon: path.join(__dirname, '..', 'noctorium.png'),
    autoHideMenuBar: true,
    webPreferences: {
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      // The music plays in the page: a window in the background must not be slowed.
      backgroundThrottling: false,
      // Only tells the page it is in an app's window, so it offers the mini player.
      preload: path.join(__dirname, 'preload.js'),
    },
  });
  // The page's title starts with "Mini · " while its mini player is on: the window goes small and on top.
  window.on('page-title-updated', (_event, title) => mini(title.startsWith('Mini · ')));
  window.loadFile(path.join(__dirname, 'loading.html'));

  // Anything that would open a new window -- a service's page, a link in the notes -- opens in the browser.
  window.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:/.test(url)) shell.openExternal(url);
    return { action: 'deny' };
  });
  window.webContents.on('will-navigate', (event, url) => {
    if (!engine || url.startsWith(new URL(engine.address).origin) || url.startsWith('file:')) return;
    event.preventDefault();
    if (/^https?:/.test(url)) shell.openExternal(url);
  });
  window.on('close', () => { if (window && !fullBounds) keepPlace(window.getBounds()); });
  window.on('closed', () => { window = null; });
  // The page's App icon setting: NEW or CLASSIC, sent by preload.js whenever it changes.
  ipcMain.on('icon', (_event, style) => window?.setIcon(path.join(__dirname, '..', style === 'CLASSIC' ? 'noctorium-classic.png' : 'noctorium.png')));

  await run();
}

let fullBounds = null;

const placeFile = () => path.join(app.getPath('userData'), 'window.json');

/** Where and how big the window was when it last closed, if that is still on a screen. */
function lastPlace() {
  try {
    const place = JSON.parse(require('node:fs').readFileSync(placeFile(), 'utf8'));
    const { screen } = require('electron');
    const seen = screen.getAllDisplays().some(({ workArea: a }) => place.x < a.x + a.width && place.x + 100 > a.x && place.y < a.y + a.height && place.y >= a.y - 20);
    return seen && place.width >= 720 && place.height >= 520 ? place : {};
  } catch {
    return {};
  }
}

function keepPlace(bounds) {
  try { require('node:fs').writeFileSync(placeFile(), JSON.stringify(bounds)); } catch { /* not worth stopping a close for */ }
}

/** The mini player: small and above every window, or back to where and how big the window was. */
function mini(on) {
  if (!window || on === (fullBounds !== null)) return;
  if (on) {
    fullBounds = window.getBounds();
    window.setMinimumSize(300, 150);
    window.setSize(380, 190);
    window.setAlwaysOnTop(true, 'floating');
  } else {
    window.setAlwaysOnTop(false);
    window.setMinimumSize(720, 520);
    window.setBounds(fullBounds);
    fullBounds = null;
  }
}

/** Shows Noctorium's page; on failure, says why on the loading page, which offers to try again. */
async function run() {
  try {
    engine = { address: engineAddress() };
    await window?.loadURL(engine.address);
    if (process.env.NOCTORIUM_SCREENSHOT) screenshot(process.env.NOCTORIUM_SCREENSHOT);
  } catch (error) {
    failed(error);
  }
}

/** A picture of the window once the player has drawn itself, then quits: NOCTORIUM_SCREENSHOT=<file.png>. */
function screenshot(file) {
  setTimeout(async () => {
    const image = await window.webContents.capturePage();
    require('node:fs').writeFileSync(file, image.toPNG());
    app.quit();
  }, Number(process.env.NOCTORIUM_SCREENSHOT_AFTER_MS || 6000));
}

function failed(error) {
  if (!window) return;
  const query = new URLSearchParams({ problem: error.message });
  window.loadFile(path.join(__dirname, 'loading.html'), { search: query.toString() });
}

app.on('before-quit', () => {
  quitting = true;
});
app.on('window-all-closed', () => app.quit());

// The loading page's "Try again".
app.on('web-contents-created', (_, contents) => {
  contents.on('did-navigate', (_e, url) => {
    if (url.includes('loading.html') && url.includes('retry=1')) {
      engine = null;
      window?.loadFile(path.join(__dirname, 'loading.html'));
      run();
    }
  });
});
