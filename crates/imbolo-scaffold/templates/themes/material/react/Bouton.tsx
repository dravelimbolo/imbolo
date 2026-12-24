import Button, { type ButtonProps } from "@mui/material/Button";
import type { ComponentProps } from "react";
import { Link } from "react-router";

import type { Genre } from "./classes";

const looks: Record<Genre, Pick<ButtonProps, "color" | "variant">> = {
  principal: { variant: "contained" },
  secondaire: { variant: "outlined", color: "inherit" },
  danger: { variant: "contained", color: "error" },
  discret: { variant: "text", color: "inherit" },
};

interface Props extends Omit<ComponentProps<"button">, "color"> {
  /** Un seul bouton principal par page. */
  genre?: Genre;
  /** Empêche un second envoi pendant le premier. */
  enCours?: boolean;
}

export function Bouton({
  genre = "principal",
  enCours = false,
  ...others
}: Props) {
  return (
    <Button
      type="submit"
      disabled={enCours}
      aria-busy={enCours}
      {...looks[genre]}
      {...others}
    />
  );
}

interface LinkProps extends Omit<ComponentProps<typeof Link>, "color"> {
  genre?: Genre;
}

/** Même apparence qu'un bouton, pour ouvrir une page. */
export function LienBouton({ genre = "principal", ...others }: LinkProps) {
  return <Button component={Link} {...looks[genre]} {...others} />;
}
