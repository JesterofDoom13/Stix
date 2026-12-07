import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createPlugin } from '@/utils';

// Verify this matches where Noctalia writes the generated CSS
const CSS_PATH = path.join(os.homedir(), '.config', 'YouTube Music', 'noctalia.css');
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
      const sendCss = () => {
        if (fs.existsSync(CSS_PATH)) {
          const css = fs.readFileSync(CSS_PATH, 'utf-8');
          window.webContents.send(IPC_CHANNEL, css);
        }
      };

      ipc.handle('noctalia-live-theme:get-initial', () => {
        return fs.existsSync(CSS_PATH) ? fs.readFileSync(CSS_PATH, 'utf-8') : '';
      });

      const dir = path.dirname(CSS_PATH);
      const filename = path.basename(CSS_PATH);

      if (fs.existsSync(dir)) {
        this.watcher = fs.watch(dir, (_eventType, changedFile) => {
          if (changedFile === filename) {
            setTimeout(sendCss, 50);
          }
        });
      }
    },

    stop() {
      if (this.watcher) {
        this.watcher.close();
        this.watcher = null;
      }
    },
  },

  renderer: {
    async start({ ipc }) {
      const styleEl = document.createElement('style');
      styleEl.id = 'noctalia-live-theme-style';
      document.head.appendChild(styleEl);

      const initialCss = await ipc.invoke('noctalia-live-theme:get-initial');
      if (initialCss) {
        styleEl.textContent = initialCss;
      }

      ipc.on(IPC_CHANNEL, (css: string) => {
        styleEl.textContent = css;
      });
    },
  },
});

