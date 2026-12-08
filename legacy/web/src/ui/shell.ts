import { formatDuration, formatNumber } from '../util/format';
import type { Game } from '../game/engine';
import type { UpgradeId } from '../game/types';

export function mountShell(root: HTMLElement): {
  canvas: HTMLCanvasElement;
  fieldEl: HTMLElement;
  bindGame: (game: Game) => void;
} {
  root.innerHTML = `
    <header class="topbar">
      <div class="brand">
        <div class="brand-name">osu! Idle</div>
        <div class="brand-sub">for Joshua Bugg</div>
      </div>
      <div class="hud-pill" id="hud">
        <div class="hud-stat">
          <div class="hud-label">PP</div>
          <div class="hud-value pp" id="hud-pp">0</div>
        </div>
        <div class="hud-stat">
          <div class="hud-label">PP/sec</div>
          <div class="hud-value pps" id="hud-pps">0/s</div>
        </div>
        <div class="hud-stat">
          <div class="hud-label">Rank</div>
          <div class="hud-value" id="hud-rank">D</div>
        </div>
      </div>
      <div class="top-actions">
        <button class="panel-btn active" id="btn-upgrades" type="button">Upgrades</button>
        <button class="icon-btn" id="btn-settings" type="button">Settings</button>
      </div>
    </header>
    <div class="main">
      <div class="play-wrap">
        <canvas id="playfield"></canvas>
        <div class="play-hint">Hover circles · press <b>Z</b> / <b>X</b> (or click)</div>
        <div class="combo-badge" id="combo-badge">x0</div>
      </div>
      <aside class="side" id="side-panel">
        <section class="panel" id="upgrades-panel">
          <div class="panel-header">
            <div class="panel-title">Upgrades</div>
            <div class="panel-meta" id="idle-meta">Idle 0%</div>
          </div>
          <div class="panel-body" id="upgrade-list"></div>
        </section>
        <section class="panel">
          <div class="panel-header">
            <div class="panel-title">Rank Up</div>
            <div class="panel-meta">Prestige</div>
          </div>
          <div class="panel-body">
            <div class="prestige-box" id="prestige-box"></div>
          </div>
        </section>
        <section class="panel hidden" id="settings-panel">
          <div class="panel-header">
            <div class="panel-title">Settings</div>
            <div class="panel-meta">Local save</div>
          </div>
          <div class="panel-body" id="settings-body"></div>
        </section>
      </aside>
    </div>
    <div class="modal-backdrop hidden" id="offline-modal">
      <div class="modal">
        <h2>Welcome back</h2>
        <p id="offline-away"></p>
        <div class="stat-line" id="offline-earned"></div>
        <div class="modal-actions">
          <button class="primary" id="offline-ok" type="button">Continue</button>
        </div>
      </div>
    </div>
  `;

  const canvas = root.querySelector('#playfield') as HTMLCanvasElement;
  const fieldEl = root.querySelector('.play-wrap') as HTMLElement;

  const bindGame = (game: Game) => {
    const upgradeList = root.querySelector('#upgrade-list')!;
    const prestigeBox = root.querySelector('#prestige-box')!;
    const settingsBody = root.querySelector('#settings-body')!;
    const side = root.querySelector('#side-panel')!;
    const upgradesPanel = root.querySelector('#upgrades-panel')!;
    const settingsPanel = root.querySelector('#settings-panel')!;
    const btnUpgrades = root.querySelector('#btn-upgrades') as HTMLButtonElement;
    const btnSettings = root.querySelector('#btn-settings') as HTMLButtonElement;
    const offlineModal = root.querySelector('#offline-modal')!;

    let panelMode: 'upgrades' | 'settings' | 'hidden' = 'upgrades';
    let rebindTarget: 'keyZ' | 'keyX' | null = null;

    const setPanel = (mode: typeof panelMode) => {
      panelMode = mode;
      side.classList.toggle('collapsed', mode === 'hidden');
      upgradesPanel.classList.toggle('hidden', mode !== 'upgrades');
      settingsPanel.classList.toggle('hidden', mode !== 'settings');
      btnUpgrades.classList.toggle('active', mode === 'upgrades');
      btnSettings.classList.toggle('active', mode === 'settings');
      // When collapsing, keep playfield focus
      requestAnimationFrame(() => game.resize());
    };

    btnUpgrades.addEventListener('click', () => {
      setPanel(panelMode === 'upgrades' ? 'hidden' : 'upgrades');
    });
    btnSettings.addEventListener('click', () => {
      setPanel(panelMode === 'settings' ? 'hidden' : 'settings');
    });

    root.querySelector('#offline-ok')!.addEventListener('click', () => {
      offlineModal.classList.add('hidden');
      game.clearOfflineSummary();
    });

    const renderUpgrades = () => {
      const rows = game.upgradeRows();
      upgradeList.innerHTML = rows
        .map(
          (u) => `
        <div class="upgrade" data-id="${u.id}">
          <div class="upgrade-name">${u.name}</div>
          <div class="upgrade-level">Lv ${u.level}${u.maxed ? ' · MAX' : ''}</div>
          <div class="upgrade-desc">${u.description}</div>
          <button class="buy-btn" data-buy="${u.id}" ${u.maxed || !u.affordable ? 'disabled' : ''}>
            ${u.maxed ? 'Maxed' : `${formatNumber(u.cost)} PP`}
          </button>
        </div>`,
        )
        .join('');

      upgradeList.querySelectorAll('[data-buy]').forEach((btn) => {
        btn.addEventListener('click', () => {
          const id = (btn as HTMLElement).dataset.buy as UpgradeId;
          game.tryBuy(id);
        });
      });
    };

    const renderPrestige = () => {
      const p = game.prestigeInfo();
      const nextLabel = p.next
        ? `Next ${p.next} · ×${p.nextMult} · needs ${formatNumber(p.cost)} lifetime PP`
        : 'Maximum rank reached';
      prestigeBox.innerHTML = `
        <div class="prestige-rank">Rank <span>${p.rank}</span> · ×${p.mult}</div>
        <div class="muted">Lifetime PP: ${formatNumber(p.totalPp)}</div>
        <div class="muted">${nextLabel}</div>
        <button class="buy-btn" id="prestige-btn" ${p.ready ? '' : 'disabled'}>
          ${p.next ? `Rank Up to ${p.next}` : 'Max Rank'}
        </button>
        <div class="muted">Resets upgrades &amp; PP. Keeps settings &amp; permanent multiplier.</div>
      `;
      prestigeBox.querySelector('#prestige-btn')?.addEventListener('click', () => {
        if (confirm('Rank up? This resets progress for a permanent PP multiplier.')) {
          game.tryPrestige();
        }
      });
    };

    const renderSettings = () => {
      const s = game.save.settings;
      settingsBody.innerHTML = `
        <div class="settings-row">
          <label for="vol">Volume</label>
          <input id="vol" type="range" min="0" max="1" step="0.01" value="${s.masterVolume}" />
        </div>
        <div class="settings-row">
          <label for="hitsounds">Hitsounds</label>
          <input id="hitsounds" type="checkbox" ${s.hitsounds ? 'checked' : ''} />
        </div>
        <div class="settings-row">
          <label for="motion">Reduced motion</label>
          <input id="motion" type="checkbox" ${s.reducedMotion ? 'checked' : ''} />
        </div>
        <div class="settings-row">
          <label>Keys</label>
          <div class="key-rebind">
            <button type="button" data-rebind="keyZ">${s.keyZ.toUpperCase()}</button>
            <button type="button" data-rebind="keyX">${s.keyX.toUpperCase()}</button>
          </div>
        </div>
        <p class="muted">Click a key button, then press a new key. Progress autosaves locally.</p>
      `;

      settingsBody.querySelector('#vol')!.addEventListener('input', (e) => {
        game.updateSettings({ masterVolume: Number((e.target as HTMLInputElement).value) });
      });
      settingsBody.querySelector('#hitsounds')!.addEventListener('change', (e) => {
        game.updateSettings({ hitsounds: (e.target as HTMLInputElement).checked });
      });
      settingsBody.querySelector('#motion')!.addEventListener('change', (e) => {
        game.updateSettings({ reducedMotion: (e.target as HTMLInputElement).checked });
      });
      settingsBody.querySelectorAll('[data-rebind]').forEach((btn) => {
        btn.addEventListener('click', () => {
          rebindTarget = (btn as HTMLElement).dataset.rebind as 'keyZ' | 'keyX';
          settingsBody.querySelectorAll('[data-rebind]').forEach((b) => b.classList.remove('listening'));
          btn.classList.add('listening');
          (btn as HTMLElement).textContent = '…';
        });
      });
    };

    window.addEventListener('keydown', (e) => {
      if (!rebindTarget) return;
      e.preventDefault();
      const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
      game.updateSettings({ [rebindTarget]: key });
      rebindTarget = null;
      renderSettings();
      refreshHud();
    });

    const refreshBuyButtons = () => {
      for (const row of game.upgradeRows()) {
        const btn = upgradeList.querySelector(`[data-buy="${row.id}"]`) as HTMLButtonElement | null;
        const levelEl = upgradeList.querySelector(`[data-id="${row.id}"] .upgrade-level`);
        if (levelEl) {
          levelEl.textContent = `Lv ${row.level}${row.maxed ? ' · MAX' : ''}`;
        }
        if (!btn) continue;
        btn.disabled = row.maxed || !row.affordable;
        btn.textContent = row.maxed ? 'Maxed' : `${formatNumber(row.cost)} PP`;
      }
      // Prestige affordability without full rebuild (keeps confirm wiring)
      const p = game.prestigeInfo();
      const pBtn = prestigeBox.querySelector('#prestige-btn') as HTMLButtonElement | null;
      if (pBtn) {
        pBtn.disabled = !p.ready;
      }
      const rankEl = prestigeBox.querySelector('.prestige-rank');
      if (rankEl) {
        rankEl.innerHTML = `Rank <span>${p.rank}</span> · ×${p.mult}`;
      }
    };

    const refreshHud = (opts?: { rebuildPanels?: boolean }) => {
      const h = game.hud();
      (root.querySelector('#hud-pp') as HTMLElement).textContent = h.pp;
      (root.querySelector('#hud-pps') as HTMLElement).textContent = h.pps;
      (root.querySelector('#hud-rank') as HTMLElement).textContent = h.rank;
      (root.querySelector('#combo-badge') as HTMLElement).textContent = `x${h.combo}`;
      (root.querySelector('#idle-meta') as HTMLElement).textContent =
        `Idle ${Math.round(h.idleEff * 100)}%`;
      if (opts?.rebuildPanels) {
        renderUpgrades();
        renderPrestige();
      } else {
        refreshBuyButtons();
      }
    };

    game.setUiCallback(() => {
      refreshHud();
    });

    renderUpgrades();
    renderPrestige();
    renderSettings();
    refreshHud();

    const offline = game.offlineSummary;
    if (offline && offline.earnedPp > 0) {
      (root.querySelector('#offline-away') as HTMLElement).textContent =
        `You were away for ${formatDuration(offline.awayMs)}.`;
      (root.querySelector('#offline-earned') as HTMLElement).textContent =
        `+${formatNumber(offline.earnedPp)} PP · ~${formatNumber(offline.estimatedHits)} idle hits`;
      offlineModal.classList.remove('hidden');
    }

    // light HUD tick for pps smoothing
    setInterval(() => {
      const h = game.hud();
      (root.querySelector('#hud-pp') as HTMLElement).textContent = h.pp;
      (root.querySelector('#hud-pps') as HTMLElement).textContent = h.pps;
      (root.querySelector('#combo-badge') as HTMLElement).textContent = `x${h.combo}`;
    }, 250);
  };

  return { canvas, fieldEl, bindGame };
}
