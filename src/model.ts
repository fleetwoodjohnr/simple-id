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
          source:
            hideNames && r.kind === "manual" ? "Manual" : (r.source ?? ""),
          citation: hideNames ? "Withheld" : (r.url ?? ""),
          recorded: r.created,
          status: check?.confidence ?? "Unverified",
          reliability: check?.quality ?? "Unknown",
          credibility: check?.credibility ?? "Unknown",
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
