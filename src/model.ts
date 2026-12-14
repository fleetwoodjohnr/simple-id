export type Case = {
  id: string;
  name: string;
  purpose: string;
  archived: boolean;
};
export type Row = {
  id: number;
  kind: string;
  name?: string;
  created: string;
  text: string;
  identifier?: string;
  url?: string;
  source?: string;
  date?: string;
  evidence?: number;
  confidence?: string;
  target?: string;
  quality?: string;
  credibility?: string;
  sha256?: string;
};
export type View = {
  token: string;
  active?: string;
  cases: Case[];
  rows: Row[];
  recovery?: string;
};
export const reliability = [
  "F · Unknown",
  "A · Reliable",
  "B · Usually reliable",
  "C · Fairly reliable",
  "D · Usually unreliable",
  "E · Unreliable",
];
export const credibility = [
  "6 · Unknown",
  "1 · Confirmed independently",
  "2 · Probably true",
  "3 · Possibly true",
  "4 · Doubtful",
  "5 · Improbable",
];
export const levels = [
  "Unverified",
  "Low confidence",
  "Moderate confidence",
  "High confidence",
  "Verified",
  "Contradictory",
  "Unrelated",
];
export function normalize(value: string) {
  return value
    .normalize("NFKD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}
export function review(rows: Row[], id: number) {
  return rows.find((r) => r.kind === "review" && r.evidence === id);
}
export function match(a: Row, b: Row) {
  if (a.identifier && a.identifier === b.identifier && a.source === b.source)
    return "Repeated source identifier · inspect revisions";
  if (a.name && b.name && normalize(a.name) === normalize(b.name))
    return "Similar name only · identity unconfirmed";
  return "";
}
// A package password authenticates its contents, not its author. Only emit
// known labels in metadata and never trust an imported timestamp as free text.
function label(value: string | undefined, allowed: string[], fallback: string) {
  return value && allowed.includes(value) ? value : fallback;
}
function recorded(value: string) {
  if (
    !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})$/.test(
      value,
    )
  )
    return "Unknown";
  return Number.isFinite(Date.parse(value)) ? value : "Unknown";
}
export function report(rows: Row[], hideNames: boolean, reviewedOnly: boolean) {
  return rows
    .filter((r) => ["source", "manual"].includes(r.kind))
    .flatMap((r) => {
      const check = review(rows, r.id);
      if (
        check?.confidence === "Unrelated" ||
        (reviewedOnly && check?.confidence !== "Verified")
      )
        return [];
      return [
        {
          reference: "#" + r.id,
          subject: hideNames ? "Withheld" : (r.name ?? ""),
          source: hideNames
            ? r.kind === "manual"
              ? "Manual"
              : label(r.source, ["SEC", "GLEIF"], "Withheld")
            : (r.source ?? ""),
          citation: hideNames ? "Withheld" : (r.url ?? ""),
          recorded: recorded(r.created),
          status: label(check?.confidence, levels, "Unverified"),
          reliability: label(check?.quality, reliability, "Unknown"),
          credibility: label(check?.credibility, credibility, "Unknown"),
          observation: hideNames ? "Withheld" : r.text,
          assessment: hideNames
            ? "Withheld"
            : (check?.text ?? "Pending review"),
        },
      ];
    });
}
export function csvCell(s: string) {
  return (
    '"' + (/^[\s]*[=+@-]/.test(s) ? "'" : "") + s.replaceAll('"', '""') + '"'
  );
}
