// Dolibarr — script du thème « glass » (cadre principal).
// Aucun accès réseau, aucune donnée lue ni modifiée, aucun formulaire du site
// soumis : le script ajoute des éléments d'interface, déplace des blocs
// existants (sans les recréer) et pose des classes CSS.
//   barre de commande  #ws-bar : bouton du panneau, recherche globale (les
//                      mêmes cibles que la recherche du menu de gauche) ;
//   panneau            titre du module en cours, entrée de la page en cours ;
//   listes             bouton « Filtres » (repli de la barre de filtres),
//                      en-tête de colonnes collant (ws-fit) ;
//   fiches             boutons d'action remontés sous le bandeau ;
//   accueil            salutation et date ;
//   fonds clairs       ws-neutral (blanc → verre) / ws-tint (couleur gardée,
//                      assombrie) pour les modules qui posent leurs couleurs ;
//   aperçu PDF         la visionneuse remplit la fenêtre d'aperçu.
(() => {
  "use strict";
  if (window.__wsGlass) return;
  window.__wsGlass = true;

  const doc = document;
  const root = doc.documentElement;

  // Textes ajoutés par le thème : dans la langue de l'interface Dolibarr
  // (<html lang="…">, sinon celle du système), anglais par défaut.
  const LANG = (root.getAttribute("lang") || navigator.language || "en").toLowerCase();
  const FR = LANG.startsWith("fr");
  const T = FR
    ? {
        bar: "Barre de commande",
        panelTitle: "Afficher ou masquer le menu du module",
        panel: "Menu du module",
        searchHint: "Rechercher un tiers, une facture, un devis…",
        search: "Recherche globale",
        searchFor: ["Rechercher « ", " » dans"],
        enter: "Entrée ↵",
        filtersTitle: "Afficher ou masquer les filtres",
        filters: "Filtres",
        hello: "Bonjour",
        evening: "Bonsoir",
      }
    : {
        bar: "Command bar",
        panelTitle: "Show or hide the module menu",
        panel: "Module menu",
        searchHint: "Search a third party, an invoice, a proposal…",
        search: "Global search",
        searchFor: ["Search “", "” in"],
        enter: "Enter ↵",
        filtersTitle: "Show or hide the filters",
        filters: "Filters",
        hello: "Hello",
        evening: "Good evening",
      };
  const store = {
    get(k) {
      try {
        return localStorage.getItem(k);
      } catch (_) {
        return null;
      }
    },
    set(k, v) {
      try {
        localStorage.setItem(k, v);
      } catch (_) {}
    },
  };
  const el = (tag, props = {}, kids = []) => {
    const e = doc.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (k === "class") e.className = v;
      else if (k === "text") e.textContent = v;
      else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
      else e.setAttribute(k, v);
    }
    for (const c of kids) e.append(c);
    return e;
  };

  // état du panneau, posé avant le premier rendu
  if (store.get("ws-panel") === "0") root.classList.add("ws-nopanel");

  // ------------------------------------------------------------ recherche
  // Cibles de la recherche de Dolibarr : `var data = [...]` dans le script de
  // la recherche du menu de gauche (déjà filtrées selon les droits).
  const searchTargets = () => {
    for (const s of doc.scripts) {
      const t = s.textContent;
      if (!t.includes("saveRemoteData")) continue;
      const m = /var data = (\[[\s\S]*?\]);\s*var saveRemoteData/.exec(t);
      if (!m) continue;
      try {
        return JSON.parse(m[1]).filter((d) => d && d.id && d.url);
      } catch (_) {}
    }
    return [];
  };
  const iconOf = (html) => {
    const tpl = doc.createElement("template");
    tpl.innerHTML = html || "";
    const span = tpl.content.querySelector("span[class*='fa-']");
    const label = (tpl.content.textContent || "").trim();
    if (span) span.removeAttribute("style");
    return { icon: span, label };
  };

  const buildBar = () => {
    if (doc.getElementById("ws-bar")) return;
    const bar = el("div", { id: "ws-bar", role: "toolbar", "aria-label": T.bar });

    const toggle = el("button", {
      type: "button",
      class: "ws-iconbtn",
      title: T.panelTitle,
      "aria-label": T.panel,
      onclick: () => {
        const off = root.classList.toggle("ws-nopanel");
        store.set("ws-panel", off ? "0" : "1");
      },
    });
    toggle.append(el("span", { class: "fas fa-bars" }));
    bar.append(toggle);

    const targets = searchTargets();
    if (targets.length) {
      root.classList.add("ws-has-search");
      const input = el("input", {
        type: "search",
        class: "ws-search-input",
        placeholder: T.searchHint,
        autocomplete: "off",
        spellcheck: "false",
        "aria-label": T.search,
      });
      const menu = el("div", { class: "ws-search-menu", role: "listbox", hidden: "" });
      const box = el("div", { class: "ws-search" }, [
        el("span", { class: "fas fa-search ws-search-ico" }),
        input,
        el("kbd", { text: "Ctrl K" }),
        menu,
      ]);
      // tiers, devis, factures et interventions d'abord
      const order = ["searchintothirdparty", "searchintopropal", "searchintoinvoice", "searchintointervention", "searchintocontact"];
      const items = targets
        .map((d) => ({ ...d, ...iconOf(d.text) }))
        .sort((a, b) => {
          const ia = order.indexOf(a.id), ib = order.indexOf(b.id);
          return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
        });
      let sel = 0;
      const go = (d) => {
        const term = input.value.trim().replace(/"/g, "");
        if (!term) return;
        const sep = d.url.includes("?") ? "&" : "?";
        location.assign(d.url + sep + "search_all=" + encodeURIComponent(term));
      };
      const render = () => {
        const term = input.value.trim();
        menu.replaceChildren();
        if (!term) {
          menu.hidden = true;
          return;
        }
        const head = el("div", { class: "ws-search-head" });
        head.append(T.searchFor[0], el("b", { text: term }), T.searchFor[1]);
        menu.append(head);
        items.forEach((d, i) => {
          const ico = el("span", { class: "ws-si-ico" });
          if (d.icon) ico.append(d.icon.cloneNode(true));
          const b = el("button", {
            type: "button",
            class: "ws-search-item",
            role: "option",
            "aria-selected": i === sel ? "true" : "false",
            onmouseenter: () => {
              sel = i;
              mark();
            },
            onmousedown: (e) => e.preventDefault(),
            onclick: () => go(d),
          }, [ico, el("span", { text: d.label }), el("span", { class: "ws-si-go", text: T.enter })]);
          menu.append(b);
        });
        menu.hidden = false;
      };
      const mark = () => {
        menu.querySelectorAll(".ws-search-item").forEach((b, i) => b.setAttribute("aria-selected", i === sel ? "true" : "false"));
        const cur = menu.querySelectorAll(".ws-search-item")[sel];
        if (cur) cur.scrollIntoView({ block: "nearest" });
      };
      input.addEventListener("input", () => {
        sel = 0;
        render();
      });
      input.addEventListener("focus", render);
      input.addEventListener("blur", () => setTimeout(() => (menu.hidden = true), 120));
      input.addEventListener("keydown", (e) => {
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          e.preventDefault();
          sel = (sel + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
          mark();
        } else if (e.key === "Enter") {
          e.preventDefault();
          if (items[sel]) go(items[sel]);
        } else if (e.key === "Escape") {
          input.value = "";
          menu.hidden = true;
          input.blur();
        }
      });
      // Ctrl+K, « / », et les raccourcis de Dolibarr (Alt+S, Ctrl+Maj+F)
      window.addEventListener(
        "keydown",
        (e) => {
          const typing = /^(INPUT|TEXTAREA|SELECT)$/.test((e.target && e.target.tagName) || "") || (e.target && e.target.isContentEditable);
          const k = (e.key || "").toLowerCase();
          const hit = ((e.ctrlKey || e.metaKey) && !e.shiftKey && k === "k") || (e.altKey && k === "s") || (e.ctrlKey && e.shiftKey && k === "f") || (!typing && !e.ctrlKey && !e.altKey && !e.metaKey && e.key === "/");
          if (!hit) return;
          e.preventDefault();
          e.stopPropagation();
          input.focus();
          input.select();
        },
        true
      );
      bar.append(box);
    }

    doc.body.prepend(bar);
    // place réservée au bloc utilisateur d'eldy, posé à droite de la barre
    const login = doc.querySelector("body > #id-top div.login_block");
    if (login) {
      const fit = () => root.style.setProperty("--ws-login-w", Math.ceil(login.getBoundingClientRect().width) + "px");
      fit();
      window.addEventListener("load", fit);
    }
  };

  // ------------------------------------------------------------ panneau
  const panelHead = () => {
    const left = doc.getElementById("id-left");
    if (!left || left.querySelector(".ws-panel-head")) return;
    const cur = doc.querySelector("body > #id-top li.tmenusel");
    let title = "";
    let icon = null;
    if (cur) {
      const a = cur.querySelector("a.tmenulabel, a.tmenusel, a");
      title = (a && a.getAttribute("title")) || (cur.querySelector(".mainmenuaspan") || {}).textContent || "";
      const img = cur.querySelector(".topmenuimage");
      if (img) icon = img.cloneNode(true);
    }
    title = (title || doc.title.split(" - ")[0] || "").trim();
    if (!title) return;
    const ico = el("div", { class: "ws-ph-ico" });
    if (icon) ico.append(icon);
    left.prepend(el("div", { class: "ws-panel-head" }, [ico, el("div", { class: "ws-ph-title", text: title })]));
  };

  // libellés du rail : la première partie de « Facturation | Paiement »
  const railLabels = () => {
    for (const s of doc.querySelectorAll("body > #id-top .mainmenuaspan")) {
      const full = s.textContent.trim();
      const short = full.split(/\s+\|\s+/)[0];
      if (short && short !== full) {
        s.textContent = short;
        s.setAttribute("title", full);
      }
    }
  };

  const markCurrent = () => {
    const here = new URL(location.href);
    let best = null;
    let bestScore = 0;
    for (const a of doc.querySelectorAll("#id-left a.vsmenu, #id-left a.vmenu")) {
      let u;
      try {
        u = new URL(a.href, location.href);
      } catch (_) {
        continue;
      }
      if (u.origin !== here.origin || u.pathname !== here.pathname) continue;
      let score = 1;
      for (const [k, v] of u.searchParams) {
        if (k === "leftmenu" || k === "mainmenu" || k === "idmenu") continue;
        score += here.searchParams.get(k) === v ? 2 : -3;
      }
      if (score > bestScore) {
        best = a;
        bestScore = score;
      }
    }
    if (best) (best.closest(".menu_contenu, .menu_titre") || best).classList.add("ws-current");
  };

  // ------------------------------------------------------------ listes
  const activeFilters = (form) => {
    let n = 0;
    for (const f of form.querySelectorAll("tr.liste_titre_filter input, tr.liste_titre_filter select, div.liste_titre_bydiv input, div.liste_titre_bydiv select")) {
      if (f.type === "hidden" || f.type === "submit" || f.type === "button" || f.classList.contains("select2-search__field")) continue;
      if (f.type === "checkbox" || f.type === "radio") {
        if (f.checked && !f.classList.contains("checkforselect")) n++;
      } else if (f.tagName === "SELECT") {
        const vals = [...f.selectedOptions].map((o) => o.value).filter((v) => v !== "" && v !== "-1" && v !== "-2");
        if (vals.length) n++;
      } else if ((f.value || "").trim() !== "") {
        n++;
      }
    }
    return n;
  };
  const filters = () => {
    for (const form of doc.querySelectorAll("form#searchFormList, form[name=searchFormList]")) {
      if (form.classList.contains("ws-filterable")) continue;
      if (!form.querySelector("tr.liste_titre_filter, div.liste_titre_bydiv")) continue;
      const title = form.querySelector("table.table-fiche-title td.col-title, table.table-fiche-title .titre");
      if (!title) continue;
      const n = activeFilters(form);
      const pref = store.get("ws-filters");
      const open = n > 0 || pref === "1";
      form.classList.add("ws-filterable");
      form.classList.toggle("ws-filters-open", open);
      const btn = el("button", {
        type: "button",
        class: "ws-filterbtn",
        "aria-expanded": String(open),
        title: T.filtersTitle,
        onclick: () => {
          const o = form.classList.toggle("ws-filters-open");
          btn.setAttribute("aria-expanded", String(o));
          store.set("ws-filters", o ? "1" : "0");
          refresh();
        },
      }, [el("span", { class: "fas fa-filter" }), el("span", { text: T.filters })]);
      if (n) btn.append(el("span", { class: "ws-count", text: String(n) }));
      const host = title.closest("td") || title;
      host.append(btn);
    }
  };

  const fit = () => {
    for (const box of doc.querySelectorAll(".div-table-responsive, .div-table-responsive-no-min")) {
      if (!box.querySelector(":scope > table.liste")) continue;
      // mesure avec le défilement d'origine : sans lui, la boîte s'élargit
      // avec son contenu et paraît toujours « tenir »
      box.classList.remove("ws-fit");
      if (box.scrollWidth <= box.clientWidth + 1) box.classList.add("ws-fit");
    }
  };

  // ------------------------------------------------------------ fiches
  // Les boutons d'action (div.tabsAction, juste après la fiche) remontent
  // sous le bandeau de référence. Le bloc est déplacé tel quel : liens,
  // menus et gestionnaires d'événements restent les mêmes.
  const headerActions = () => {
    for (const bar of doc.querySelectorAll("div.fiche div.tabBar")) {
      const ref = bar.querySelector(":scope > div.arearef, :scope > div.arearefnobottom");
      if (!ref || ref.closest("form") || bar.querySelector(":scope > .ws-head-actions")) continue;
      let next = bar.nextElementSibling;
      while (next && (next.tagName === "SCRIPT" || next.tagName === "BR" || (next.classList.contains("clearboth") && !next.children.length))) next = next.nextElementSibling;
      if (!next || !next.classList.contains("tabsAction") || next.closest("form") !== bar.closest("form")) continue;
      if (!next.querySelector("a, button, span.butAction, span.butActionRefused, .dropdown-holder")) continue;
      next.classList.add("ws-head-actions");
      const after = ref.nextElementSibling && ref.nextElementSibling.classList.contains("underbanner") ? ref.nextElementSibling : ref;
      after.after(next);
    }
  };

  // ------------------------------------------------------------ accueil
  const home = () => {
    const wrap = doc.querySelector("div.fiche .opened-dash-board-wrap");
    if (!wrap || doc.querySelector(".ws-hero")) return;
    const fiche = wrap.closest("div.fiche");
    const header = doc.querySelector(".dropdown-menu .user-header, #topmenu-login-dropdown .user-header");
    let name = "";
    if (header) {
      const t = (header.textContent || "").replace(/\s+/g, " ").trim();
      name = (t.split("(")[0] || "").trim().split(" ")[0] || "";
    }
    const h = new Date().getHours();
    const hello = h < 5 || h >= 18 ? T.evening : T.hello;
    let date;
    try {
      date = new Date().toLocaleDateString(LANG.replace("_", "-"), { weekday: "long", day: "numeric", month: "long", year: "numeric" });
    } catch (_) {
      // attribut lang inattendu : format de la langue du système
      date = new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
    }
    const hero = el("div", { class: "ws-hero" }, [
      el("div", {}, [el("h1", { text: name ? `${hello}, ${name}` : hello }), el("p", { text: date.charAt(0).toUpperCase() + date.slice(1) })]),
    ]);
    fiche.prepend(hero);
  };

  // ------------------------------------------------------------ fonds clairs
  const parse = (css) => {
    const m = /rgba?\(([^)]+)\)/.exec(css || "");
    if (!m) return null;
    const p = m[1].split(/[\s,/]+/).filter(Boolean).map(parseFloat);
    return { r: p[0], g: p[1], b: p[2], a: p.length > 3 ? p[3] : 1 };
  };
  const lin = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  const hue = ({ r, g, b }) => {
    const max = Math.max(r, g, b);
    const d = max - Math.min(r, g, b);
    if (!d) return 0;
    const h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return Math.round((h * 60 + 360) % 360);
  };
  const SKIP = new Set(["IMG", "INPUT", "SELECT", "TEXTAREA", "IFRAME", "CANVAS", "SVG", "VIDEO", "OPTION", "SCRIPT", "STYLE", "BR", "OBJECT", "EMBED"]);
  const lightBackgrounds = () => {
    const right = doc.getElementById("id-right");
    if (!right) return;
    for (const e of right.getElementsByTagName("*")) {
      if (SKIP.has(e.tagName.toUpperCase())) continue;
      if (e.classList.contains("ws-neutral") || e.classList.contains("ws-tint")) continue;
      // surfaces claires voulues par le thème (boutons blancs…) : pas touche
      if (e.closest(".cke, .select2-container, .badge, .btnTitle, .button, button, .butAction, .butActionDelete, .butActionRefused, .ui-state-active, .ws-count, #dialogforpopup")) continue;
      const c = parse(getComputedStyle(e).backgroundColor);
      if (!c || c.a < 0.5) continue;
      const l = 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
      if (l <= 0.2) continue;
      const spread = Math.max(c.r, c.g, c.b) - Math.min(c.r, c.g, c.b);
      if (spread < 14) {
        e.classList.add("ws-neutral");
      } else {
        e.style.setProperty("--ws-tint", `hsla(${hue(c)}, 55%, 52%, 0.24)`);
        e.classList.add("ws-tint");
      }
    }
  };

  // ------------------------------------------------------------ aperçu PDF
  // Dans WebKit, l'objet PDF contient une visionneuse en iframe dont le
  // style en ligne est bloqué par la politique de sécurité (CSP) du site :
  // elle reste à 300×150. On la dimensionne par CSSOM (non bloqué).
  const fixPdf = (obj) => {
    if (obj.__wsPdf) return;
    obj.__wsPdf = true;
    let tries = 0;
    const run = () => {
      let d = null;
      try {
        d = obj.contentDocument;
      } catch (_) {}
      const f = d && d.querySelector("iframe, embed");
      if (!f) {
        if (tries++ < 60) setTimeout(run, 150);
        return;
      }
      for (const x of [d.documentElement, d.body]) {
        if (!x) continue;
        x.style.height = "100%";
        x.style.margin = "0";
        x.style.overflow = "hidden";
      }
      Object.assign(f.style, { width: "100%", height: "100%", border: "0", display: "block" });
    };
    obj.addEventListener("load", () => {
      tries = 0;
      run();
    });
    run();
  };
  const watchPdf = (nodes) => {
    for (const n of nodes) {
      if (n.nodeType !== 1) continue;
      const list = n.matches("object, embed") ? [n] : n.querySelectorAll("object, embed");
      for (const o of list) {
        const type = (o.getAttribute("type") || "").toLowerCase();
        const src = o.getAttribute("data") || o.getAttribute("src") || "";
        if (type.includes("pdf") || /\.pdf(\b|$)|document\.php/i.test(src)) fixPdf(o);
      }
    }
  };

  // ------------------------------------------------------------ boucle
  let queued = false;
  const refresh = () => {
    if (queued) return;
    queued = true;
    // setTimeout plutôt que requestAnimationFrame : ce dernier est suspendu
    // tant que la fenêtre est cachée
    setTimeout(() => {
      queued = false;
      fit();
      lightBackgrounds();
    }, 0);
  };

  const safe = (f) => {
    try {
      f();
    } catch (e) {
      console.warn("glass.js", e);
    }
  };

  const start = () => {
    if (doc.querySelector("body > #id-top ul.tmenu")) {
      root.classList.add("ws-app");
      safe(railLabels);
      safe(buildBar);
      safe(panelHead);
    }
    safe(markCurrent);
    safe(headerActions);
    safe(filters);
    safe(home);
    safe(() => watchPdf([doc.body]));
    refresh();
    window.addEventListener("resize", refresh, { passive: true });
    window.addEventListener("load", refresh);
    let t = 0;
    new MutationObserver((records) => {
      for (const r of records) watchPdf(r.addedNodes);
      clearTimeout(t);
      t = setTimeout(refresh, 250);
    }).observe(doc.body, { childList: true, subtree: true });
  };
  if (doc.readyState === "loading") doc.addEventListener("DOMContentLoaded", start, { once: true });
  else start();
})();
