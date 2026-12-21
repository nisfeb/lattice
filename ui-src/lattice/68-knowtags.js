  // ── knowledge tags panel: <lat-knowtags> ─────────────────────────────────
  // Wiring and rendering live in 95-know.js (they are know-mode logic); this
  // component only owns the markup. 95 runs later, so its $-lookups resolve.
  customElements.define('lat-knowtags', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<style>
.kdetails { margin: 0 0 8px; display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 3px 10px; font-size: .82rem; }
.kdetails dt { color: var(--muted); white-space: nowrap; }
.kdetails dd { margin: 0; overflow-wrap: anywhere; }
</style>
<div id="kdetsec" hidden>
  <h3>details</h3>
  <dl id="kdetails" class="kdetails"></dl>
</div>
<div id="knowmeta" hidden>
  <h3>tags</h3>
  <div id="ktags" class="chips"></div>
  <div class="row"><input id="ktag" placeholder="add tag" autocomplete="off"><button id="ktagadd">tag</button></div>
  <div id="kupd" class="muted"></div>
</div>`;
    }
  });
