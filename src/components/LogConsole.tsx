import { useEffect, useRef, useState } from "preact/hooks";
import { ChevronDown, ChevronUp, Copy, Trash2 } from "lucide-preact";
import type { LogEvent } from "@/types";
import { Button } from "@/components/ui";
import styles from "@/styles/LogConsole.module.css";

interface LogConsoleProps {
  logs: LogEvent[];
  onClear: () => void;
}

export function LogConsole({ logs, onClear }: LogConsoleProps) {
  const [collapsed, setCollapsed] = useState(false);
  const [copied, setCopied] = useState(false);
  const bodyRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!collapsed && bodyRef.current) {
      bodyRef.current.scrollTop = bodyRef.current.scrollHeight;
    }
  }, [logs, collapsed]);

  const handleCopy = async () => {
    const text = logs
      .map((l) => `[${l.timestamp}] [${l.level.toUpperCase()}] ${l.message}`)
      .join("\n");
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <section class={styles.consoleWrap}>
      <div class={styles.header}>
        <button
          type="button"
          class={styles.toggleBtn}
          onClick={() => setCollapsed((c) => !c)}
        >
          {collapsed ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
          Live Logs Console
          <span class={styles.count}>({logs.length})</span>
        </button>

        <div class={styles.actions}>
          <Button
            variant="secondary"
            size="sm"
            leftIcon={<Copy size={12} />}
            onClick={() => void handleCopy()}
            disabled={logs.length === 0}
          >
            {copied ? "Copied" : "Copy Logs"}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            leftIcon={<Trash2 size={12} />}
            onClick={onClear}
            disabled={logs.length === 0}
          >
            Clear
          </Button>
        </div>
      </div>

      {!collapsed && (
        <div class={styles.body} ref={bodyRef}>
          {logs.length === 0 ? (
            <div class={styles.empty}>
              Waiting for backup or restore output...
            </div>
          ) : (
            logs.map((log, i) => {
              const levelClass =
                log.level === "error"
                  ? styles.error
                  : log.level === "warn"
                  ? styles.warn
                  : log.level === "success"
                  ? styles.success
                  : "";
              return (
                <div key={i} class={`${styles.line} ${levelClass}`}>
                  <span class={styles.ts}>[{log.timestamp}]</span>
                  {log.message}
                </div>
              );
            })
          )}
        </div>
      )}
    </section>
  );
}
