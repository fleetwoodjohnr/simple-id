import { useState } from "react";
import { parsePhoneNumberFromString } from "libphonenumber-js/max";
import type { Row } from "./model";

const tasks = [
  "Review publicly visible contact details",
  "Check which profiles are visible while signed out",
  "Review account recovery methods",
  "Enable multifactor authentication on important accounts",
  "Review data broker listings and request removals",
  "Record outstanding exposure and follow-up dates in Notebook",
];
export function Audit({
  rows,
  toggle,
}: {
  rows: Row[];
  toggle: (key: string, done: boolean) => void;
}) {
  const done = (key: string) =>
    rows.find((r) => r.kind === "task" && r.name === key)?.text === "Complete";
  return (
    <article>
      <h2>
        Self-audit · {tasks.filter(done).length} of {tasks.length}
      </h2>
      <p>
        For your own accounts or a consenting subject. Progress is stored in
        this investigation. These are manual checks.
      </p>
      {tasks.map((key) => (
        <label key={key}>
          <input
            type="checkbox"
            checked={done(key)}
            onChange={(e) => toggle(key, e.target.checked)}
          />
          {key}
        </label>
      ))}
    </article>
  );
}
export function inspect(kind: string, raw: string) {
  const value = raw.trim();
  if (!value) return "";
  if (kind === "Phone Intelligence") {
    const phone = parsePhoneNumberFromString(value, { extract: false });
    if (!phone?.isValid())
      return "Enter a valid international number including + and its country calling code.";
    return [
      phone.formatInternational(),
      phone.number,
      "Country calling code +" + phone.countryCallingCode,
      phone.country ?? "Region unknown",
      phone.getType() ?? "Line type unknown",
    ].join(" · ");
  }
  if (kind === "Email Intelligence" && !/^[^\s@]+@[^\s@]+$/.test(value))
    return "Enter an address with a single @ and a domain.";
  try {
    const domain = kind === "Email Intelligence" ? value.split("@")[1] : value;
    const parsed = new URL(
      domain.includes("://") ? domain : "https://" + domain,
    );
    if (
      !/^https?:$/.test(parsed.protocol) ||
      parsed.username ||
      parsed.password ||
      !parsed.hostname.includes(".") ||
      !parsed.hostname
        .split(".")
        .every((l) => /^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/i.test(l))
    )
      throw Error();
    if (
      kind === "Email Intelligence" &&
      domain.toLowerCase() !== parsed.hostname
    )
      return "Enter a plain domain after @.";
    return (
      "Normalized host · " +
      parsed.hostname +
      "\n" +
      (kind === "Email Intelligence"
        ? "Basic address format accepted. Mailbox existence is unknown."
        : "Review this spelling against your official records. Ownership is unknown.")
    );
  } catch {
    return "Enter a valid domain or HTTP(S) web address.";
  }
}
export function LocalCheck({ kind }: { kind: string }) {
  const [value, set] = useState("");
  return (
    <article>
      <h2>Offline format check</h2>
      <p>
        No requests are sent. These checks cannot establish identity, ownership,
        current carrier or location.
      </p>
      <label>
        {kind.startsWith("Email")
          ? "Email address"
          : kind.startsWith("Phone")
            ? "International phone number"
            : "Domain or website URL"}
        <input
          autoComplete="off"
          spellCheck={false}
          value={value}
          maxLength={500}
          onChange={(e) => set(e.target.value)}
        />
      </label>
      {value && <pre aria-live="polite">{inspect(kind, value)}</pre>}
    </article>
  );
}
