(() => {
  const dialog = document.getElementById("accountDialog");
  if (!dialog) return;

  const title = document.getElementById("accountTitle");
  const triggers = [...document.querySelectorAll("[data-account-open]")];
  const controls = [...dialog.querySelectorAll("[data-account-panel]")];
  let activePanel = null;
  let opener = null;
  let backdropDown = false;

  function closePanel(restoreFocus = true) {
    if (!activePanel) return;
    const panel = activePanel;
    activePanel = null;
    panel.querySelector("form")?.reset();
    panel.hidden = true;

    const control = controls.find((button) => button.dataset.accountPanel === panel.id);
    control?.setAttribute("aria-expanded", "false");
    if (restoreFocus) control?.focus();
  }

  function showPanel(id) {
    const panel = document.getElementById(id);
    if (!panel || !dialog.contains(panel) || !panel.classList.contains("account-subpanel")) return;

    if (activePanel === panel) {
      closePanel();
      return;
    }
    closePanel(false);
    activePanel = panel;
    panel.hidden = false;
    controls.find((button) => button.dataset.accountPanel === id)?.setAttribute("aria-expanded", "true");
    const heading = panel.querySelector("h3");
    heading?.focus({ preventScroll: true });
    heading?.scrollIntoView({ block: "nearest" });
  }

  function openAccount(trigger) {
    if (!dialog.open) {
      opener = trigger;
      dialog.showModal();
      dialog.scrollTop = 0;
      title.focus({ preventScroll: true });
      triggers.forEach((button) => button.setAttribute("aria-expanded", "true"));
    }
    if (trigger.dataset.accountOpen !== "profile") showPanel(trigger.dataset.accountOpen);
    document.querySelector("header > .message")?.classList.add("hidden");
  }

  function closeAccount() {
    closePanel(false);
    dialog.close();
  }

  triggers.forEach((button) => {
    button.addEventListener("click", () => openAccount(button));
  });
  controls.forEach((button) => {
    button.addEventListener("click", () => showPanel(button.dataset.accountPanel));
  });
  dialog.querySelectorAll("[data-account-close]").forEach((button) => {
    button.addEventListener("click", () => {
      if (button.dataset.accountClose === "panel") closePanel();
      else closeAccount();
    });
  });

  // Escape closes the innermost panel first, then the entire account dialog.
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    if (activePanel) closePanel();
    else closeAccount();
  });

  function isBackdrop(event) {
    const bounds = dialog.getBoundingClientRect();
    return event.target === dialog && (
      event.clientX < bounds.left || event.clientX > bounds.right ||
      event.clientY < bounds.top || event.clientY > bounds.bottom
    );
  }
  dialog.addEventListener("pointerdown", (event) => {
    backdropDown = isBackdrop(event);
  });
  dialog.addEventListener("click", (event) => {
    if (backdropDown && isBackdrop(event)) closeAccount();
    backdropDown = false;
  });

  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    closePanel(false);
    backdropDown = false;
    triggers.forEach((button) => button.setAttribute("aria-expanded", "false"));
    opener?.focus();
    opener = null;
  });
})();
