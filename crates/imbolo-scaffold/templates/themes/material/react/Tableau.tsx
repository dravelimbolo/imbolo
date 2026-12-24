import Card from "@mui/material/Card";
import Table from "@mui/material/Table";
import TableContainer from "@mui/material/TableContainer";
import type { ReactNode } from "react";

interface Props {
  legende: string;
  /** thead et tbody. */
  children: ReactNode;
}

/** Sur un petit écran, le tableau défile dans son cadre. */
export function Tableau({ legende, children }: Props) {
  return (
    <TableContainer
      component={Card}
      className="tableau"
      role="region"
      aria-label={legende}
      tabIndex={0}
    >
      <Table>
        <caption>{legende}</caption>
        {children}
      </Table>
    </TableContainer>
  );
}
