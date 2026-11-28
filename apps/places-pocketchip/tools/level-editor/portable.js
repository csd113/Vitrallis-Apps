/* PocketCHIP-only shell around the existing editor and its format. */
(() => {
  'use strict';
  const get = id => document.getElementById(id);
  const safeId = /^[A-Za-z0-9_-]{1,64}$/;
  const uploadLimit = 1024 * 1024;

  function start() {
    const app = window.app;
    const save = get('btn-save');
    const check = get('btn-validate');
    const transfer = get('btn-play');
    const dialog = get('portable-dialog');
    const title = get('portable-dialog-title');
    const summary = get('portable-summary');
    const list = get('portable-check-list');
    const steps = get('portable-transfer-steps');
    const dialogExport = get('portable-export');
    const status = get('status-message');
    // Preserve the existing buttons and listeners while collapsing secondary actions on phones.
    const more = get('portable-more');
    const morePanel = get('portable-more-panel');
    const narrow = matchMedia('(max-width: 900px)');
    if (!more || !morePanel) throw new Error('Portable action controls are missing');
    const expandable = [check, transfer, get('btn-export-pack'), get('view-switch'),
      get('chk-advanced').closest('label'), get('btn-help')];
    const homes = expandable.map(button => {
      const marker = document.createComment('portable action');
      button.before(marker);
      return marker;
    });
    function arrangeActions() {
      expandable.forEach((button, index) => narrow.matches ? morePanel.append(button) : homes[index].after(button));
      if (!narrow.matches) more.open = false;
    }
    narrow.addEventListener('change', arrangeActions);
    arrangeActions();
    get('view-switch').addEventListener('click', () => { if (narrow.matches) more.open = false; });
    const setTool = app.setTool.bind(app);
    app.setTool = tool => {
      setTool(tool);
      for (const button of document.querySelectorAll('.tool[data-tool]')) {
        button.setAttribute('aria-pressed', String(button.dataset.tool === app.editor.currentTool));
      }
    };
    app.setTool(app.editor.currentTool);

    let saving = false;
    status.setAttribute('role', 'status');
    status.setAttribute('aria-live', 'polite');

    function issues() {
      const result = validateLevel(app.level);
      const errors = result.errors.slice();
      const { id, name, spawn, rooms } = app.level;
      if (!safeId.test(id)) errors.push('Level ID must use 1–64 letters, numbers, hyphens or underscores. Change it under Advanced.');
      if (!name.trim() || [...name].length > 96 || /[\x00-\x1f\x7f]/.test(name)) {
        errors.push('Give the level a printable name of 1–96 characters.');
      }
      if (!spawn || !rooms.some(r => spawn.x >= r.x && spawn.x <= r.x + r.width &&
          spawn.z >= r.z && spawn.z <= r.z + r.depth)) {
        errors.push('Choose Spawn and place the start inside a room.');
      }
      if (new TextEncoder().encode(app.io.levelJSON(app.level)).length > uploadLimit) {
        errors.push('This JSON exceeds the 1 MiB limit for PocketCHIP LAN import.');
      }
      return { errors: [...new Set(errors)], warnings: result.warnings };
    }

    function show(kind, result = issues()) {
      const blocked = result.errors.length > 0;
      title.textContent = blocked ? 'Fix these before exporting' :
        kind === 'transfer' ? 'Send your level to PocketCHIP' : 'Level check passed';
      summary.textContent = blocked ? 'Your work is still in the editor. Make the changes below, then check again.' :
        'The editor checks passed. Export JSON and try the level in the game.';
      list.replaceChildren(...[...result.errors, ...result.warnings].map(issue => {
        const li = document.createElement('li');
        li.textContent = issue;
        return li;
      }));
      steps.hidden = blocked || kind !== 'transfer';
      dialogExport.hidden = blocked;
      if (!dialog.open) dialog.showModal();
    }

    async function exportLevel() {
      if (saving) return;
      const result = issues();
      if (result.errors.length) {
        show('check', result);
        return;
      }
      const exportedRevision = app.levelRevision;
      saving = true;
      save.disabled = true;
      dialogExport.disabled = true;
      try {
        const exported = await app.io.saveLevelFile(app.level);
        if (!exported?.saved) {
          app.updateStatus('Export canceled. Your edits are still here.');
          return;
        }
        if (exportedRevision === app.levelRevision) {
          app.dirty = false;
          app.updateDirtyIndicator();
          clearDraft();
        }
        app.updateStatus('Exported ' + exported.filename + '. On PocketCHIP, choose Import Level to play it.');
      } catch {
        app.updateStatus('Export failed. Your edits are still here. Try Export JSON again.');
      } finally {
        saving = false;
        save.disabled = false;
        dialogExport.disabled = false;
      }
    }

    // Keep one recoverable local draft without inventing a backend or sending it anywhere.
    const draftKey = 'places.pocketchip.editor.draft.v1';
    const recover = get('portable-draft');
    let savedDraft;
    let draftTimer = 0;
    try { savedDraft = localStorage.getItem(draftKey); } catch { /* storage is optional */ }
    recover.hidden = !savedDraft;
    function clearDraft() {
      clearTimeout(draftTimer);
      savedDraft = null;
      recover.hidden = true;
      try { localStorage.removeItem(draftKey); } catch { /* storage is optional */ }
    }
    function cacheDraft() {
      if (!app.dirty) return;
      try {
        const level = app.level.toJSON();
        if (Object.keys(app.level.custom_textures).length) {
          level.custom_textures = app.level.custom_textures;
        }
        const data = JSON.stringify(level);
        if (data.length <= 2 * uploadLimit) localStorage.setItem(draftKey, data);
      } catch { /* a blocked or full store never blocks editing */ }
    }
    const commit = app.commit.bind(app);
    app.commit = label => {
      commit(label);
      clearTimeout(draftTimer);
      draftTimer = setTimeout(cacheDraft, 300);
    };
    window.addEventListener('pagehide', cacheDraft);
    recover.addEventListener('click', () => {
      try {
        const level = new Level(JSON.parse(savedDraft));
        if (app.dirty && !confirm('Replace the current work with the recovered draft?')) return;
        app.setLevel(level, 'Recover draft');
        app.dirty = true;
        app.updateDirtyIndicator();
        recover.hidden = true;
        app.updateStatus('Draft recovered. Use Export JSON to save a copy.');
      } catch {
        recover.hidden = true;
        app.updateStatus('This draft could not be recovered. Open an exported file instead.');
      }
    });

    const plan = get('canvas-2d');
    const marker = get('portable-plan-cursor');
    const pan = get('portable-pan');
    const draggingTools = new Set(['room', 'wall', 'patch']);
    let touch = null;
    let keyDrag = false;
    let point = { x: 0, y: 0 };
    const cancelKeyboard = () => {
      if (keyDrag) app.editor.cancelOperation();
      keyDrag = false;
      marker.hidden = true;
    };
    const showMarker = () => {
      marker.style.left = point.x + 'px';
      marker.style.top = point.y + 'px';
      marker.hidden = false;
    };
    const pointerAtMarker = () => {
      const rect = plan.getBoundingClientRect();
      return { clientX: rect.left + point.x, clientY: rect.top + point.y, button: 0, shiftKey: false };
    };
    plan.addEventListener('focus', () => {
      const rect = plan.getBoundingClientRect();
      point = { x: rect.width / 2, y: rect.height / 2 };
      showMarker();
    });
    plan.addEventListener('blur', cancelKeyboard);
    plan.addEventListener('keydown', event => {
      const steps = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] };
      const step = steps[event.key];
      if (!step && !['Enter', 'Escape'].includes(event.key)) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.key === 'Escape') { cancelKeyboard(); return; }
      if (step) {
        const rect = plan.getBoundingClientRect();
        const size = Math.max(6, app.renderer.zoom * 0.5);
        point.x = Math.max(4, Math.min(rect.width - 4, point.x + step[0] * size));
        point.y = Math.max(4, Math.min(rect.height - 4, point.y + step[1] * size));
        showMarker();
        if (keyDrag) app.editor.onMouseMove(pointerAtMarker());
      } else if (keyDrag) {
        app.editor.onMouseUp(pointerAtMarker());
        keyDrag = false;
      } else {
        const eventAtCursor = pointerAtMarker();
        app.editor.onMouseDown(eventAtCursor);
        keyDrag = draggingTools.has(app.editor.currentTool);
        if (!keyDrag) app.editor.onMouseUp(eventAtCursor);
      }
    });
    pan.addEventListener('click', () => {
      const enabled = pan.getAttribute('aria-pressed') !== 'true';
      pan.setAttribute('aria-pressed', String(enabled));
      app.updateStatus(enabled ? 'Pan is on. Drag the plan to move it.' : 'Pan is off. Drag to use the selected tool.');
    });
    plan.addEventListener('pointerdown', event => {
      if (event.pointerType === 'mouse' || touch !== null) return;
      event.preventDefault();
      cancelKeyboard();
      touch = event.pointerId;
      plan.setPointerCapture(event.pointerId);
      if (pan.getAttribute('aria-pressed') === 'true') {
        app.editor.onMouseDown({ clientX: event.clientX, clientY: event.clientY, button: 1, shiftKey: false });
      } else {
        app.editor.onMouseDown(event);
      }
    });
    plan.addEventListener('pointermove', event => {
      if (event.pointerId === touch) app.editor.onMouseMove(event);
    });
    plan.addEventListener('pointerup', event => {
      if (event.pointerId !== touch) return;
      touch = null;
      app.editor.onMouseUp(event);
    });
    plan.addEventListener('pointercancel', event => {
      if (event.pointerId !== touch) return;
      touch = null;
      app.editor.cancelOperation();
    });
    dialog.addEventListener('keydown', event => event.stopPropagation());

    function capture(button, action) {
      button.addEventListener('click', event => {
        event.preventDefault();
        event.stopImmediatePropagation();
        void action();
      }, { capture: true });
    }
    capture(save, exportLevel);
    capture(check, () => show('check'));
    capture(transfer, () => show('transfer'));
    capture(dialogExport, exportLevel);
    window.addEventListener('keydown', event => {
      if (event.code === 'Space' && event.target.closest?.('button, summary, [role="button"]')) {
        event.stopPropagation();
        return;
      }
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
        event.preventDefault();
        event.stopImmediatePropagation();
        void exportLevel();
      }
    }, { capture: true });

    app.updateStatus('Starter room ready. Choose Room to extend it, or Export JSON to try it as-is.');
  }

  window.addEventListener('DOMContentLoaded', start, { once: true });
})();
