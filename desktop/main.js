const { app, BrowserWindow, systemPreferences } = require('electron');
const { spawn } = require('child_process');
const path = require('path');
const http = require('http');

const PORT = process.env.SEDA_PORT || '8765';
const SERVER_URL = `http://127.0.0.1:${PORT}`;
let backendProc = null;

function waitForServer(url, retries = 40) {
  return new Promise((resolve, reject) => {
    const attempt = (left) => {
      http
        .get(`${url}/api/health`, (res) => {
          res.resume();
          resolve();
        })
        .on('error', () => {
          if (left <= 0) return reject(new Error('Backend server timed out.'));
          setTimeout(() => attempt(left - 1), 350);
        });
    };
    attempt(retries);
  });
}

function startBackend() {
  const rootDir = path.resolve(__dirname, '..');
  const pythonBin =
    process.platform === 'win32'
      ? path.join(rootDir, 'backend', '.venv', 'Scripts', 'python.exe')
      : path.join(rootDir, 'backend', '.venv', 'bin', 'python');

  backendProc = spawn(
    pythonBin,
    ['-m', 'uvicorn', 'app.main:app', '--host', '127.0.0.1', '--port', PORT],
    {
      cwd: path.join(rootDir, 'backend'),
      stdio: 'inherit',
    },
  );
}

async function createWindow() {
  if (process.platform === 'darwin' && systemPreferences.askForMediaAccess) {
    try {
      await systemPreferences.askForMediaAccess('microphone');
    } catch {
      // ignore
    }
  }

  const win = new BrowserWindow({
    width: 1320,
    height: 860,
    minWidth: 960,
    minHeight: 640,
    backgroundColor: '#090B11',
    title: 'Seda Studio | صدا استودیو',
    webPreferences: {
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  await win.loadURL(SERVER_URL);
}

app.whenReady().then(async () => {
  startBackend();
  try {
    await waitForServer(SERVER_URL);
  } catch (err) {
    console.error(err);
  }
  await createWindow();

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) {
      createWindow();
    }
  });
});

app.on('window-all-closed', () => {
  if (backendProc) {
    backendProc.kill();
    backendProc = null;
  }
  if (process.platform !== 'darwin') {
    app.quit();
  }
});
