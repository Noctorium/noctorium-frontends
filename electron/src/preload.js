// Tells the player's page it is in an app's window, which can make itself small, so the page offers the mini player;
// and gives the page a way to change the window's icon when the App icon setting changes.
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('__noctoriumShell', true);
contextBridge.exposeInMainWorld('noctoriumShell', { setIcon: (style) => ipcRenderer.send('icon', String(style)) });
