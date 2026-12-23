import type { ReactNode } from "react";

interface Props {
  legende: string;
  /** thead et tbody. */
  children: ReactNode;
}

/** Sur un petit écran, le tableau défile dans son cadre. */
export function Tableau({ legende, children }: Props) {
  return (
    <div className="tableau" role="region" aria-label={legende} tabIndex={0}>
      <table>
        <caption>{legende}</caption>
        {children}
      </table>
    </div>
  );
}
