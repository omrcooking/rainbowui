(() => {
  const html = document.documentElement;

  // Theme switcher (syncs the entire site + live workbench)
  const themeBtns = document.querySelectorAll("[data-set-theme]");
  themeBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      const theme = btn.dataset.setTheme;
      html.dataset.theme = theme;
      themeBtns.forEach((b) => b.setAttribute("aria-pressed", String(b === btn)));
    });
  });

  // Synchronized Glass Morphism ON/OFF toggle (topbar + workbench window)
  const globalGlass = document.getElementById("globalGlassToggle");
  const winSwitch = document.getElementById("winGlassSwitch");
  const winModeTag = document.getElementById("winModeTag");

  function setGlass(on) {
    html.dataset.glass = on ? "on" : "off";
    globalGlass.setAttribute("aria-pressed", String(on));
    winSwitch.classList.toggle("on", on);
    winSwitch.setAttribute("aria-checked", String(on));
    winModeTag.textContent = on ? "Glass on" : "Matte solid";
  }

  globalGlass.addEventListener("click", () => setGlass(html.dataset.glass !== "on"));
  winSwitch.addEventListener("click", () => setGlass(html.dataset.glass !== "on"));

  // Live frost blur slider
  const frostRange = document.getElementById("frostRange");
  const frostOut = document.getElementById("frostOut");
  frostRange.addEventListener("input", () => {
    const px = Number(frostRange.value);
    document.documentElement.style.setProperty("--frost-px", `${px}px`);
    frostOut.textContent = `${px} px`;
  });

  // Draggable simulated rainbowui window (1:1 pointer tracking)
  const stage = document.getElementById("stage");
  const win = document.getElementById("demoWin");
  const dragBar = document.getElementById("demoWinDrag");
  let dragging = false;
  let startX = 0;
  let startY = 0;
  let origLeft = 0;
  let origTop = 0;

  dragBar.addEventListener("pointerdown", (e) => {
    dragging = true;
    startX = e.clientX;
    startY = e.clientY;
    origLeft = win.offsetLeft;
    origTop = win.offsetTop;
    dragBar.setPointerCapture(e.pointerId);
  });

  dragBar.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    const maxL = Math.max(0, stage.clientWidth - win.offsetWidth - 8);
    const maxT = Math.max(0, stage.clientHeight - win.offsetHeight - 8);
    const nx = Math.min(maxL, Math.max(8, origLeft + (e.clientX - startX)));
    const ny = Math.min(maxT, Math.max(8, origTop + (e.clientY - startY)));
    win.style.left = `${Math.round(nx)}px`;
    win.style.top = `${Math.round(ny)}px`;
  });

  dragBar.addEventListener("pointerup", () => {
    dragging = false;
  });

  document.getElementById("resetWinBtn").addEventListener("click", () => {
    win.style.left = "42px";
    win.style.top = "44px";
  });

  // Sliding segmented tabs inside workbench window
  const tabBtns = document.querySelectorAll(".segmented button");
  const segPill = document.getElementById("segPill");
  const panes = document.querySelectorAll(".tab-pane");
  tabBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = Number(btn.dataset.tab);
      segPill.style.transform = `translateX(${idx * 100}%)`;
      tabBtns.forEach((b) => b.setAttribute("aria-selected", String(b === btn)));
      panes.forEach((p) => p.classList.toggle("active", Number(p.dataset.pane) === idx));
    });
  });

  // Star rating
  const stars = document.querySelectorAll("#starGroup button");
  stars.forEach((s) => {
    s.addEventListener("click", () => {
      const val = Number(s.dataset.star);
      stars.forEach((other) => other.classList.toggle("filled", Number(other.dataset.star) <= val));
    });
  });

  // Toast trigger
  const toastSlot = document.getElementById("toastSlot");
  document.getElementById("toastTrigger").addEventListener("click", () => {
    const el = document.createElement("div");
    el.className = "stage-toast";
    el.innerHTML = "<strong>Notification</strong><span>Rendered on overlay layer 1.</span>";
    toastSlot.appendChild(el);
    setTimeout(() => el.remove(), 2600);
  });

  // Widget catalog live search + category filtering
  const filters = document.querySelectorAll(".filter-bar button");
  const rows = document.querySelectorAll("#widgetLedger .ledger-row");
  const searchInput = document.getElementById("catalogSearch");
  const searchClear = document.getElementById("catalogClear");
  const searchCount = document.getElementById("catalogCount");
  let activeCat = "all";

  function applyCatalogFilter() {
    const q = (searchInput ? searchInput.value : "").trim().toLowerCase();
    let visible = 0;
    rows.forEach((r) => {
      const catOk = activeCat === "all" || r.dataset.cat === activeCat;
      const textOk = !q || r.textContent.toLowerCase().includes(q);
      const show = catOk && textOk;
      r.classList.toggle("hidden", !show);
      if (show) visible += 1;
    });
    if (searchCount) {
      searchCount.textContent = `${visible} group${visible === 1 ? "" : "s"}`;
    }
    if (searchClear) {
      searchClear.hidden = q.length === 0;
    }
  }

  filters.forEach((f) => {
    f.addEventListener("click", () => {
      activeCat = f.dataset.filter;
      filters.forEach((b) => b.classList.toggle("active", b === f));
      applyCatalogFilter();
    });
  });

  if (searchInput) {
    searchInput.addEventListener("input", applyCatalogFilter);
    searchInput.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        searchInput.value = "";
        applyCatalogFilter();
      }
    });
  }
  if (searchClear) {
    searchClear.addEventListener("click", () => {
      searchInput.value = "";
      applyCatalogFilter();
      searchInput.focus();
    });
  }
  applyCatalogFilter();

  // Copy buttons
  document.querySelectorAll(".copy-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const targetId = btn.dataset.copyTarget;
      const text = targetId ? document.getElementById(targetId).textContent : btn.dataset.copy;
      try {
        await navigator.clipboard.writeText(text.trim());
        const prev = btn.textContent;
        btn.textContent = "Copied";
        setTimeout(() => {
          btn.textContent = prev;
        }, 1400);
      } catch {
        btn.textContent = "Copy failed";
      }
    });
  });

  // Active sidebar section tracking + vertical rainbow rail + dynamic section color
  const navLinks = document.querySelectorAll(".sidenav a");
  const railSegs = document.querySelectorAll("#scrollRail .rail-seg");
  const sections = Array.from(document.querySelectorAll("main .section"));

  function activateSection(sec) {
    if (!sec) return;
    const id = sec.id;
    const color = sec.dataset.sectionColor || "#ef4444";
    html.style.setProperty("--section-accent", color);
    navLinks.forEach((a) => a.classList.toggle("active", a.getAttribute("href") === `#${id}`));
    railSegs.forEach((seg) => seg.classList.toggle("active", seg.dataset.railColor === color));
  }

  function updateSectionOnScroll() {
    const scrollBottom = window.scrollY + window.innerHeight;
    const docHeight = document.documentElement.scrollHeight;
    let current = sections[0];
    if (docHeight > 0 && scrollBottom >= docHeight - 6) {
      current = sections[sections.length - 1];
    } else {
      const marker = window.scrollY + window.innerHeight * 0.32;
      for (const sec of sections) {
        if (sec.offsetTop <= marker) {
          current = sec;
        }
      }
    }
    activateSection(current);
  }

  // Clicking a vertical rail segment or sidebar link immediately highlights its color
  [...railSegs, ...navLinks].forEach((link) => {
    link.addEventListener("click", () => {
      const targetId = (link.getAttribute("href") || "").replace("#", "");
      const targetSec = sections.find((s) => s.id === targetId);
      if (targetSec) {
        activateSection(targetSec);
      }
    });
  });

  let scrollTick = false;
  window.addEventListener(
    "scroll",
    () => {
      if (!scrollTick) {
        scrollTick = true;
        requestAnimationFrame(() => {
          updateSectionOnScroll();
          scrollTick = false;
        });
      }
    },
    { passive: true }
  );
  updateSectionOnScroll();
})();
