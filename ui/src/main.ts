// Shell only. Functional mixing UI belongs to phase 2.
const themeButton = document.querySelector<HTMLButtonElement>("#themeButton");
themeButton?.addEventListener("click", () => {
  const light = document.documentElement.classList.toggle("theme-light");
  themeButton.setAttribute("aria-pressed", String(light));
});
