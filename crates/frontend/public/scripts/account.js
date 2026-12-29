const activeAccountForm = () => document.querySelector("header .account-form:not(.hidden)");

function closeAccountView(view) {
  const trigger = document.querySelector(`[aria-controls="${view.id}"]`);
  view.classList.add("hidden");
  view.reset?.();
  trigger.setAttribute("aria-expanded", "false");
  trigger.focus();
}

for (const trigger of document.querySelectorAll("#menu [aria-controls], #profile [aria-controls]")) {
  const view = document.getElementById(trigger.getAttribute("aria-controls"));

  function toggleView() {
    const active = activeAccountForm();
    if (active && active !== view) closeAccountView(active);
    if (!view.classList.contains("hidden")) return closeAccountView(view);

    document.querySelector("header .message")?.classList.add("hidden");
    view.classList.remove("hidden");
    trigger.setAttribute("aria-expanded", "true");
    view.querySelector("input, button").focus();
  }

  trigger.addEventListener("click", toggleView);
  view.querySelector(".close-account")?.addEventListener("click", toggleView);
}

document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || document.querySelector("dialog[open]")) return;
  const view = activeAccountForm() ?? document.querySelector("#profile:not(.hidden)");
  if (view) closeAccountView(view);
});
