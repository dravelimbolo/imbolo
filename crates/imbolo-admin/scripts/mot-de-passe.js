// Affiche ou masque le mot de passe. Sans ce script, le bouton reste caché.
const eye = document.querySelector(".oeil");
const password = document.getElementById(eye.getAttribute("aria-controls"));
const show = (visible) => {
  password.type = visible ? "text" : "password";
  eye.setAttribute("aria-pressed", visible);
};
eye.hidden = false;
eye.addEventListener("click", () => show(password.type === "password"));
password.form.addEventListener("submit", () => show(false));
