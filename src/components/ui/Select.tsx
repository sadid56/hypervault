import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { Check, ChevronDown } from "lucide-preact";
import styles from "@/styles/ui/Select.module.css";

export interface SelectOption {
  value: string;
  label: string;
  description?: string;
  dotColor?: string;
}

export interface SelectProps {
  label?: ComponentChildren;
  options: SelectOption[];
  value?: string;
  placeholder?: string;
  disabled?: boolean;
  class?: string;
  onChange?: (value: string) => void;
}

export function Select({
  label,
  options,
  value,
  placeholder = "Select an option...",
  disabled = false,
  class: className,
  onChange,
}: SelectProps) {
  const [open, setOpen] = useState(false);
  const [highlightedIdx, setHighlightedIdx] = useState<number>(-1);
  const wrapRef = useRef<HTMLDivElement>(null);

  const selectedIndex = options.findIndex((o) => o.value === value);
  const selectedOption = selectedIndex >= 0 ? options[selectedIndex] : null;

  useEffect(() => {
    if (!open) return;

    const handleMouseDown = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };

    document.addEventListener("mousedown", handleMouseDown);
    return () => document.removeEventListener("mousedown", handleMouseDown);
  }, [open]);

  const toggleOpen = () => {
    if (disabled) return;
    setOpen((prev) => {
      const next = !prev;
      if (next) {
        setHighlightedIdx(selectedIndex >= 0 ? selectedIndex : 0);
      }
      return next;
    });
  };

  const selectOption = (opt: SelectOption) => {
    onChange?.(opt.value);
    setOpen(false);
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (disabled) return;

    if (!open) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        setHighlightedIdx(selectedIndex >= 0 ? selectedIndex : 0);
        setOpen(true);
      }
      return;
    }

    if (e.key === "Escape") {
      e.preventDefault();
      setOpen(false);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      if (options.length > 0) {
        setHighlightedIdx((prev) => (prev + 1) % options.length);
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (options.length > 0) {
        setHighlightedIdx((prev) => (prev <= 0 ? options.length - 1 : prev - 1));
      }
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (highlightedIdx >= 0 && highlightedIdx < options.length) {
        selectOption(options[highlightedIdx]);
      }
    }
  };

  return (
    <div class={`${styles.field} ${className ?? ""}`}>
      {label && <label class={styles.label}>{label}</label>}
      <div class={styles.wrap} ref={wrapRef}>
        <button
          type="button"
          class={`${styles.trigger} ${open ? styles.triggerOpen : ""}`}
          disabled={disabled}
          aria-haspopup="listbox"
          aria-expanded={open}
          onClick={toggleOpen}
          onKeyDown={handleKeyDown}
        >
          <span class={styles.triggerContent}>
            {selectedOption?.dotColor && (
              <span
                class={styles.dot}
                style={{ backgroundColor: selectedOption.dotColor }}
              />
            )}
            <span
              class={`${styles.triggerText} ${
                !selectedOption ? styles.placeholder : ""
              }`}
            >
              {selectedOption ? selectedOption.label : placeholder}
            </span>
          </span>
          <ChevronDown
            size={14}
            class={`${styles.chevron} ${open ? styles.chevronOpen : ""}`}
          />
        </button>

        {open && options.length > 0 && (
          <div class={styles.menu} role="listbox">
            {options.map((opt, idx) => {
              const isSelected = opt.value === value;
              const isHighlighted = idx === highlightedIdx;
              return (
                <button
                  key={opt.value}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  class={`${styles.option} ${
                    isSelected ? styles.optionSelected : ""
                  } ${isHighlighted ? styles.optionHighlighted : ""}`}
                  onMouseEnter={() => setHighlightedIdx(idx)}
                  onClick={() => selectOption(opt)}
                >
                  <span class={styles.optionLeft}>
                    {opt.dotColor && (
                      <span
                        class={styles.dot}
                        style={{ backgroundColor: opt.dotColor }}
                      />
                    )}
                    <span class={styles.optionText}>
                      <span class={styles.optionLabel}>{opt.label}</span>
                      {opt.description && (
                        <span class={styles.optionDesc}>{opt.description}</span>
                      )}
                    </span>
                  </span>
                  {isSelected && <Check size={14} class={styles.checkIcon} />}
                </button>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
