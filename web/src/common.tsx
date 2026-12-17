import { Check, Copy, ArrowUpRight } from "lucide-react";
import { useState } from "react";
import { net } from "./config/testnet";
export const short = (s: string) => s.slice(0, 6) + "…" + s.slice(-6);
export function CopyID({ value, label }: { value: string; label: string }) {
  const [state, set] = useState("");
  return (
    <span className="copy">
      <code title={value}>{short(value)}</code>
      <button
        aria-label={"Copy " + label}
        title={"Copy " + label}
        onClick={async () => {
          try {
            await navigator.clipboard.writeText(value);
            set("Copied");
          } catch {
            set("Copy failed");
          }
          setTimeout(() => set(""), 2000);
        }}
      >
        {state === "Copied" ? <Check /> : <Copy />}
      </button>
      {state && <small role="status">{state}</small>}
    </span>
  );
}
export function Tx({ hash }: { hash: string }) {
  return (
    <a
      title={hash}
      href={net.explorer + "/tx/" + hash}
      target="_blank"
      rel="noreferrer"
    >
      <code>{short(hash)}</code>
      <ArrowUpRight />
    </a>
  );
}
export function Status({ name }: { name: string }) {
  return <span className={"badge " + name}>{name}</span>;
}
