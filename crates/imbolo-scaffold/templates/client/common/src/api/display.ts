import { t } from "./language";

/** Texte d'une valeur dans une liste. */
export function shown(value: string | number | boolean | null | undefined) {
  if (typeof value === "boolean") return value ? t("Oui") : t("Non");
  return value?.toString() ?? t("Non renseigné");
}

/** Valeur d'un choix : `en_attente` devient « En attente », puis se traduit. */
export function shownChoice(value: string | null | undefined) {
  if (!value) return shown(null);
  const text = value.replaceAll("_", " ");
  return t(text.charAt(0).toUpperCase() + text.slice(1));
}

/** Nombre à virgule, avec le signe de la langue. Il reste un texte : aucun arrondi. */
export function shownDecimal(value: string | null | undefined) {
  const mark = t("1,5").charAt(1);
  return value ? value.replace(".", mark) : shown(null);
}

/** Noms des éléments liés. */
export function shownList(values: readonly string[] | null | undefined) {
  return values?.length ? values.join(", ") : t("Aucun");
}

/** Jour sans fuseau : le convertir le décalerait d'un jour à l'ouest de Londres. */
export function shownDate(value: string | null | undefined) {
  return value ? written(t("%d/%m/%Y"), value) : shown(null);
}

/** Heure dans le fuseau du navigateur. */
export function shownInstant(value: string | null | undefined) {
  return value
    ? written(t("%d/%m/%Y %H:%M"), instantInput(value))
    : shown(null);
}

/** Place les nombres de `2026-07-14T09:30` dans l'ordre de la langue. */
function written(format: string, value: string): string {
  const numbers = value.split(/[-T:]/);
  return format.replace(/%([YmdHM])/g, (_, name: string) => {
    return numbers["YmdHM".indexOf(name)] ?? "";
  });
}

/** Valeur d'une saisie `datetime-local`. Les secondes sont écrites si elles comptent. */
export function instantInput(value: string | null | undefined) {
  if (!value) return "";
  const moment = new Date(value);
  const two = (part: number) => part.toString().padStart(2, "0");
  const date = [
    moment.getFullYear().toString().padStart(4, "0"),
    two(moment.getMonth() + 1),
    two(moment.getDate()),
  ];
  const time = [two(moment.getHours()), two(moment.getMinutes())];
  if (moment.getSeconds()) time.push(two(moment.getSeconds()));
  return `${date.join("-")}T${time.join(":")}`;
}
