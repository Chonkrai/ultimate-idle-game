import './ui/styles.css';
import { Game } from './game/engine';
import { mountShell } from './ui/shell';

async function boot() {
  const root = document.querySelector('#app');
  if (!root) throw new Error('#app missing');

  const { canvas, fieldEl, bindGame } = mountShell(root as HTMLElement);
  const game = new Game(canvas, fieldEl);
  // Expose early for smoke tests / debugging in VM
  (window as unknown as { __osuIdle?: Game }).__osuIdle = game;
  bindGame(game);
  await game.init();
  game.start();
}

boot().catch((err) => {
  console.error(err);
  const root = document.querySelector('#app');
  if (root) {
    root.innerHTML = `<pre style="color:#fb7185;padding:24px;font-family:monospace">Failed to start: ${String(err)}</pre>`;
  }
});
