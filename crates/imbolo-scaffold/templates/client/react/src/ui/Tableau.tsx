import type { ReactNode } from "react";

import { classes } from "./classes";

interface Props {
  legende: string;
  /** thead et tbody. */
  children: ReactNode;
}

/** Sur un petit écran, le tableau défile dans son cadre. */
export function Tableau({ legende, children }: Props) {
  return (
    <div
      className={classes.cadre}
      role="region"
      aria-label={legende}
      tabIndex={0}
    >
      <table className={classes.tableau}>
        <caption>{legende}</caption>
        {children}
      </table>
    </div>
  );
}
