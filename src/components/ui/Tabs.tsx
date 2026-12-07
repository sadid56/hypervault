import { NavLink } from "react-router-dom";
import styles from "@/styles/ui/Tabs.module.css";

export interface TabItem {
  to: string;
  label: string;
}

export interface TabsProps {
  items: TabItem[];
}

export function Tabs({ items }: TabsProps) {
  return (
    <nav class={styles.tabs}>
      {items.map((item) => (
        <NavLink
          key={item.to}
          to={item.to}
          className={({ isActive }: { isActive: boolean }) =>
            `${styles.tab} ${isActive ? styles.tabActive : ""}`
          }
        >
          {item.label}
        </NavLink>
      ))}
    </nav>
  );
}
