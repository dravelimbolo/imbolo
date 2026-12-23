import type { ComponentProps } from "react";
import { Link } from "react-router";

type Genre = "principal" | "secondaire" | "danger" | "discret";

const classes = (genre: Genre, others = "") =>
  `bouton bouton-${genre} ${others}`.trim();

interface Props extends ComponentProps<"button"> {
  /** Un seul bouton principal par page. */
  genre?: Genre;
  /** Empêche un second envoi pendant le premier. */
  enCours?: boolean;
}

export function Bouton({
  genre = "principal",
  enCours = false,
  className,
  ...others
}: Props) {
  return (
    <button
      type="submit"
      className={classes(genre, className)}
      disabled={enCours}
      aria-busy={enCours}
      {...others}
    />
  );
}

interface LinkProps extends ComponentProps<typeof Link> {
  genre?: Genre;
}

/** Même apparence qu'un bouton, pour ouvrir une page. */
export function LienBouton({
  genre = "principal",
  className,
  ...others
}: LinkProps) {
  return <Link className={classes(genre, className)} {...others} />;
}
