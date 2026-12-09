// Audible — script du thème glass (cadre principal, début du document).
//  1. Pochette du titre affiché (fiche de titre, lecteur web) exposée au CSS :
//     --abl-cover sur <html> + classe abl-has-cover → fond flouté teinté.
//     Seules les images du CDN d'Amazon sont acceptées, et l'URL est
//     reconstruite à partir de leur seul identifiant.
//  2. Feuilles de style posées dans les shadow DOM Mosaic (en-tête sur une
//     ligne, menus, recherche, boutons, étiquettes, héros des fiches) qu'une
//     feuille « user » ne peut pas atteindre. Le hook d'attachShadow ne touche
//     que les composants listés ; le reste du site n'est pas modifié.
//  3. Infobulles sur les boutons de la bibliothèque réduits à une icône.
// Ne fait rien hors des domaines Audible (connexion Amazon intacte).
// Débogage : window.__ablShadow(tag, css) remplace à chaud la feuille d'un
// composant.
(() => {
  "use strict";
  if (window.__ablGlass) return;
  window.__ablGlass = true;
  if (!/(^|\.)audible\.(fr|com)$/.test(location.hostname)) return;

  // ------------------------------------------------------------ shadow DOM
  // Feuilles posées dans le shadow root de certains composants Mosaic, là où
  // la feuille « user » n'entre pas. Mêmes jetons --adbl-* que la page.
  const PILL_HOVER = "background-color: rgba(255, 255, 255, 0.08);";
  const PANEL =
    "margin-top: 10px; border-radius: 22px !important; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12), " +
    "inset 0 0 0 1px rgba(255, 255, 255, 0.08), 0 30px 60px -20px rgba(0, 0, 0, 0.85) !important;";
  const MENU = `
    button { padding: 8px 12px !important; border-radius: 999px; transition: background-color 0.2s ease, color 0.2s ease; }
    button:hover { ${PILL_HOVER} }
    button:hover, button:hover adbl-icon { color: var(--adbl-primary-fill) !important; }
    #indicator { left: 50% !important; bottom: 1px !important; width: 18px !important; height: 3px !important;
      transform: translateX(-50%); border-radius: 3px !important; background-color: var(--adbl-accent) !important; }
    div.panel { ${PANEL} }`;
  const SHADOW = {
    // en-tête sur une seule ligne : logo, navigation, recherche, menus
    "adbl-nav-header": `
      header { background: transparent !important; padding: 0 !important; }
      #container { position: relative; flex-direction: row !important; flex-wrap: wrap; align-items: center !important;
        column-gap: 12px !important; row-gap: 4px !important; min-height: 64px; padding: 8px 10px 8px 22px; }
      #top-container, #bottom-container { display: contents !important; }
      #logo-container { order: 1; display: flex; align-items: center; margin-inline-end: 8px; }
      #main-navigation { order: 2; min-height: 0 !important; padding: 0 !important; gap: 2px !important; flex-wrap: nowrap !important; }
      #search-container { order: 3; flex: 1 1 180px; min-width: 0; max-width: 420px; margin-inline-start: auto; }
      #utility-navigation { order: 4; min-height: 0 !important; padding: 0 !important; gap: 0 !important; flex-wrap: nowrap !important; }`,
    "adbl-nav-link": `
      #container { padding: 8px 12px !important; border-radius: 999px; transition: background-color 0.2s ease, color 0.2s ease; }
      #container:hover { ${PILL_HOVER} }
      #container:hover, #container:hover ::slotted(*) { color: var(--adbl-primary-fill) !important; }`,
    "adbl-nav-menu": MENU,
    "adbl-nav-mega-menu": MENU,
    "adbl-nav-cart": `
      #container { transition: background-color 0.2s ease; }
      #container:hover { ${PILL_HOVER} }`,
    // recherche : puits arrondi creusé dans le verre, anneau orange au focus
    "adbl-search-input": `
      #container { height: 42px !important; border-width: 1px !important; border-color: rgba(255, 255, 255, 0.1) !important;
        background-color: rgba(0, 0, 0, 0.28) !important; box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.3);
        padding-inline: 14px 8px !important; transition: border-color 0.2s ease, box-shadow 0.2s ease, background-color 0.2s ease; }
      #container:hover { border-color: rgba(255, 255, 255, 0.2) !important; }
      #container:focus-within { border-width: 1px !important; border-color: rgba(247, 153, 28, 0.65) !important;
        background-color: rgba(0, 0, 0, 0.36) !important; box-shadow: 0 0 0 3px rgba(247, 153, 28, 0.2); }
      #input { margin-inline-start: 10px !important; font-size: 15px !important; font-weight: 500 !important; }`,
    // boutons : action principale en dégradé orange, contour fin et voilé
    "adbl-button": `
      :host { overflow: visible !important; }
      #container { transition: background-color 0.2s ease, filter 0.2s ease, transform 0.15s ease, box-shadow 0.2s ease; }
      #container:active { transform: scale(0.98); }
      #container:is(.prominent, .primary) { background: linear-gradient(180deg, #ffb340, #f28c0f) !important;
        box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.45), 0 12px 28px -12px rgba(247, 140, 20, 0.85); }
      #container:is(.prominent, .primary):hover { filter: brightness(1.07); }
      #container:is(.prominent, .primary), #container:is(.prominent, .primary) ::slotted(*) { color: #1b1206 !important; }
      #container.outline { background-color: rgba(255, 255, 255, 0.05) !important; }
      #container.outline:hover { background-color: rgba(255, 255, 255, 0.1) !important; }
      .outline #border { border-width: 1px !important; border-color: rgba(255, 255, 255, 0.2) !important; }`,
    // étiquettes (genres, thèmes) : pilules
    "adbl-chip": `
      #container { border-radius: 999px !important; border-width: 1px !important; border-color: rgba(255, 255, 255, 0.16) !important;
        background-color: rgba(255, 255, 255, 0.05) !important; transition: background-color 0.2s ease, border-color 0.2s ease; }
      :host(:hover) #container { background-color: rgba(255, 255, 255, 0.12) !important; border-color: rgba(255, 255, 255, 0.28) !important; }`,
    // héros des fiches : plus de hauteur fixe ni de marge pour l'ancien en-tête
    "adbl-product-hero": `
      #content { min-height: 0 !important; padding-bottom: 52px !important; }`,
  };
  const sheets = new Map();
  const sheetFor = (tag) => {
    let s = sheets.get(tag);
    if (!s) {
      s = new CSSStyleSheet();
      try {
        s.replaceSync(SHADOW[tag]);
      } catch (_) {}
      sheets.set(tag, s);
    }
    return s;
  };
  const desc = Object.getOwnPropertyDescriptor(ShadowRoot.prototype, "adoptedStyleSheets");
  const attach = Element.prototype.attachShadow;
  if (desc && desc.set && attach) {
    Element.prototype.attachShadow = function (init) {
      const root = attach.call(this, init);
      try {
        const tag = this.localName;
        if (Object.prototype.hasOwnProperty.call(SHADOW, tag)) {
          const ours = sheetFor(tag);
          // le composant (Lit) remplace adoptedStyleSheets au rendu : on
          // garde notre feuille en dernier
          Object.defineProperty(root, "adoptedStyleSheets", {
            configurable: true,
            get: () => desc.get.call(root),
            set: (v) => desc.set.call(root, [...[...v].filter((x) => x !== ours), ours]),
          });
          root.adoptedStyleSheets = [];
        }
      } catch (_) {}
      return root;
    };
  }
  Object.defineProperty(window, "__ablShadow", {
    value: (tag, css) => {
      SHADOW[tag] = css;
      sheetFor(tag).replaceSync(css);
    },
  });

  // ------------------------------------------------------------ pochette
  const COVER_SEL = [
    "adbl-product-hero > adbl-product-image[slot=image] img", // fiche de titre
    '[class*="_productDetailsComponent_"] [class*="_productImage_"] img', // lecteur web
  ].join(",");
  let last = null;
  const publish = () => {
    let id = "";
    const img = document.querySelector(COVER_SEL);
    const src = img ? img.currentSrc || img.src || "" : "";
    const m = /^https:\/\/(?:m\.media-amazon\.com|images-[a-z]{2}\.ssl-images-amazon\.com|images-na\.ssl-images-amazon\.com)\/images\/I\/([A-Za-z0-9+_-]{6,40})\./.exec(src);
    if (m) id = m[1];
    if (id === last) return;
    last = id;
    const root = document.documentElement;
    if (id) {
      root.style.setProperty("--abl-cover", `url("https://m.media-amazon.com/images/I/${id}._SL500_.jpg")`);
      root.classList.add("abl-has-cover");
    } else {
      root.style.removeProperty("--abl-cover");
      root.classList.remove("abl-has-cover");
    }
  };

  // ------------------------------------------------------------ infobulles
  // Boutons de la bibliothèque réduits à une icône : leur texte en infobulle.
  const TIPS = [
    ".adbl-library-item-button-row .bc-button button",
    ".adbl-library-listen-now-button button",
    ".adbl-lib-action-download a",
  ].join(",");
  const tips = () => {
    for (const b of document.querySelectorAll(TIPS)) {
      if (b.title) continue;
      const t = (b.textContent || "").replace(/\s+/g, " ").trim();
      if (t) b.title = t;
    }
  };

  const tick = () => {
    try {
      publish();
      tips();
    } catch (_) {}
  };
  document.addEventListener("DOMContentLoaded", tick);
  window.addEventListener("load", tick);
  setInterval(tick, 1200);
})();
