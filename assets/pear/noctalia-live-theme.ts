import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createPlugin } from '@/utils';

// Check both possible config directories
const candidates = [
  path.join(os.homedir(), '.config', 'pear-desktop', 'noctalia.css'),
  path.join(os.homedir(), '.config', 'YouTube Music', 'noctalia.css'),
];
const getCssPath = () => candidates.find((p) => fs.existsSync(p)) ?? candidates[0];
const IPC_CHANNEL = 'noctalia-live-theme:update';

export default createPlugin({
  name: 'Noctalia Live Theme',
  description: 'Watches Noctalia generated CSS and injects updates live',
  restartNeeded: false,
  config: {
    enabled: true,
  },

  backend: {
    watcher: null as fs.FSWatcher | null,

    start({ window, ipc }) {
      try {
        const readCss = () => {
          const file = getCssPath();
          return fs.existsSync(file) ? fs.readFileSync(file, 'utf-8') : '';
        };

        const sendCss = () => {
          if (window && !window.isDestroyed()) {
            window.webContents.send(IPC_CHANNEL, readCss());
          }
        };

        ipc.removeHandler?.('noctalia-live-theme:get-initial');
        ipc.handle('noctalia-live-theme:get-initial', () => readCss());

        const cssFile = getCssPath();
        const dir = path.dirname(cssFile);
        const filename = path.basename(cssFile);

        if (fs.existsSync(dir)) {
          this.watcher?.close();
          this.watcher = fs.watch(dir, (_eventType, changedFile) => {
            if (changedFile === filename) {
              setTimeout(sendCss, 50);
            }
          });
        }
      } catch (err) {
        console.error('[noctalia-live-theme] backend error:', err);
      }
    },

    stop() {
      this.watcher?.close();
      this.watcher = null;
    },
  },

  renderer: {
    async start({ ipc }) {
      try {
        let styleEl = document.getElementById('noctalia-live-theme-style') as HTMLStyleElement | null;
        if (!styleEl) {
          styleEl = document.createElement('style');
          styleEl.id = 'noctalia-live-theme-style';
          document.head.appendChild(styleEl);
        }

        const initialCss = await ipc.invoke('noctalia-live-theme:get-initial');
        if (initialCss && styleEl) {
          styleEl.textContent = initialCss;
        }

        ipc.on(IPC_CHANNEL, (css: string) => {
          if (styleEl) styleEl.textContent = css;
        });
      } catch (err) {
        console.error('[noctalia-live-theme] renderer error:', err);
      }
    },
  },
});
